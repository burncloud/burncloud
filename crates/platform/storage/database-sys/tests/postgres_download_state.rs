#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    reason = "测试断言允许直接失败，生产源码仍通过 Result 返回错误"
)]

use burncloud_database::{create_database_with_url, sqlx};
use burncloud_database_sys::DownloadDB;
use sqlx::{ConnectOptions, Executor};
use std::{error::Error, io, str::FromStr, sync::Arc, time::SystemTime};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const SHA256: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[tokio::test]
#[ignore = "需要 BURNCLOUD_TEST_POSTGRES_URL 和建库权限；创建并删除独立测试库"]
async fn postgres_download_state_persists_typed_values() -> TestResult {
    let server_url = std::env::var("BURNCLOUD_TEST_POSTGRES_URL")?;
    let options = sqlx::postgres::PgConnectOptions::from_str(&server_url)?;
    let name = format!(
        "bc_download_state_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_nanos()
    );
    let mut admin = options.connect().await?;
    admin
        .execute(format!("CREATE DATABASE {name}").as_str())
        .await?;

    let without_query = server_url.split('?').next().unwrap_or(&server_url);
    let prefix = without_query
        .rsplit_once('/')
        .map(|(prefix, _)| prefix)
        .ok_or("PostgreSQL URL must include a database name")?;
    let target_url = format!("{prefix}/{name}");

    let database_result: TestResult = async {
        let database = Arc::new(create_database_with_url(&target_url).await?);
        let downloads = DownloadDB::new_shared_db(Arc::clone(&database)).await?;
        let directory = tempfile::tempdir()?;
        verify_completed_download(&downloads, &directory).await?;
        verify_failed_and_cancelled_downloads(&downloads, &directory).await?;
        verify_failed_download_verification(&downloads, &directory).await?;

        drop(downloads);
        Arc::try_unwrap(database)
            .map_err(|_| io::Error::other("PostgreSQL test database still has active handles"))?
            .close()
            .await?;
        Ok(())
    }
    .await;

    let cleanup_result = admin
        .execute(format!("DROP DATABASE {name} WITH (FORCE)").as_str())
        .await;
    match (database_result, cleanup_result) {
        (Ok(()), Ok(_)) => Ok(()),
        (Err(error), Ok(_)) => Err(error),
        (Ok(()), Err(error)) => Err(error.into()),
        (Err(error), Err(cleanup_error)) => Err(io::Error::other(format!(
            "PostgreSQL download state test failed: {error}; database cleanup failed: {cleanup_error}"
        ))
        .into()),
    }
}

async fn verify_completed_download(
    downloads: &DownloadDB,
    directory: &tempfile::TempDir,
) -> TestResult {
    let task_id = create_completed_download(downloads, directory).await?;
    verify_completed_download_fields(downloads, task_id).await
}

async fn create_completed_download(
    downloads: &DownloadDB,
    directory: &tempfile::TempDir,
) -> TestResult<i64> {
    let download_dir = directory.path().to_string_lossy();
    let task_id = downloads
        .insert_task(
            "https://modelscope.cn/models/org/model/resolve/master/model.gguf",
            &download_dir,
            "model.gguf",
        )
        .await?;
    let inserted = downloads
        .get_by_id(task_id)
        .await?
        .ok_or("inserted PostgreSQL download task must be queryable")?;
    assert_eq!(inserted.status, "queued");
    assert!(inserted.created_at.is_some());
    assert!(inserted.updated_at.is_some());

    downloads
        .update_task_progress(task_id, "downloading", (100, 25, 8))
        .await?;
    downloads.update_task_retry_count(task_id, 1).await?;
    downloads
        .set_identity(
            task_id,
            "org/model",
            "modelscope",
            "master",
            "model.gguf",
            "https://modelscope.cn/models/org/model/resolve/master/model.gguf",
            SHA256,
        )
        .await?;
    let final_path = directory.path().join("model.gguf");
    downloads
        .mark_completed(task_id, &final_path.to_string_lossy(), 100, 100, true)
        .await?;
    downloads.mark_verified(task_id, SHA256).await?;

    Ok(task_id)
}

async fn verify_completed_download_fields(downloads: &DownloadDB, task_id: i64) -> TestResult {
    let completed = downloads
        .get_by_id(task_id)
        .await?
        .ok_or("completed PostgreSQL download task must be queryable")?;
    assert_eq!(completed.status, "succeeded");
    assert_eq!(completed.retry_count, 1);
    assert_eq!(completed.total_length, Some(100));
    assert_eq!(completed.completed_length, Some(100));
    assert_eq!(completed.download_speed, Some(8));
    assert_eq!(completed.actual_sha256.as_deref(), Some(SHA256));
    assert!(completed.completed_at.is_some());
    assert_eq!(
        downloads
            .find_model_artifact(
                "org/model",
                "modelscope",
                "master",
                "model.gguf",
                "https://modelscope.cn/models/org/model/resolve/master/model.gguf",
                SHA256,
            )
            .await?
            .map(|task| task.id),
        Some(task_id)
    );
    assert_eq!(
        downloads
            .model_downloads("org/model", "modelscope", "master")
            .await?
            .len(),
        1
    );
    assert_eq!(downloads.list(Some("succeeded")).await?.len(), 1);
    Ok(())
}

async fn verify_failed_and_cancelled_downloads(
    downloads: &DownloadDB,
    directory: &tempfile::TempDir,
) -> TestResult {
    let download_dir = directory.path().to_string_lossy();
    let failed_id = downloads
        .insert_task(
            "https://modelscope.cn/models/org/failed/resolve/master/model.gguf",
            &download_dir,
            "failed.gguf",
        )
        .await?;
    downloads
        .mark_failed(failed_id, 2, "fixture failure")
        .await?;
    let failed = downloads
        .get_by_id(failed_id)
        .await?
        .ok_or("failed PostgreSQL download task must be queryable")?;
    assert_eq!(failed.status, "failed");
    assert_eq!(failed.retry_count, 2);
    assert_eq!(failed.error.as_deref(), Some("fixture failure"));

    let cancelled_id = downloads
        .insert_task(
            "https://modelscope.cn/models/org/cancelled/resolve/master/model.gguf",
            &download_dir,
            "cancelled.gguf",
        )
        .await?;
    downloads.mark_cancelled(cancelled_id).await?;
    downloads.mark_cancelled(cancelled_id).await?;
    assert_eq!(
        downloads
            .get_by_id(cancelled_id)
            .await?
            .map(|task| task.status),
        Some("cancelled".to_string())
    );
    Ok(())
}

async fn verify_failed_download_verification(
    downloads: &DownloadDB,
    directory: &tempfile::TempDir,
) -> TestResult {
    let download_dir = directory.path().to_string_lossy();
    let task_id = downloads
        .insert_task(
            "https://modelscope.cn/models/org/invalid/resolve/master/model.gguf",
            &download_dir,
            "invalid.gguf",
        )
        .await?;
    downloads
        .update_task_progress(task_id, "downloading", (100, 100, 0))
        .await?;
    let path = directory.path().join("invalid.gguf");
    downloads
        .mark_completed(task_id, &path.to_string_lossy(), 100, 100, true)
        .await?;
    downloads
        .mark_verification_failed(task_id, Some(SHA256), "digest mismatch")
        .await?;
    assert_eq!(
        downloads.get_by_id(task_id).await?.map(|task| task.status),
        Some("failed".to_string())
    );
    Ok(())
}
