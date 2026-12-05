use std::error::Error as StdError;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::time::{interval, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use crate::error::{DownloadError, Result};
use crate::executor::ExecutorRuntime;
use crate::manager::{DownloadTaskStatus, TaskRuntimeState, MAX_RETRIES};
use crate::operations::settle_task;

const MONITOR_INTERVAL: Duration = Duration::from_secs(1);

pub(super) async fn monitor_loop(
    executor: Arc<ExecutorRuntime>,
    db: Arc<burncloud_database_sys::DownloadDB>,
    states: Arc<Mutex<std::collections::HashMap<i64, TaskRuntimeState>>>,
    task_lock: Arc<Mutex<()>>,
    cancellation: CancellationToken,
) {
    let mut ticker = interval(MONITOR_INTERVAL);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    tracing::info!("edl 下载任务监控循环已启动");

    loop {
        tokio::select! {
            _ = cancellation.cancelled() => break,
            _ = ticker.tick() => {
                let tasks = {
                    let states = states.lock().await;
                    states
                        .iter()
                        .filter(|(_, state)| !is_terminal(state.status))
                        .map(|(task_id, state)| (*task_id, state.executor_task_id.clone()))
                        .collect::<Vec<_>>()
                };
                for (task_id, executor_task_id) in tasks {
                    tokio::select! {
                        _ = cancellation.cancelled() => break,
                        result = monitor_task(
                            &executor,
                            &db,
                            &states,
                            &task_lock,
                            task_id,
                            &executor_task_id,
                        ) => {
                            match result {
                                Ok(()) => {}
                                Err(error) if is_missing_executor_task(&error) => {
                                    tracing::warn!(
                                        task_id,
                                        executor_task_id = %executor_task_id,
                                        error = ?error,
                                        "edl 任务已不存在，提交失败结算"
                                    );
                                    if let Err(settlement_error) = settle_task(
                                        &task_lock,
                                        &db,
                                        &states,
                                        task_id,
                                        Err(error),
                                    ).await {
                                        tracing::error!(
                                            task_id,
                                            error = ?settlement_error,
                                            "edl 缺失任务结算失败"
                                        );
                                    }
                                }
                                Err(error) if is_transient_executor_error(&error) => tracing::warn!(
                                    task_id,
                                    executor_task_id = %executor_task_id,
                                    error = ?error,
                                    "查询 edl 任务失败，将在下一轮重试查询"
                                ),
                                Err(error) => {
                                    tracing::error!(
                                        task_id,
                                        executor_task_id = %executor_task_id,
                                        error = ?error,
                                        "edl 任务响应无效或状态更新失败，提交失败结算"
                                    );
                                    if let Err(settlement_error) = settle_task(
                                        &task_lock,
                                        &db,
                                        &states,
                                        task_id,
                                        Err(error),
                                    ).await {
                                        tracing::error!(
                                            task_id,
                                            error = ?settlement_error,
                                            "edl 任务错误结算失败"
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    tracing::info!("edl 下载任务监控循环已退出");
}

async fn monitor_task(
    executor: &ExecutorRuntime,
    db: &burncloud_database_sys::DownloadDB,
    states: &Mutex<std::collections::HashMap<i64, TaskRuntimeState>>,
    task_lock: &Mutex<()>,
    task_id: i64,
    executor_task_id: &str,
) -> Result<()> {
    let value = executor.rpc_client.task_status(executor_task_id).await?;
    let task: ExecutorTaskStatus = serde_json::from_value(value)
        .map_err(|error| invalid_executor_record(format!("无法解析 edl 任务状态：{error}")))?;
    let status = ExecutorStatus::parse(&task.status)
        .ok_or_else(|| invalid_executor_record(format!("edl 返回未知任务状态：{}", task.status)))?;
    let completed_bytes = task.downloaded_bytes()?;
    let snapshot = {
        let states = states.lock().await;
        let Some(state) = states.get(&task_id) else {
            return Ok(());
        };
        if state.executor_task_id != executor_task_id || is_terminal(state.status) {
            return Ok(());
        }
        TaskMonitorSnapshot::from_state(task_id, state)
    };

    validate_executor_target(&task, executor_task_id, &snapshot)?;
    match status {
        ExecutorStatus::Error => {
            let error = task
                .error_message
                .as_deref()
                .filter(|message| !message.trim().is_empty())
                .unwrap_or("edl 下载任务失败");
            if snapshot.retry_count < MAX_RETRIES && is_retryable_error(error) {
                match retry_task(executor, db, states, task_lock, &snapshot, &task).await {
                    Ok(()) => Ok(()),
                    Err(retry_error) => {
                        tracing::error!(
                            task_id,
                            retry = snapshot.retry_count + 1,
                            error_chain = %error_chain_for_log(&retry_error),
                            "edl 下载任务重试失败"
                        );
                        settle_task(task_lock, db, states, task_id, Err(retry_error)).await
                    }
                }
            } else {
                settle_task(
                    task_lock,
                    db,
                    states,
                    task_id,
                    Err(DownloadError::Failed(error.to_string())),
                )
                .await
            }
        }
        ExecutorStatus::Completed => {
            persist_progress(
                db,
                states,
                task_lock,
                &snapshot,
                DownloadTaskStatus::Downloading,
                known_total(task.total_size),
                completed_bytes,
            )
            .await?;
            settle_task(task_lock, db, states, task_id, Ok(task.file_path)).await
        }
        ExecutorStatus::Pending | ExecutorStatus::Downloading | ExecutorStatus::Paused => {
            let status = match status {
                ExecutorStatus::Pending if snapshot.status == DownloadTaskStatus::Queued => {
                    DownloadTaskStatus::Queued
                }
                _ => DownloadTaskStatus::Downloading,
            };
            persist_progress(
                db,
                states,
                task_lock,
                &snapshot,
                status,
                known_total(task.total_size),
                completed_bytes,
            )
            .await
        }
    }
}

async fn persist_progress(
    db: &burncloud_database_sys::DownloadDB,
    states: &Mutex<std::collections::HashMap<i64, TaskRuntimeState>>,
    task_lock: &Mutex<()>,
    snapshot: &TaskMonitorSnapshot,
    status: DownloadTaskStatus,
    total_bytes: Option<u64>,
    completed_bytes: u64,
) -> Result<()> {
    let _task_guard = task_lock.lock().await;
    let mut states = states.lock().await;
    let Some(state) = states.get_mut(&snapshot.task_id) else {
        return Ok(());
    };
    if state.executor_task_id != snapshot.executor_task_id || is_terminal(state.status) {
        return Ok(());
    }
    if completed_bytes < state.completed_bytes
        || total_bytes.is_some_and(|total| completed_bytes > total)
    {
        return Err(invalid_executor_record(format!(
            "edl 任务 {} 的进度与已观察记录不一致",
            snapshot.executor_task_id
        )));
    }

    let progress_changed = state.status != status
        || state.total_bytes != total_bytes
        || state.completed_bytes != completed_bytes;
    let now = Instant::now();
    let elapsed_ms = now
        .saturating_duration_since(state.last_progress_at)
        .as_millis()
        .max(1);
    let byte_delta = completed_bytes.saturating_sub(state.completed_bytes);
    let speed = u64::try_from(u128::from(byte_delta).saturating_mul(1_000) / elapsed_ms)
        .unwrap_or(u64::MAX);

    if progress_changed {
        db.update_task_progress(
            snapshot.task_id,
            database_status(status),
            (
                database_bytes(total_bytes.unwrap_or(0))?,
                database_bytes(completed_bytes)?,
                database_bytes(speed)?,
            ),
        )
        .await?;
        tracing::debug!(
            task_id = snapshot.task_id,
            status = database_status(status),
            completed_bytes,
            total_bytes,
            "edl 下载进度已更新"
        );
    }
    state.status = status;
    state.total_bytes = total_bytes;
    state.completed_bytes = completed_bytes;
    state.download_speed = speed;
    state.last_progress_at = now;
    Ok(())
}

async fn retry_task(
    executor: &ExecutorRuntime,
    db: &burncloud_database_sys::DownloadDB,
    states: &Mutex<std::collections::HashMap<i64, TaskRuntimeState>>,
    task_lock: &Mutex<()>,
    snapshot: &TaskMonitorSnapshot,
    failed_task: &ExecutorTaskStatus,
) -> Result<()> {
    let _task_guard = task_lock.lock().await;
    {
        let states = states.lock().await;
        let Some(state) = states.get(&snapshot.task_id) else {
            return Ok(());
        };
        if state.executor_task_id != snapshot.executor_task_id
            || is_terminal(state.status)
            || state.retry_count != snapshot.retry_count
        {
            return Ok(());
        }
    }

    let resume_candidate = checkpoint_is_valid(failed_task, snapshot).await;
    let mut old_task_removed = false;
    if !resume_candidate {
        tracing::warn!(
            task_id = snapshot.task_id,
            retry = snapshot.retry_count + 1,
            "edl 检查点未通过来源、目标或偏移校验，将清理后从头重试"
        );
        executor
            .rpc_client
            .remove_task(&snapshot.executor_task_id)
            .await?;
        old_task_removed = true;
    }

    let target = snapshot.download_dir.join(&snapshot.filename);
    let mut new_executor_task_id = executor
        .rpc_client
        .add_uri(&snapshot.url, &target.to_string_lossy())
        .await?;
    let mut new_task = match read_executor_task(executor, &new_executor_task_id).await {
        Ok(task) => task,
        Err(error) => {
            return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
        }
    };
    if let Err(error) = validate_executor_target(&new_task, &new_executor_task_id, snapshot) {
        return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
    }

    if resume_candidate
        && new_executor_task_id == snapshot.executor_task_id
        && !resumed_checkpoint_is_valid(&new_task, snapshot, failed_task).await
    {
        tracing::warn!(
            task_id = snapshot.task_id,
            retry = snapshot.retry_count + 1,
            "edl 未确认原检查点，清理该重试并从头开始"
        );
        executor
            .rpc_client
            .remove_task(&new_executor_task_id)
            .await?;
        old_task_removed = true;
        new_executor_task_id = executor
            .rpc_client
            .add_uri(&snapshot.url, &target.to_string_lossy())
            .await?;
        new_task = match read_executor_task(executor, &new_executor_task_id).await {
            Ok(task) => task,
            Err(error) => {
                return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
            }
        };
        if let Err(error) = validate_executor_target(&new_task, &new_executor_task_id, snapshot) {
            return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
        }
        if new_executor_task_id == snapshot.executor_task_id {
            let cleanup = executor.rpc_client.remove_task(&new_executor_task_id).await;
            return Err(match cleanup {
                Ok(()) => invalid_executor_record("清理 edl 检查点后仍复用了旧任务 ID"),
                Err(cleanup) => DownloadError::Compensation {
                    operation: "清理 edl 检查点后仍复用了旧任务 ID".to_string(),
                    cleanup: cleanup.to_string(),
                },
            });
        }
    }
    if !resume_candidate && new_executor_task_id == snapshot.executor_task_id {
        executor
            .rpc_client
            .remove_task(&new_executor_task_id)
            .await?;
        old_task_removed = true;
        new_executor_task_id = executor
            .rpc_client
            .add_uri(&snapshot.url, &target.to_string_lossy())
            .await?;
        new_task = match read_executor_task(executor, &new_executor_task_id).await {
            Ok(task) => task,
            Err(error) => {
                return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
            }
        };
        if let Err(error) = validate_executor_target(&new_task, &new_executor_task_id, snapshot) {
            return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
        }
        if new_executor_task_id == snapshot.executor_task_id {
            let cleanup = executor.rpc_client.remove_task(&new_executor_task_id).await;
            return Err(match cleanup {
                Ok(()) => invalid_executor_record("从头重试仍复用了旧执行器任务 ID"),
                Err(cleanup) => DownloadError::Compensation {
                    operation: "从头重试仍复用了旧执行器任务 ID".to_string(),
                    cleanup: cleanup.to_string(),
                },
            });
        }
    }

    if !old_task_removed && new_executor_task_id != snapshot.executor_task_id {
        if let Err(error) = executor
            .rpc_client
            .remove_task(&snapshot.executor_task_id)
            .await
        {
            let cleanup = executor
                .rpc_client
                .remove_task(&new_executor_task_id)
                .await
                .err();
            return Err(match cleanup {
                Some(cleanup) => DownloadError::Compensation {
                    operation: error.to_string(),
                    cleanup: cleanup.to_string(),
                },
                None => error,
            });
        }
    }

    let completed_bytes = match new_task.downloaded_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
        }
    };
    let total_length = match database_bytes(known_total(new_task.total_size).unwrap_or(0)) {
        Ok(total_length) => total_length,
        Err(error) => {
            return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
        }
    };
    let completed_length = match database_bytes(completed_bytes) {
        Ok(completed_length) => completed_length,
        Err(error) => {
            return Err(cleanup_retry_task(executor, &new_executor_task_id, error).await);
        }
    };
    if let Err(error) = db
        .update_task_progress(
            snapshot.task_id,
            "downloading",
            (total_length, completed_length, 0),
        )
        .await
    {
        let cleanup_error = executor
            .rpc_client
            .remove_task(&new_executor_task_id)
            .await
            .err();
        return Err(match cleanup_error {
            Some(cleanup) => DownloadError::Compensation {
                operation: format!("持久化重试进度失败：{error}"),
                cleanup: cleanup.to_string(),
            },
            None => error.into(),
        });
    }

    let retry_count = i64::from(snapshot.retry_count.saturating_add(1));
    if let Err(error) = db
        .update_task_retry_count(snapshot.task_id, retry_count)
        .await
    {
        return Err(cleanup_retry_task(executor, &new_executor_task_id, error.into()).await);
    }

    let mut states = states.lock().await;
    if let Some(state) = states.get_mut(&snapshot.task_id) {
        if state.executor_task_id != snapshot.executor_task_id || is_terminal(state.status) {
            return Ok(());
        }
        state.executor_task_id = new_executor_task_id.clone();
        state.status = DownloadTaskStatus::Downloading;
        state.retry_count = state.retry_count.saturating_add(1);
        state.total_bytes = known_total(new_task.total_size);
        state.completed_bytes = completed_bytes;
        state.download_speed = 0;
        state.last_progress_at = Instant::now();
        tracing::info!(
            task_id = snapshot.task_id,
            retry = state.retry_count,
            resumed = new_executor_task_id == snapshot.executor_task_id,
            "edl 已接受运行期重试"
        );
    }
    Ok(())
}

async fn read_executor_task(
    executor: &ExecutorRuntime,
    executor_task_id: &str,
) -> Result<ExecutorTaskStatus> {
    let value = executor.rpc_client.task_status(executor_task_id).await?;
    serde_json::from_value(value)
        .map_err(|error| invalid_executor_record(format!("无法解析 edl 重试任务：{error}")))
}

async fn checkpoint_is_valid(task: &ExecutorTaskStatus, snapshot: &TaskMonitorSnapshot) -> bool {
    let Some(total) = task.total_size.filter(|total| *total > 0) else {
        return false;
    };
    if task.url != snapshot.url
        || task.file_path != snapshot.download_dir.join(&snapshot.filename)
        || task.download_dir != snapshot.download_dir
        || !task.supports_range
        || task.etag.as_deref().is_none_or(str::is_empty)
    {
        return false;
    }
    if !task.segments_are_contiguous(total) {
        return false;
    }
    for segment in &task.segments {
        let part_path = task
            .download_dir
            .join(format!("{}.part{}", task.id, segment.index));
        match tokio::fs::metadata(part_path).await {
            Ok(metadata) if metadata.is_file() && metadata.len() == segment.downloaded => {}
            Err(error)
                if segment.downloaded == 0 && error.kind() == std::io::ErrorKind::NotFound => {}
            _ => return false,
        }
    }
    task.downloaded_bytes()
        .is_ok_and(|bytes| bytes > 0 && bytes < total)
}

async fn resumed_checkpoint_is_valid(
    task: &ExecutorTaskStatus,
    snapshot: &TaskMonitorSnapshot,
    previous: &ExecutorTaskStatus,
) -> bool {
    if task.etag != previous.etag || task.total_size != previous.total_size {
        return false;
    }
    if !checkpoint_is_valid(task, snapshot).await {
        return false;
    }
    match (task.downloaded_bytes(), previous.downloaded_bytes()) {
        (Ok(current), Ok(previous)) => current >= previous,
        _ => false,
    }
}

fn validate_executor_target(
    task: &ExecutorTaskStatus,
    expected_executor_task_id: &str,
    snapshot: &TaskMonitorSnapshot,
) -> Result<()> {
    if task.id != expected_executor_task_id || task.id.is_empty() {
        return Err(invalid_executor_record("edl 返回的任务 ID 与请求不一致"));
    }
    let target = snapshot.download_dir.join(&snapshot.filename);
    if !task.file_path.is_absolute() || task.file_path != target {
        return Err(invalid_executor_record(format!(
            "edl 任务 {} 的最终路径与登记目标不一致",
            task.id
        )));
    }
    Ok(())
}

fn is_retryable_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    if let Some(code) = http_status_code(&lower) {
        return code == 408 || code == 429 || (500..600).contains(&code);
    }
    [
        "request failed",
        "error reading chunk",
        "timed out",
        "timeout",
        "connection reset",
        "connection refused",
        "temporarily unavailable",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn http_status_code(message: &str) -> Option<u16> {
    for marker in ["status ", "status code "] {
        let Some((_, suffix)) = message.split_once(marker) else {
            continue;
        };
        let digits = suffix
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>();
        if let Ok(code) = digits.parse() {
            return Some(code);
        }
    }
    None
}

fn is_missing_executor_task(error: &DownloadError) -> bool {
    error
        .to_string()
        .to_ascii_lowercase()
        .contains("task not found")
}

fn is_transient_executor_error(error: &DownloadError) -> bool {
    matches!(error, DownloadError::Executor(_)) && !is_missing_executor_task(error)
}

fn is_terminal(status: DownloadTaskStatus) -> bool {
    matches!(
        status,
        DownloadTaskStatus::Succeeded | DownloadTaskStatus::Failed | DownloadTaskStatus::Cancelled
    )
}

fn database_status(status: DownloadTaskStatus) -> &'static str {
    match status {
        DownloadTaskStatus::Queued => "queued",
        DownloadTaskStatus::Downloading => "downloading",
        DownloadTaskStatus::Verifying
        | DownloadTaskStatus::Succeeded
        | DownloadTaskStatus::Failed
        | DownloadTaskStatus::Cancelled => "downloading",
    }
}

fn database_bytes(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| invalid_executor_record("edl 字节数超出数据库范围"))
}

fn known_total(total_bytes: Option<u64>) -> Option<u64> {
    total_bytes.filter(|total| *total > 0)
}

fn invalid_executor_record(message: impl Into<String>) -> DownloadError {
    DownloadError::InvalidRecord(message.into())
}

fn error_chain_for_log(error: &dyn StdError) -> String {
    let mut messages = Vec::new();
    let mut current = Some(error);
    while let Some(source) = current {
        messages.push(redact_urls(&source.to_string()));
        current = source.source();
    }
    messages.join(" <- ")
}

fn redact_urls(message: &str) -> String {
    let mut redacted = String::with_capacity(message.len());
    let mut remaining = message;

    loop {
        let https = remaining.find("https://");
        let http = remaining.find("http://");
        let (start, scheme_length) = match (http, https) {
            (Some(http), Some(https)) if https < http => (https, "https://".len()),
            (Some(http), _) => (http, "http://".len()),
            (None, Some(https)) => (https, "https://".len()),
            (None, None) => {
                redacted.push_str(remaining);
                break;
            }
        };

        redacted.push_str(&remaining[..start]);
        redacted.push_str("[URL 已脱敏]");
        let url_start = start + scheme_length;
        let (url_length, delimiter_length) = remaining[url_start..]
            .char_indices()
            .find(|(_, character)| {
                character.is_whitespace() || matches!(character, ')' | ']' | '"' | '\'')
            })
            .map(|(index, character)| (index, character.len_utf8()))
            .unwrap_or((remaining.len() - url_start, 0));
        let url_end = url_start + url_length;
        let delimiter_end = url_end + delimiter_length;
        redacted.push_str(&remaining[url_end..delimiter_end]);
        remaining = &remaining[delimiter_end..];
    }

    redacted
}

async fn cleanup_retry_task(
    executor: &ExecutorRuntime,
    executor_task_id: &str,
    operation: DownloadError,
) -> DownloadError {
    match executor.rpc_client.remove_task(executor_task_id).await {
        Ok(()) => operation,
        Err(cleanup) => DownloadError::Compensation {
            operation: operation.to_string(),
            cleanup: cleanup.to_string(),
        },
    }
}

struct TaskMonitorSnapshot {
    task_id: i64,
    executor_task_id: String,
    url: String,
    download_dir: PathBuf,
    filename: String,
    status: DownloadTaskStatus,
    retry_count: u8,
}

impl TaskMonitorSnapshot {
    fn from_state(task_id: i64, state: &TaskRuntimeState) -> Self {
        Self {
            task_id,
            executor_task_id: state.executor_task_id.clone(),
            url: state.url.clone(),
            download_dir: state.download_dir.clone(),
            filename: state.filename.clone(),
            status: state.status,
            retry_count: state.retry_count,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ExecutorTaskStatus {
    id: String,
    url: String,
    file_path: PathBuf,
    total_size: Option<u64>,
    supports_range: bool,
    etag: Option<String>,
    segments: Vec<ExecutorSegment>,
    status: String,
    download_dir: PathBuf,
    error_message: Option<String>,
}

impl ExecutorTaskStatus {
    fn downloaded_bytes(&self) -> Result<u64> {
        self.segments.iter().try_fold(0_u64, |total, segment| {
            if segment.end < segment.start || segment.downloaded > segment.end - segment.start {
                return Err(invalid_executor_record(format!(
                    "edl 任务 {} 返回了无效分片偏移",
                    self.id
                )));
            }
            total.checked_add(segment.downloaded).ok_or_else(|| {
                invalid_executor_record(format!("edl 任务 {} 的字节数溢出", self.id))
            })
        })
    }

    fn segments_are_contiguous(&self, total: u64) -> bool {
        if self.segments.is_empty() {
            return false;
        }
        let mut offset = 0_u64;
        for (index, segment) in self.segments.iter().enumerate() {
            if segment.index != index as u32
                || segment.start != offset
                || segment.end < segment.start
                || segment.downloaded > segment.end - segment.start
            {
                return false;
            }
            offset = segment.end;
        }
        offset == total
    }
}

#[derive(Debug, Deserialize)]
struct ExecutorSegment {
    index: u32,
    start: u64,
    end: u64,
    downloaded: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExecutorStatus {
    Pending,
    Downloading,
    Paused,
    Completed,
    Error,
}

impl ExecutorStatus {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "Pending" => Some(Self::Pending),
            "Downloading" => Some(Self::Downloading),
            "Paused" => Some(Self::Paused),
            "Completed" => Some(Self::Completed),
            "Error" => Some(Self::Error),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/support/monitor_helpers.rs"]
mod monitor_helpers_tests;
