use super::apply;
use sqlx::any::AnyPoolOptions;

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "迁移回归需在同一旧表中覆盖字段保留与摘要状态映射"
)]
async fn migration_preserves_stable_fields_and_removes_executor_columns() {
    sqlx::any::install_default_drivers();
    let pool = AnyPoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:?cache=shared")
        .await
        .expect("创建内存 SQLite 连接");
    sqlx::query(
        r#"CREATE TABLE sys_downloads (
            id INTEGER PRIMARY KEY,
            gid TEXT NOT NULL UNIQUE,
            url TEXT,
            status TEXT NOT NULL,
            uris TEXT NOT NULL,
            total_length INTEGER,
            completed_length INTEGER,
            download_speed INTEGER,
            download_dir TEXT,
            filename TEXT,
            connections INTEGER,
            split INTEGER,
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
    .execute(&pool)
    .await
    .expect("创建旧下载表");

    sqlx::query(
        r#"INSERT INTO sys_downloads
            (id, gid, url, status, uris, total_length, completed_length, download_speed,
             download_dir, filename, retry_count, created_at, updated_at, model, source,
             revision, variant_id, artifact_uri, checksum, actual_sha256)
            VALUES
            (41, 'old-pending', NULL, 'pending', '["https://example.invalid/pending"]',
             20, 4, 2, '/models', 'pending.bin', 0, 'created', 'updated',
             'org/model', 'hf-mirror', 'main', 'pending', 'artifact', NULL, NULL),
            (42, 'old-active', NULL, 'active', '["https://example.invalid/active"]',
             30, 8, 3, '/models', 'active.bin', 1, 'created', 'updated',
             NULL, NULL, NULL, NULL, NULL, NULL, NULL),
            (43, 'old-verifying', NULL, 'completed', '["https://example.invalid/verified"]',
             40, 40, 0, '/models', 'verified.bin', 0, 'created', 'updated',
             NULL, NULL, NULL, NULL, NULL, 'sha256:abc', NULL),
            (44, 'old-succeeded', NULL, 'completed', 'https://example.invalid/succeeded',
             50, 50, 0, '/models', 'succeeded.bin', 0, 'created', 'updated',
             NULL, NULL, NULL, NULL, NULL, NULL, NULL),
            (45, 'old-mismatch', NULL, 'completed', '["https://example.invalid/mismatch"]',
             60, 60, 0, '/models', 'mismatch.bin', 0, 'created', 'updated',
             NULL, NULL, NULL, NULL, NULL, 'sha256:expected', 'sha256:actual'),
            (46, 'old-unknown', NULL, 'unexpected', '["https://example.invalid/unknown"]',
             70, 20, 1, '/models', 'unknown.bin', 0, 'created', 'updated',
             NULL, NULL, NULL, NULL, NULL, NULL, NULL),
            (47, 'old-succeeded-empty-checksum', NULL, 'succeeded',
             '["https://example.invalid/empty-checksum"]', 80, 80, 0, '/models',
             'empty-checksum.bin', 0, 'created', 'updated', NULL, NULL, NULL, NULL,
             NULL, '', NULL),
            (48, 'old-succeeded-verifying', NULL, 'succeeded',
             '["https://example.invalid/succeeded-verifying"]', 90, 90, 0, '/models',
             'succeeded-verifying.bin', 0, 'created', 'updated', NULL, NULL, NULL, NULL,
             NULL, 'sha256:expected', NULL),
            (49, 'old-succeeded-matching', NULL, 'succeeded',
             '["https://example.invalid/succeeded-matching"]', 100, 100, 0, '/models',
             'succeeded-matching.bin', 0, 'created', 'updated', NULL, NULL, NULL, NULL,
             NULL, 'sha256:matching', 'sha256:matching'),
            (50, 'old-succeeded-mismatch', NULL, 'succeeded',
             '["https://example.invalid/succeeded-mismatch"]', 110, 110, 0, '/models',
             'succeeded-mismatch.bin', 0, 'created', 'updated', NULL, NULL, NULL, NULL,
             NULL, 'sha256:expected', 'sha256:actual'),
            (51, 'old-complete-whitespace-checksum', NULL, 'complete',
             '["https://example.invalid/whitespace-checksum"]', 120, 120, 0, '/models',
             'whitespace-checksum.bin', 0, 'created', 'updated', NULL, NULL, NULL, NULL,
             NULL, '   ', NULL)"#,
    )
    .execute(&pool)
    .await
    .expect("插入旧下载记录");

    apply(&pool).await.expect("执行下载表迁移");

    let rows = sqlx::query_as::<_, (i64, String, String, String, Option<String>, Option<String>)>(
        "SELECT id, url, status, download_dir, model, error FROM sys_downloads ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .expect("读取迁移后的下载记录");
    assert_eq!(rows[0].0, 41);
    assert_eq!(rows[0].1, "https://example.invalid/pending");
    assert_eq!(rows[0].2, "queued");
    assert_eq!(rows[0].3, "/models");
    assert_eq!(rows[0].4.as_deref(), Some("org/model"));
    assert_eq!(rows[1].0, 42);
    assert_eq!(rows[1].2, "failed");
    assert!(rows[1]
        .5
        .as_deref()
        .is_some_and(|error| error.contains("不会自动恢复")));
    assert_eq!(rows[2].2, "verifying");
    assert_eq!(rows[3].2, "succeeded");
    assert_eq!(rows[4].2, "failed");
    assert!(rows[4]
        .5
        .as_deref()
        .is_some_and(|error| error.contains("摘要不匹配")));
    assert_eq!(rows[5].2, "failed");
    assert!(rows[5]
        .5
        .as_deref()
        .is_some_and(|error| error.contains("无法识别旧下载状态")));
    assert_eq!(rows[6].2, "succeeded");
    assert_eq!(rows[7].2, "verifying");
    assert_eq!(rows[8].2, "succeeded");
    assert_eq!(rows[9].2, "failed");
    assert!(rows[9]
        .5
        .as_deref()
        .is_some_and(|error| error.contains("摘要不匹配")));
    assert_eq!(rows[10].2, "succeeded");

    let columns = sqlx::query("PRAGMA table_info(sys_downloads)")
        .fetch_all(&pool)
        .await
        .expect("读取迁移后的列");
    let column_names: Vec<String> = columns
        .iter()
        .map(|row| sqlx::Row::get(row, "name"))
        .collect();
    for removed in ["gid", "uris", "connections", "split"] {
        assert!(!column_names.iter().any(|name| name == removed));
    }
}
