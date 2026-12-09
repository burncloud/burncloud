#![allow(
    clippy::panic_in_result_fn,
    reason = "测试断言用于在首个不变量失败时终止用例"
)]

use std::error::Error;
use std::sync::Arc;
use url::Url;

fn test_manager(
    db: burncloud_database_sys::DownloadDB,
) -> Result<super::DownloadManager, Box<dyn Error>> {
    let endpoint = Url::parse("http://127.0.0.1:1/jsonrpc")?;
    let executor = crate::executor::ExecutorRuntime::new_for_test(endpoint)?;
    Ok(super::DownloadManager {
        executor: Arc::new(executor),
        db: Arc::new(db),
        task_states: Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
        start_lock: tokio::sync::Mutex::new(()),
        task_lock: Arc::new(tokio::sync::Mutex::new(())),
        cancellation: Default::default(),
        monitor: None,
    })
}

#[tokio::test]
async fn persisted_progress_and_verified_file_are_reused_without_executor(
) -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let database = burncloud_database::create_database_with_url(&burncloud_database::sqlite_url(
        &temp
            .path()
            .join("test.db")
            .to_string_lossy()
            .replace('\\', "/"),
        cfg!(windows),
        true,
    ))
    .await?;
    let store = burncloud_database_sys::DownloadDB::new_with_db(database).await?;
    let manager = test_manager(store)?;
    let url = "https://huggingface.co/org/model/resolve/main/model.gguf";
    let dir = directory.to_string_lossy();
    let id = manager.db.insert_task(url, &dir, "model").await?;
    let checksum = "sha256:84d89877f0d4041efb6bf91a16f0248f2fd573e6af05c19f96bedb9f882f7882";
    manager
        .set_task_identity(
            id,
            "org/model",
            "huggingface",
            "main",
            "model.gguf",
            url,
            checksum,
        )
        .await?;
    manager
        .db
        .update_task_progress(id, "downloading", (10, 5, 2))
        .await?;
    let snapshot = manager.get_task(id).await?.ok_or("快照不存在")?;
    assert_eq!(
        (
            snapshot.completed_bytes,
            snapshot.total_bytes,
            snapshot.download_speed
        ),
        (5, Some(10), 2)
    );

    let path = directory.join("model");
    tokio::fs::write(&path, b"0123456789").await?;
    manager
        .db
        .mark_completed(id, &path.to_string_lossy(), 10, 10, true)
        .await?;
    manager.mark_task_verified(id, checksum).await?;

    let record = manager
        .find_reusable_record(url, &dir, "model")
        .await?
        .ok_or("已校验文件应可复用")?;
    let reused = super::handle_from_record(&record)?;
    assert_eq!(reused.task_id, id);
    assert_eq!(reused.status, super::DownloadTaskStatus::Succeeded);
    assert_eq!(manager.wait_for_task(id).await?, path);
    assert!(manager.cancel_task(id).await.is_err());
    Ok(())
}
