#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    reason = "测试断言允许直接失败，生产代码仍通过 Result 返回错误"
)]

use burncloud_database::{create_database_with_url, sqlite_url};
use burncloud_database_sys::{DownloadDB, SysDownload};
use std::ffi::OsString;
use std::sync::Arc;
use tokio::sync::Mutex;

static DATABASE_URL_LOCK: Mutex<()> = Mutex::const_new(());

struct TempDb {
    _directory: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl TempDb {
    fn new(tag: &str) -> Self {
        let directory = tempfile::tempdir().expect("创建临时数据库目录");
        let path = directory.path().join(format!("{tag}.sqlite"));
        Self {
            _directory: directory,
            path,
        }
    }

    fn url(&self) -> String {
        sqlite_url(
            &self.path.to_string_lossy().replace('\\', "/"),
            cfg!(windows),
            true,
        )
    }
}

struct DatabaseUrlGuard(Option<OsString>);

impl DatabaseUrlGuard {
    fn set(url: &str) -> Self {
        let previous = std::env::var_os("BURNCLOUD_DATABASE_URL");
        std::env::set_var("BURNCLOUD_DATABASE_URL", url);
        Self(previous)
    }
}

impl Drop for DatabaseUrlGuard {
    fn drop(&mut self) {
        if let Some(previous) = self.0.take() {
            std::env::set_var("BURNCLOUD_DATABASE_URL", previous);
        } else {
            std::env::remove_var("BURNCLOUD_DATABASE_URL");
        }
    }
}

#[tokio::test]
async fn default_constructor_initializes_database_and_migrations(
) -> Result<(), Box<dyn std::error::Error>> {
    let _lock = DATABASE_URL_LOCK.lock().await;
    let temp = TempDb::new("default");
    let _database_url = DatabaseUrlGuard::set(&temp.url());

    let downloads = DownloadDB::new().await?;
    let id = downloads
        .insert_task("https://example.invalid/model.bin", "/models", "model.bin")
        .await?;
    let task = downloads
        .get_by_id(id)
        .await?
        .expect("新建任务应可按稳定 ID 读取");

    assert!(id > 0);
    assert_eq!(task.status, "queued");
    assert_eq!(task.url, "https://example.invalid/model.bin");
    Ok(())
}

#[tokio::test]
async fn shared_constructor_reuses_the_initialized_database(
) -> Result<(), Box<dyn std::error::Error>> {
    let temp = TempDb::new("shared");
    let database = Arc::new(create_database_with_url(&temp.url()).await?);
    let downloads = DownloadDB::new_shared_db(Arc::clone(&database)).await?;

    let id = downloads
        .insert_task(
            "https://example.invalid/shared.bin",
            "/models",
            "shared.bin",
        )
        .await?;
    let task = database
        .fetch_optional_with_params::<SysDownload>(
            "SELECT * FROM sys_downloads WHERE id = ?",
            vec![id.to_string()],
        )
        .await?
        .expect("共享连接应能读取门面插入的记录");

    assert_eq!(task.id, id);
    assert_eq!(task.status, "queued");
    Ok(())
}

#[tokio::test]
async fn owned_constructor_wraps_an_initialized_database() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = TempDb::new("owned");
    let database = create_database_with_url(&temp.url()).await?;
    let downloads = DownloadDB::new_with_db(database).await?;

    let id = downloads
        .insert_task("https://example.invalid/owned.bin", "/models", "owned.bin")
        .await?;

    assert_eq!(
        downloads.get_by_id(id).await?.map(|task| task.status),
        Some("queued".to_owned())
    );
    Ok(())
}

#[tokio::test]
async fn insert_task_returns_distinct_stable_ids_for_queued_rows(
) -> Result<(), Box<dyn std::error::Error>> {
    let temp = TempDb::new("insert");
    let database = create_database_with_url(&temp.url()).await?;
    let downloads = DownloadDB::new_with_db(database).await?;
    let url = "https://example.invalid/model.bin";

    let first_id = downloads.insert_task(url, "/models", "model.bin").await?;
    let second_id = downloads.insert_task(url, "/models", "model.bin").await?;
    let first = downloads
        .get_by_id(first_id)
        .await?
        .expect("第一条下载记录应存在");
    let second = downloads
        .get_by_id(second_id)
        .await?
        .expect("第二条下载记录应存在");

    assert!(first_id > 0);
    assert_ne!(first_id, second_id);
    assert_eq!(first.status, "queued");
    assert_eq!(first.url, url);
    assert_eq!(first.download_dir, "/models");
    assert_eq!(first.filename, "model.bin");
    assert_eq!(second.status, "queued");
    Ok(())
}
