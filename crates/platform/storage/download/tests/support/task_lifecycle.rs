#![allow(
    clippy::panic_in_result_fn,
    reason = "测试断言用于在首个不变量失败时终止用例"
)]

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use mockito::Matcher;
use serde_json::json;
use url::Url;

async fn test_database(
    directory: &Path,
) -> Result<
    (
        Arc<burncloud_database::Database>,
        burncloud_database_sys::DownloadDB,
    ),
    Box<dyn Error>,
> {
    let database = Arc::new(
        burncloud_database::create_database_with_url(&burncloud_database::sqlite_url(
            &directory
                .join("task-lifecycle.db")
                .to_string_lossy()
                .replace('\\', "/"),
            cfg!(windows),
            true,
        ))
        .await?,
    );
    let downloads =
        burncloud_database_sys::DownloadDB::new_shared_db(Arc::clone(&database)).await?;
    Ok((database, downloads))
}

fn test_manager(
    db: burncloud_database_sys::DownloadDB,
    endpoint: Url,
) -> Result<super::DownloadManager, Box<dyn Error>> {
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

fn runtime_state(
    task_id: i64,
    url: &str,
    directory: &Path,
    filename: &str,
    status: super::DownloadTaskStatus,
) -> crate::manager::TaskRuntimeState {
    crate::manager::TaskRuntimeState {
        task_id,
        executor_task_id: "edl-task-1".to_string(),
        url: url.to_string(),
        download_dir: directory.to_path_buf(),
        filename: filename.to_string(),
        status,
        verification_required: false,
        retry_count: 0,
        total_bytes: Some(10),
        completed_bytes: 5,
        download_speed: 2,
        last_progress_at: std::time::Instant::now(),
        waiters: Vec::new(),
    }
}

#[tokio::test]
async fn merges_runtime_progress_and_rejects_corrupt_persisted_bytes() -> Result<(), Box<dyn Error>>
{
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let (database, store) = test_database(temp.path()).await?;
    let endpoint = Url::parse("http://127.0.0.1:1/jsonrpc")?;
    let manager = Arc::new(test_manager(store, endpoint)?);
    let url = "https://example.invalid/model.bin";
    let task_id = manager
        .db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    manager
        .db
        .update_task_progress(task_id, "downloading", (10, 5, 2))
        .await?;

    let mut state = runtime_state(
        task_id,
        url,
        &directory,
        "model.bin",
        super::DownloadTaskStatus::Downloading,
    );
    state.total_bytes = Some(12);
    state.completed_bytes = 8;
    state.download_speed = 4;
    manager.task_states.lock().await.insert(task_id, state);

    let snapshot = manager.get_task(task_id).await?.ok_or("快照不存在")?;
    assert_eq!(snapshot.status, super::DownloadTaskStatus::Downloading);
    assert_eq!(snapshot.total_bytes, Some(12));
    assert_eq!(snapshot.completed_bytes, 8);
    assert_eq!(snapshot.download_speed, 4);
    assert!(manager.get_task(0).await.is_err());

    database
        .execute_query_with_params(
            "UPDATE sys_downloads SET completed_length = '-1' WHERE id = ?",
            vec![task_id.to_string()],
        )
        .await?;
    assert!(manager.get_task(task_id).await.is_err());
    Ok(())
}

#[tokio::test]
async fn cancellation_persists_notifies_and_is_idempotent() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new_async().await;
    let mock = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "remove",
            "params": ["edl-task-1"],
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"jsonrpc":"2.0","id":1,"result":"edl-task-1"}"#)
        .expect(1)
        .create_async()
        .await;
    let endpoint = Url::parse(&format!("{}/jsonrpc", server.url()))?;
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let (_database, store) = test_database(temp.path()).await?;
    let manager = Arc::new(test_manager(store, endpoint)?);
    let url = "https://example.invalid/model.bin";
    let task_id = manager
        .db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    manager
        .db
        .update_task_progress(task_id, "downloading", (10, 5, 2))
        .await?;
    let state = runtime_state(
        task_id,
        url,
        &directory,
        "model.bin",
        super::DownloadTaskStatus::Downloading,
    );
    manager.task_states.lock().await.insert(task_id, state);
    let waiter_manager = Arc::clone(&manager);
    let waiter = tokio::spawn(async move { waiter_manager.wait_for_task(task_id).await });
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if manager
                .task_states
                .lock()
                .await
                .get(&task_id)
                .is_some_and(|state| state.waiters.len() == 1)
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await?;

    let cancelled = manager.cancel_task(task_id).await?;
    assert_eq!(cancelled.status, super::DownloadTaskStatus::Cancelled);
    assert!(waiter.await?.is_err());
    assert_eq!(
        manager.cancel_task(task_id).await?.status,
        super::DownloadTaskStatus::Cancelled
    );
    mock.assert_async().await;
    Ok(())
}

#[tokio::test]
async fn closed_waiter_channel_returns_notification_error() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let (_database, store) = test_database(temp.path()).await?;
    let manager = Arc::new(test_manager(
        store,
        Url::parse("http://127.0.0.1:1/jsonrpc")?,
    )?);
    let url = "https://example.invalid/model.bin";
    let task_id = manager
        .db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    manager
        .db
        .update_task_progress(task_id, "downloading", (10, 5, 2))
        .await?;
    manager.task_states.lock().await.insert(
        task_id,
        runtime_state(
            task_id,
            url,
            &directory,
            "model.bin",
            super::DownloadTaskStatus::Downloading,
        ),
    );

    let waiter_manager = Arc::clone(&manager);
    let waiter = tokio::spawn(async move { waiter_manager.wait_for_task(task_id).await });
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if manager
                .task_states
                .lock()
                .await
                .get(&task_id)
                .is_some_and(|state| state.waiters.len() == 1)
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await?;
    manager.task_states.lock().await.remove(&task_id);
    assert!(matches!(
        waiter.await?,
        Err(crate::DownloadError::NotificationClosed)
    ));
    Ok(())
}

#[tokio::test]
async fn verification_failure_cannot_overwrite_or_be_overwritten() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let (_database, store) = test_database(temp.path()).await?;
    let manager = test_manager(store, Url::parse("http://127.0.0.1:1/jsonrpc")?)?;
    let url = "https://example.invalid/model.bin";
    let task_id = manager
        .db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    manager
        .db
        .update_task_progress(task_id, "downloading", (4, 4, 1))
        .await?;
    let path = directory.join("model.bin");
    tokio::fs::write(&path, b"data").await?;
    manager
        .db
        .mark_completed(task_id, &path.to_string_lossy(), 4, 4, true)
        .await?;

    manager
        .mark_task_verification_failed(
            task_id,
            Some("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            "摘要不匹配",
        )
        .await?;
    let failed = manager.get_task(task_id).await?.ok_or("失败快照不存在")?;
    assert_eq!(failed.status, super::DownloadTaskStatus::Failed);
    assert!(manager
        .mark_task_verified(
            task_id,
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        )
        .await
        .is_err());
    assert_eq!(
        manager
            .get_task(task_id)
            .await?
            .ok_or("失败快照不存在")?
            .status,
        super::DownloadTaskStatus::Failed
    );
    Ok(())
}

#[tokio::test]
async fn successful_waiter_reloads_snapshot_and_checks_final_file() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let (_database, store) = test_database(temp.path()).await?;
    let manager = Arc::new(test_manager(
        store,
        Url::parse("http://127.0.0.1:1/jsonrpc")?,
    )?);
    let url = "https://example.invalid/model.bin";
    let task_id = manager
        .db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    manager
        .db
        .update_task_progress(task_id, "downloading", (4, 2, 1))
        .await?;
    manager.task_states.lock().await.insert(
        task_id,
        runtime_state(
            task_id,
            url,
            &directory,
            "model.bin",
            super::DownloadTaskStatus::Downloading,
        ),
    );

    let waiter_manager = Arc::clone(&manager);
    let waiter = tokio::spawn(async move { waiter_manager.wait_for_task(task_id).await });
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if manager
                .task_states
                .lock()
                .await
                .get(&task_id)
                .is_some_and(|state| state.waiters.len() == 1)
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await?;

    let path = directory.join("model.bin");
    tokio::fs::write(&path, b"data").await?;
    manager.finish_task(task_id, Ok(path.clone())).await?;
    assert_eq!(waiter.await??, path);
    assert_eq!(manager.wait_for_task(task_id).await?, path);

    tokio::fs::remove_file(&path).await?;
    assert!(manager.wait_for_task(task_id).await.is_err());
    Ok(())
}
