#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    reason = "测试断言允许直接失败，生产代码仍通过 Result 返回错误"
)]

use burncloud_database::sqlite_url;
use burncloud_database_sys::{DatabaseError, DownloadDB};

const SHA_A: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

async fn store() -> Result<(tempfile::TempDir, DownloadDB), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("downloads.sqlite");
    let url = sqlite_url(
        &path.to_string_lossy().replace('\\', "/"),
        cfg!(windows),
        true,
    );
    let database = burncloud_database::create_database_with_url(&url).await?;
    Ok((directory, DownloadDB::new_with_db(database).await?))
}

async fn insert_task(downloads: &DownloadDB, filename: &str) -> Result<i64, DatabaseError> {
    downloads
        .insert_task(
            &format!("https://example.invalid/{filename}"),
            "/models",
            filename,
        )
        .await
}

async fn begin_download(downloads: &DownloadDB, id: i64) -> Result<(), DatabaseError> {
    downloads
        .update_task_progress(id, "downloading", (100, 25, 10))
        .await
}

fn final_path(directory: &tempfile::TempDir, filename: &str) -> String {
    directory
        .path()
        .join(filename)
        .to_string_lossy()
        .into_owned()
}

#[tokio::test]
async fn lookup_rejects_invalid_ids_and_returns_missing_or_existing_records(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_directory, downloads) = store().await?;

    assert!(downloads.get_by_id(0).await.is_err());
    assert!(downloads.get_by_id(-1).await.is_err());
    assert!(downloads.get_by_id(42).await?.is_none());

    let id = insert_task(&downloads, "lookup.bin").await?;
    assert_eq!(downloads.get_by_id(id).await?.expect("任务存在").id, id);
    Ok(())
}

#[tokio::test]
async fn find_completed_returns_latest_verifying_or_succeeded_record(
) -> Result<(), Box<dyn std::error::Error>> {
    let (directory, downloads) = store().await?;
    let url = "https://example.invalid/shared.bin";
    let first_id = downloads.insert_task(url, "/models", "shared.bin").await?;
    let latest_id = downloads.insert_task(url, "/models", "shared.bin").await?;

    begin_download(&downloads, first_id).await?;
    downloads
        .mark_completed(
            first_id,
            &final_path(&directory, "first.bin"),
            100,
            100,
            false,
        )
        .await?;
    begin_download(&downloads, latest_id).await?;
    downloads
        .mark_completed(
            latest_id,
            &final_path(&directory, "latest.bin"),
            100,
            100,
            true,
        )
        .await?;

    let found = downloads
        .find_completed(url, "/models", "shared.bin")
        .await?
        .expect("应找到最新的可复用记录");
    assert_eq!(found.id, latest_id);
    assert_eq!(found.status, "verifying");
    Ok(())
}

#[tokio::test]
async fn progress_validates_values_and_never_reopens_a_terminal_task(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_directory, downloads) = store().await?;
    let id = insert_task(&downloads, "progress.bin").await?;

    downloads
        .update_task_progress(id, "downloading", (0, 20, 5))
        .await?;
    let task = downloads.get_by_id(id).await?.expect("任务存在");
    assert_eq!(task.total_length, Some(0));
    assert_eq!(task.completed_length, Some(20));
    assert_eq!(task.download_speed, Some(5));
    assert!(downloads
        .update_task_progress(id, "downloading", (-1, 0, 0))
        .await
        .is_err());
    assert!(downloads
        .update_task_progress(id, "downloading", (10, 11, 0))
        .await
        .is_err());
    assert!(downloads
        .update_task_progress(id, "queued", (10, 5, 0))
        .await
        .is_err());

    downloads.mark_failed(id, 0, "传输失败").await?;
    assert!(downloads
        .update_task_progress(id, "downloading", (10, 5, 1))
        .await
        .is_err());
    assert_eq!(
        downloads.get_by_id(id).await?.expect("任务存在").status,
        "failed"
    );
    Ok(())
}

#[tokio::test]
async fn retry_count_is_persisted_once_for_the_next_active_attempt(
) -> Result<(), Box<dyn std::error::Error>> {
    let (directory, downloads) = store().await?;
    let id = insert_task(&downloads, "retry.bin").await?;
    begin_download(&downloads, id).await?;

    assert!(downloads.update_task_retry_count(id, 0).await.is_err());
    downloads.update_task_retry_count(id, 1).await?;
    assert_eq!(
        downloads
            .get_by_id(id)
            .await?
            .expect("任务存在")
            .retry_count,
        1
    );
    assert!(downloads.update_task_retry_count(id, 1).await.is_err());
    assert!(downloads.update_task_retry_count(id, 3).await.is_err());

    downloads
        .mark_completed(id, &final_path(&directory, "retry.bin"), 100, 100, false)
        .await?;
    let completed = downloads.get_by_id(id).await?.expect("任务存在");
    assert_eq!(completed.status, "succeeded");
    assert_eq!(completed.retry_count, 1);
    Ok(())
}

#[tokio::test]
async fn completion_requires_an_absolute_path_and_selects_the_next_state(
) -> Result<(), Box<dyn std::error::Error>> {
    let (directory, downloads) = store().await?;
    let verifying_id = insert_task(&downloads, "verify.bin").await?;
    let succeeded_id = insert_task(&downloads, "complete.bin").await?;
    begin_download(&downloads, verifying_id).await?;
    begin_download(&downloads, succeeded_id).await?;

    assert!(downloads
        .mark_completed(verifying_id, "relative/file.bin", 100, 100, true)
        .await
        .is_err());
    downloads
        .mark_completed(
            verifying_id,
            &final_path(&directory, "verify.bin"),
            100,
            100,
            true,
        )
        .await?;
    downloads
        .mark_completed(
            succeeded_id,
            &final_path(&directory, "complete.bin"),
            100,
            100,
            false,
        )
        .await?;

    assert_eq!(
        downloads
            .get_by_id(verifying_id)
            .await?
            .expect("任务存在")
            .status,
        "verifying"
    );
    assert_eq!(
        downloads
            .get_by_id(succeeded_id)
            .await?
            .expect("任务存在")
            .status,
        "succeeded"
    );
    assert!(downloads
        .mark_completed(
            succeeded_id,
            &final_path(&directory, "late.bin"),
            100,
            100,
            false
        )
        .await
        .is_err());
    Ok(())
}

#[tokio::test]
async fn failures_and_cancellations_preserve_terminal_states(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_directory, downloads) = store().await?;
    let failed_id = insert_task(&downloads, "failed.bin").await?;
    let cancelled_id = insert_task(&downloads, "cancelled.bin").await?;

    assert!(downloads
        .mark_failed(failed_id, -1, "传输失败")
        .await
        .is_err());
    assert!(downloads.mark_failed(failed_id, 0, "  ").await.is_err());
    downloads.mark_failed(failed_id, 1, "传输失败").await?;
    assert!(downloads
        .mark_failed(failed_id, 2, "迟到错误")
        .await
        .is_err());
    assert!(downloads.mark_cancelled(failed_id).await.is_err());

    downloads.mark_cancelled(cancelled_id).await?;
    downloads.mark_cancelled(cancelled_id).await?;
    assert!(downloads
        .mark_failed(cancelled_id, 1, "迟到错误")
        .await
        .is_err());
    assert_eq!(
        downloads
            .get_by_id(cancelled_id)
            .await?
            .expect("任务存在")
            .status,
        "cancelled"
    );
    Ok(())
}

#[tokio::test]
async fn model_identity_is_validated_and_same_identity_is_idempotent(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_directory, downloads) = store().await?;
    let id = insert_task(&downloads, "identity.bin").await?;
    assert!(downloads
        .set_identity(
            id,
            "org/model",
            "hub",
            "main",
            "variant",
            "https://example.invalid/a",
            "bad"
        )
        .await
        .is_err());

    downloads
        .set_identity(
            id,
            "org/model",
            "hub",
            "main",
            "variant",
            "https://example.invalid/a",
            SHA_A,
        )
        .await?;
    downloads
        .set_identity(
            id,
            "org/model",
            "hub",
            "main",
            "variant",
            "https://example.invalid/a",
            SHA_A,
        )
        .await?;
    assert!(downloads
        .set_identity(
            id,
            "org/other",
            "hub",
            "main",
            "variant",
            "https://example.invalid/a",
            SHA_A,
        )
        .await
        .is_err());
    assert_eq!(
        downloads
            .get_by_id(id)
            .await?
            .expect("任务存在")
            .model
            .as_deref(),
        Some("org/model")
    );
    Ok(())
}

#[tokio::test]
async fn digest_success_is_checked_and_idempotent() -> Result<(), Box<dyn std::error::Error>> {
    let (directory, downloads) = store().await?;
    let id = insert_task(&downloads, "verified.bin").await?;
    begin_download(&downloads, id).await?;
    downloads
        .mark_completed(id, &final_path(&directory, "verified.bin"), 100, 100, true)
        .await?;

    downloads.mark_verified(id, SHA_A).await?;
    downloads.mark_verified(id, SHA_A).await?;
    assert!(downloads.mark_verified(id, SHA_B).await.is_err());
    let task = downloads.get_by_id(id).await?.expect("任务存在");
    assert_eq!(task.status, "succeeded");
    assert_eq!(task.actual_sha256.as_deref(), Some(SHA_A));
    Ok(())
}

#[tokio::test]
async fn digest_failure_records_optional_actual_digest() -> Result<(), Box<dyn std::error::Error>> {
    let (directory, downloads) = store().await?;
    let with_digest = insert_task(&downloads, "failed-digest.bin").await?;
    let without_digest = insert_task(&downloads, "missing-digest.bin").await?;
    begin_download(&downloads, with_digest).await?;
    begin_download(&downloads, without_digest).await?;
    downloads
        .mark_completed(
            with_digest,
            &final_path(&directory, "failed-digest.bin"),
            100,
            100,
            true,
        )
        .await?;
    downloads
        .mark_completed(
            without_digest,
            &final_path(&directory, "missing-digest.bin"),
            100,
            100,
            true,
        )
        .await?;

    assert!(downloads
        .mark_verification_failed(with_digest, Some("invalid"), "摘要不匹配")
        .await
        .is_err());
    assert!(downloads
        .mark_verification_failed(with_digest, None, " ")
        .await
        .is_err());
    downloads
        .mark_verification_failed(with_digest, Some(SHA_B), "摘要不匹配")
        .await?;
    downloads
        .mark_verification_failed(without_digest, None, "摘要无法计算")
        .await?;

    let failed = downloads.get_by_id(with_digest).await?.expect("任务存在");
    assert_eq!(failed.status, "failed");
    assert_eq!(failed.actual_sha256.as_deref(), Some(SHA_B));
    assert_eq!(failed.error.as_deref(), Some("摘要不匹配"));

    let missing = downloads
        .get_by_id(without_digest)
        .await?
        .expect("任务存在");
    assert_eq!(missing.status, "failed");
    assert_eq!(missing.actual_sha256, None);
    Ok(())
}
