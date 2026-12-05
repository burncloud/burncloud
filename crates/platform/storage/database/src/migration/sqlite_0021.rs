//! SQLite 迁移 0021：以稳定应用任务身份重建下载记录表。

use sqlx::{AnyPool, FromRow};

use crate::{DatabaseError, Result};

#[derive(FromRow)]
struct LegacyDownload {
    id: i64,
    url: Option<String>,
    status: String,
    uris: String,
    total_length: Option<i64>,
    completed_length: Option<i64>,
    download_speed: Option<i64>,
    download_dir: Option<String>,
    filename: Option<String>,
    retry_count: i64,
    error: Option<String>,
    final_path: Option<String>,
    completed_at: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    model: Option<String>,
    source: Option<String>,
    revision: Option<String>,
    variant_id: Option<String>,
    artifact_uri: Option<String>,
    checksum: Option<String>,
    actual_sha256: Option<String>,
}

pub(super) async fn apply(pool: &AnyPool) -> Result<()> {
    let mut tx = pool.begin().await?;
    let records = sqlx::query_as::<_, LegacyDownload>(
        "SELECT id, url, status, uris, total_length, completed_length, download_speed, \
         download_dir, filename, retry_count, error, final_path, \
         CAST(completed_at AS TEXT) AS completed_at, CAST(created_at AS TEXT) AS created_at, \
         CAST(updated_at AS TEXT) AS updated_at, model, source, revision, variant_id, \
         artifact_uri, checksum, actual_sha256 FROM sys_downloads ORDER BY id",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|error| DatabaseError::Migration(format!("读取旧下载记录失败：{error}")))?;

    sqlx::query(
        r#"CREATE TABLE sys_downloads_0021 (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            url TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL CHECK (status IN (
                'queued', 'downloading', 'verifying', 'succeeded', 'failed', 'cancelled'
            )),
            total_length INTEGER,
            completed_length INTEGER,
            download_speed INTEGER,
            download_dir TEXT NOT NULL DEFAULT '',
            filename TEXT NOT NULL DEFAULT '',
            retry_count INTEGER NOT NULL DEFAULT 0,
            error TEXT,
            final_path TEXT,
            completed_at TEXT,
            created_at TEXT,
            updated_at TEXT,
            model TEXT,
            source TEXT,
            revision TEXT,
            variant_id TEXT,
            artifact_uri TEXT,
            checksum TEXT,
            actual_sha256 TEXT
        )"#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|error| DatabaseError::Migration(format!("创建新下载记录表失败：{error}")))?;

    for record in records {
        let url = source_url(record.url.as_deref(), &record.uris);
        let (status, migration_error) = migrated_status(&record);
        let error = merge_error(record.error.as_deref(), migration_error.as_deref());
        sqlx::query(
            r#"INSERT INTO sys_downloads_0021 (
                id, url, status, total_length, completed_length, download_speed,
                download_dir, filename, retry_count, error, final_path, completed_at,
                created_at, updated_at, model, source, revision, variant_id,
                artifact_uri, checksum, actual_sha256
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(record.id)
        .bind(url)
        .bind(status)
        .bind(record.total_length)
        .bind(record.completed_length)
        .bind(record.download_speed)
        .bind(record.download_dir.unwrap_or_default())
        .bind(record.filename.unwrap_or_default())
        .bind(record.retry_count)
        .bind(error)
        .bind(record.final_path)
        .bind(record.completed_at)
        .bind(record.created_at)
        .bind(record.updated_at)
        .bind(record.model)
        .bind(record.source)
        .bind(record.revision)
        .bind(record.variant_id)
        .bind(record.artifact_uri)
        .bind(record.checksum)
        .bind(record.actual_sha256)
        .execute(&mut *tx)
        .await
        .map_err(|error| DatabaseError::Migration(format!("复制下载记录失败：{error}")))?;
    }

    sqlx::query("DROP TABLE sys_downloads")
        .execute(&mut *tx)
        .await
        .map_err(|error| DatabaseError::Migration(format!("删除旧下载记录表失败：{error}")))?;
    sqlx::query("ALTER TABLE sys_downloads_0021 RENAME TO sys_downloads")
        .execute(&mut *tx)
        .await
        .map_err(|error| DatabaseError::Migration(format!("重命名下载记录表失败：{error}")))?;
    sqlx::query("CREATE INDEX idx_sys_downloads_status ON sys_downloads(status)")
        .execute(&mut *tx)
        .await
        .map_err(|error| DatabaseError::Migration(format!("创建下载状态索引失败：{error}")))?;
    sqlx::query("CREATE INDEX idx_sys_downloads_created_at ON sys_downloads(created_at)")
        .execute(&mut *tx)
        .await
        .map_err(|error| DatabaseError::Migration(format!("创建下载时间索引失败：{error}")))?;
    sqlx::query(
        "CREATE INDEX idx_sys_downloads_model_identity \
         ON sys_downloads(model, source, revision, variant_id, checksum)",
    )
    .execute(&mut *tx)
    .await
    .map_err(|error| DatabaseError::Migration(format!("创建模型下载索引失败：{error}")))?;

    tx.commit().await?;
    Ok(())
}

fn source_url(url: Option<&str>, uris: &str) -> String {
    if let Some(url) = url.map(str::trim).filter(|url| !url.is_empty()) {
        return url.to_owned();
    }

    if let Ok(values) = serde_json::from_str::<Vec<String>>(uris) {
        if let Some(url) = values.iter().find(|url| is_http_url(url)) {
            return url.to_owned();
        }
    }

    let raw_uri = uris.trim();
    if is_http_url(raw_uri) {
        raw_uri.to_owned()
    } else {
        String::new()
    }
}

fn is_http_url(value: &str) -> bool {
    value.starts_with("http://") || value.starts_with("https://")
}

fn migrated_status(record: &LegacyDownload) -> (&'static str, Option<String>) {
    match record.status.trim().to_ascii_lowercase().as_str() {
        "pending" | "queued" => ("queued", None),
        "active" | "waiting" | "paused" | "downloading" => (
            "failed",
            Some("任务在迁移时尚未完成；迁移后不会自动恢复".to_owned()),
        ),
        "verifying" => ("verifying", None),
        "completed" | "complete" | "succeeded" => {
            let checksum = record
                .checksum
                .as_deref()
                .filter(|checksum| !checksum.trim().is_empty());
            match (checksum, record.actual_sha256.as_deref()) {
                (Some(expected), Some(actual)) if expected == actual => ("succeeded", None),
                (Some(_), None) => ("verifying", None),
                (Some(_), Some(_)) => ("failed", Some("历史下载摘要不匹配".to_owned())),
                (None, _) => ("succeeded", None),
            }
        }
        "cancelled" | "canceled" | "removed" => ("cancelled", None),
        "failed" | "error" => ("failed", None),
        _ => ("failed", Some("无法识别旧下载状态".to_owned())),
    }
}

fn merge_error(existing: Option<&str>, additional: Option<&str>) -> Option<String> {
    match (existing, additional) {
        (Some(existing), Some(additional)) if !existing.is_empty() => {
            Some(format!("{existing}；{additional}"))
        }
        (Some(_), Some(additional)) => Some(additional.to_owned()),
        (Some(existing), None) => Some(existing.to_owned()),
        (None, Some(additional)) => Some(additional.to_owned()),
        (None, None) => None,
    }
}

#[cfg(test)]
#[path = "sqlite_0021_tests.rs"]
mod tests;
