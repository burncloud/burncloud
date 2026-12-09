#![allow(
    clippy::disallowed_types,
    reason = "JSON-RPC 测试夹具需要构造动态协议响应"
)]
#![allow(
    clippy::panic_in_result_fn,
    reason = "测试断言用于在首个不变量失败时终止用例"
)]

use super::*;
use mockito::Matcher;
use serde_json::{json, Value};
use std::error::Error;
use std::path::Path;
use std::result::Result as TestResult;
use std::sync::Arc;
use url::Url;

#[expect(
    clippy::too_many_arguments,
    reason = "测试夹具按 edl JSON-RPC 响应字段逐项构造协议对象"
)]
fn task_status_json(
    task_id: &str,
    url: &str,
    file_path: &Path,
    directory: &Path,
    status: &str,
    supports_range: bool,
    etag: Option<&str>,
    downloaded: u64,
    error_message: Option<&str>,
) -> Value {
    json!({
        "id": task_id,
        "url": url,
        "file_path": file_path,
        "total_size": 10,
        "supports_range": supports_range,
        "etag": etag,
        "segments": [{
            "index": 0,
            "start": 0,
            "end": 10,
            "downloaded": downloaded,
            "status": "Error",
        }],
        "status": status,
        "download_dir": directory,
        "error_message": error_message,
    })
}

fn task_snapshot(
    task_id: i64,
    executor_task_id: &str,
    url: &str,
    directory: &Path,
    filename: &str,
) -> TaskMonitorSnapshot {
    TaskMonitorSnapshot {
        task_id,
        executor_task_id: executor_task_id.to_string(),
        url: url.to_string(),
        download_dir: directory.to_path_buf(),
        filename: filename.to_string(),
        status: DownloadTaskStatus::Downloading,
        retry_count: 0,
    }
}

#[test]
fn parses_only_exquisite_download_task_states() {
    assert_eq!(
        ExecutorStatus::parse("Pending"),
        Some(ExecutorStatus::Pending)
    );
    assert_eq!(
        ExecutorStatus::parse("Downloading"),
        Some(ExecutorStatus::Downloading)
    );
    assert_eq!(
        ExecutorStatus::parse("Paused"),
        Some(ExecutorStatus::Paused)
    );
    assert_eq!(
        ExecutorStatus::parse("Completed"),
        Some(ExecutorStatus::Completed)
    );
    assert_eq!(ExecutorStatus::parse("Error"), Some(ExecutorStatus::Error));
    assert_eq!(ExecutorStatus::parse("active"), None);
}

#[test]
fn retries_transient_http_and_transport_errors_only() {
    assert!(is_retryable_error("HEAD request returned status 503"));
    assert!(is_retryable_error(
        "download failed with status 429 Too Many Requests"
    ));
    assert!(is_retryable_error("segment request failed: timed out"));
    assert!(is_retryable_error("connection reset by peer"));
    assert!(!is_retryable_error("HEAD request returned status 404"));
    assert!(!is_retryable_error(
        "download failed with status 401 Unauthorized"
    ));
    assert!(!is_retryable_error("invalid content length"));
}

#[test]
fn error_logs_redact_urls_with_signed_query_parameters() {
    let message = "request failed for https://example.invalid/file?token=secret&expires=123";
    let redacted = redact_urls(message);

    assert!(redacted.contains("request failed for [URL 已脱敏]"));
    assert!(!redacted.contains("secret"));
    assert!(!redacted.contains("expires"));
}

#[tokio::test]
async fn resumes_only_when_executor_checkpoint_matches_source_target_and_files(
) -> TestResult<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let url = "https://example.invalid/model.bin";
    let task_id = "executor-1";
    let part_path = directory.join(format!("{task_id}.part0"));
    tokio::fs::write(&part_path, b"12345").await?;
    let task: ExecutorTaskStatus = serde_json::from_value(task_status_json(
        task_id,
        url,
        &directory.join("model.bin"),
        &directory,
        "Error",
        true,
        Some("\"entity-1\""),
        5,
        Some("segment request failed"),
    ))?;
    let snapshot = task_snapshot(7, task_id, url, &directory, "model.bin");

    assert!(checkpoint_is_valid(&task, &snapshot).await);

    let mut mismatched_directory = task;
    mismatched_directory.download_dir = temp.path().join("other");
    assert!(!checkpoint_is_valid(&mismatched_directory, &snapshot).await);

    tokio::fs::write(&part_path, b"1234").await?;
    mismatched_directory.download_dir = directory.clone();
    assert!(!checkpoint_is_valid(&mismatched_directory, &snapshot).await);
    Ok(())
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "集成场景需在同一用例验证重试 RPC 顺序与持久化结果"
)]
async fn retry_keeps_stable_task_id_and_replaces_executor_mapping() -> TestResult<(), Box<dyn Error>>
{
    let mut server = mockito::Server::new_async().await;
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let url = "https://example.invalid/model.bin";
    let target = directory.join("model.bin");
    let old_status = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tellStatus",
            "params": ["executor-old"],
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": task_status_json(
                    "executor-old",
                    url,
                    &target,
                    &directory,
                    "Error",
                    false,
                    None,
                    4,
                    Some("segment request failed"),
                ),
            })
            .to_string(),
        )
        .expect(1)
        .create_async()
        .await;
    let remove_old = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "remove",
            "params": ["executor-old"],
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"jsonrpc":"2.0","id":2,"result":"executor-old"}"#)
        .expect(1)
        .create_async()
        .await;
    let add_retry = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "addUri",
            "params": {
                "url": url,
                "out": target.to_string_lossy(),
            },
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"jsonrpc":"2.0","id":3,"result":"executor-new"}"#)
        .expect(1)
        .create_async()
        .await;
    let query_retry = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tellStatus",
            "params": ["executor-new"],
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(
            json!({
                "jsonrpc": "2.0",
                "id": 4,
                "result": task_status_json(
                    "executor-new",
                    url,
                    &target,
                    &directory,
                    "Downloading",
                    true,
                    Some("\"entity-2\""),
                    0,
                    None,
                ),
            })
            .to_string(),
        )
        .expect(1)
        .create_async()
        .await;

    let endpoint = Url::parse(&format!("{}/jsonrpc", server.url()))?;
    let executor = ExecutorRuntime::new_for_test(endpoint)?;
    let database = burncloud_database::create_database_with_url(&burncloud_database::sqlite_url(
        &temp
            .path()
            .join("monitor-retry.db")
            .to_string_lossy()
            .replace('\\', "/"),
        cfg!(windows),
        true,
    ))
    .await?;
    let db = burncloud_database_sys::DownloadDB::new_shared_db(Arc::new(database)).await?;
    let task_id = db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    let states = Mutex::new(std::collections::HashMap::from([(
        task_id,
        TaskRuntimeState {
            task_id,
            executor_task_id: "executor-old".to_string(),
            url: url.to_string(),
            download_dir: directory.clone(),
            filename: "model.bin".to_string(),
            status: DownloadTaskStatus::Queued,
            verification_required: false,
            retry_count: 0,
            total_bytes: None,
            completed_bytes: 0,
            download_speed: 0,
            last_progress_at: Instant::now(),
            waiters: Vec::new(),
        },
    )]));
    let task_lock = Mutex::new(());

    monitor_task(&executor, &db, &states, &task_lock, task_id, "executor-old").await?;

    let state = states.lock().await;
    let state = state.get(&task_id).ok_or("运行期任务映射丢失")?;
    assert_eq!(state.task_id, task_id);
    assert_eq!(state.executor_task_id, "executor-new");
    assert_eq!(state.retry_count, 1);
    let record = db.get_by_id(task_id).await?.ok_or("任务记录丢失")?;
    assert_eq!(record.status, "downloading");

    old_status.assert_async().await;
    remove_old.assert_async().await;
    add_retry.assert_async().await;
    query_retry.assert_async().await;
    Ok(())
}

#[tokio::test]
async fn missing_runtime_mapping_ignores_a_late_completed_poll() -> TestResult<(), Box<dyn Error>> {
    let mut server = mockito::Server::new_async().await;
    let temp = tempfile::tempdir()?;
    let directory = temp.path().canonicalize()?;
    let url = "https://example.invalid/model.bin";
    let target = directory.join("model.bin");
    let mock = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tellStatus",
            "params": ["executor-stale"],
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": task_status_json(
                    "executor-stale",
                    url,
                    &target,
                    &directory,
                    "Completed",
                    false,
                    None,
                    10,
                    None,
                ),
            })
            .to_string(),
        )
        .expect(1)
        .create_async()
        .await;
    let endpoint = Url::parse(&format!("{}/jsonrpc", server.url()))?;
    let executor = ExecutorRuntime::new_for_test(endpoint)?;
    let database = burncloud_database::create_database_with_url(&burncloud_database::sqlite_url(
        &temp
            .path()
            .join("monitor-stale.db")
            .to_string_lossy()
            .replace('\\', "/"),
        cfg!(windows),
        true,
    ))
    .await?;
    let db = burncloud_database_sys::DownloadDB::new_shared_db(Arc::new(database)).await?;
    let task_id = db
        .insert_task(url, &directory.to_string_lossy(), "model.bin")
        .await?;
    db.mark_cancelled(task_id).await?;
    let states = Mutex::new(std::collections::HashMap::new());
    let task_lock = Mutex::new(());

    monitor_task(
        &executor,
        &db,
        &states,
        &task_lock,
        task_id,
        "executor-stale",
    )
    .await?;

    let record = db.get_by_id(task_id).await?.ok_or("任务记录丢失")?;
    assert_eq!(record.status, "cancelled");
    mock.assert_async().await;
    Ok(())
}
