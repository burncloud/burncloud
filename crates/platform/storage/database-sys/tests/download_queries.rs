#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    reason = "测试断言允许直接失败，生产代码仍通过 Result 返回错误"
)]

use burncloud_database::{create_database_with_url, sqlite_url, Database};
use burncloud_database_sys::{DownloadDB, SysDownload};
use std::error::Error;
use std::sync::Arc;
use tempfile::TempDir;

const SHA_A: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

struct Fixture {
    _directory: TempDir,
    database: Arc<Database>,
    downloads: DownloadDB,
}

impl Fixture {
    async fn new() -> Result<Self, Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("downloads.sqlite");
        let database = Arc::new(
            create_database_with_url(&sqlite_url(
                &path.to_string_lossy().replace('\\', "/"),
                cfg!(windows),
                true,
            ))
            .await?,
        );
        let downloads = DownloadDB::new_shared_db(Arc::clone(&database)).await?;
        Ok(Self {
            _directory: directory,
            database,
            downloads,
        })
    }

    async fn insert(&self, filename: &str) -> Result<i64, Box<dyn Error>> {
        Ok(self
            .downloads
            .insert_task(
                &format!("https://example.invalid/{filename}"),
                "/models",
                filename,
            )
            .await?)
    }

    async fn set_created_at(&self, id: i64, timestamp: &str) -> Result<(), Box<dyn Error>> {
        self.database
            .execute_query_with_params(
                "UPDATE sys_downloads SET created_at = ? WHERE id = ?",
                vec![timestamp.to_string(), id.to_string()],
            )
            .await?;
        Ok(())
    }

    async fn set_identity(&self, id: i64, variant_id: &str) -> Result<(), Box<dyn Error>> {
        self.downloads
            .set_identity(
                id,
                "org/model",
                "huggingface",
                "main",
                variant_id,
                "https://example.invalid/model.gguf",
                SHA_A,
            )
            .await?;
        Ok(())
    }
}

#[tokio::test]
async fn full_identity_lookup_returns_the_latest_record() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new().await?;
    let older_id = fixture.insert("older.gguf").await?;
    let latest_id = fixture.insert("latest.gguf").await?;
    fixture.set_identity(older_id, "model.gguf").await?;
    fixture.set_identity(latest_id, "model.gguf").await?;
    fixture
        .set_created_at(older_id, "2025-01-01T00:00:00Z")
        .await?;
    fixture
        .set_created_at(latest_id, "2025-02-01T00:00:00Z")
        .await?;

    let latest = fixture
        .downloads
        .find_model_artifact(
            "org/model",
            "huggingface",
            "main",
            "model.gguf",
            "https://example.invalid/model.gguf",
            SHA_A,
        )
        .await?
        .expect("完整身份应命中记录");
    assert_eq!(latest.id, latest_id);
    assert!(fixture
        .downloads
        .find_model_artifact(
            "",
            "huggingface",
            "main",
            "model.gguf",
            "https://example.invalid/model.gguf",
            SHA_A,
        )
        .await
        .is_err());
    assert!(fixture
        .downloads
        .find_model_artifact(
            "org/model",
            "huggingface",
            "main",
            "model.gguf",
            "https://example.invalid/model.gguf",
            SHA_B,
        )
        .await?
        .is_none());
    Ok(())
}

#[tokio::test]
async fn model_downloads_excludes_incomplete_identity_and_sorts_newest_first(
) -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new().await?;
    let older_id = fixture.insert("older.gguf").await?;
    let latest_id = fixture.insert("latest.gguf").await?;
    let incomplete_id = fixture.insert("incomplete.gguf").await?;
    fixture.set_identity(older_id, "older.gguf").await?;
    fixture.set_identity(latest_id, "latest.gguf").await?;
    fixture
        .set_identity(incomplete_id, "incomplete.gguf")
        .await?;
    fixture
        .database
        .execute_query_with_params(
            "UPDATE sys_downloads SET variant_id = ' ' WHERE id = ?",
            vec![incomplete_id.to_string()],
        )
        .await?;
    fixture
        .set_created_at(older_id, "2025-01-01T00:00:00Z")
        .await?;
    fixture
        .set_created_at(latest_id, "2025-02-01T00:00:00Z")
        .await?;
    fixture
        .set_created_at(incomplete_id, "2025-03-01T00:00:00Z")
        .await?;

    let records = fixture
        .downloads
        .model_downloads("org/model", "huggingface", "main")
        .await?;
    let ids = records
        .into_iter()
        .map(|record: SysDownload| record.id)
        .collect::<Vec<_>>();
    assert_eq!(ids, vec![latest_id, older_id]);
    assert!(fixture
        .downloads
        .model_downloads("", "huggingface", "main")
        .await
        .is_err());
    Ok(())
}

#[tokio::test]
async fn status_list_filters_and_sorts_by_creation_time() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new().await?;
    let queued_id = fixture.insert("queued.bin").await?;
    let downloading_id = fixture.insert("downloading.bin").await?;
    let failed_id = fixture.insert("failed.bin").await?;
    fixture
        .downloads
        .update_task_progress(downloading_id, "downloading", (0, 1, 0))
        .await?;
    fixture.downloads.mark_failed(failed_id, 0, "失败").await?;
    fixture
        .set_created_at(queued_id, "2025-01-01T00:00:00Z")
        .await?;
    fixture
        .set_created_at(downloading_id, "2025-03-01T00:00:00Z")
        .await?;
    fixture
        .set_created_at(failed_id, "2025-02-01T00:00:00Z")
        .await?;

    let all = fixture.downloads.list(None).await?;
    let ids = all.into_iter().map(|record| record.id).collect::<Vec<_>>();
    assert_eq!(ids, vec![downloading_id, failed_id, queued_id]);
    let failed = fixture.downloads.list(Some("failed")).await?;
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].id, failed_id);
    assert!(fixture.downloads.list(Some("active")).await.is_err());
    Ok(())
}
