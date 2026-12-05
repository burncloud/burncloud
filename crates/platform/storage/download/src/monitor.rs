use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use burncloud_database_sys::DownloadDB;
use burncloud_download_aria2::{Aria2Manager, Aria2RpcClient, DownloadOptions};
use tokio::sync::Mutex;
use tokio::time::{interval, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use crate::error::{DownloadError, Result};
use crate::manager::{DownloadStatus, MonitorState};
use crate::utils::existing_database_file;

pub(super) async fn lifecycle_monitor_loop(
    executor: Arc<crate::executor::ExecutorRuntime>,
    cancellation: CancellationToken,
) {
    let mut ticker = interval(Duration::from_secs(1));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    tracing::info!(endpoint = %executor.endpoint, "edl 生命周期监控循环已启动");

    loop {
        tokio::select! {
            _ = cancellation.cancelled() => break,
            _ = ticker.tick() => {
                if let Err(error) = executor.rpc_client.get_global_stat().await {
                    tracing::error!(
                        endpoint = %executor.endpoint,
                        error = ?error,
                        "edl JSON-RPC 健康检查失败，监控循环退出"
                    );
                    break;
                }
            }
        }
    }

    tracing::info!("edl 生命周期监控循环已退出");
}

pub(super) async fn monitor_loop(
    aria2: Arc<Aria2Manager>,
    db: Arc<DownloadDB>,
    states: Arc<Mutex<std::collections::HashMap<String, MonitorState>>>,
    cancellation: CancellationToken,
) {
    let mut ticker = interval(Duration::from_millis(250));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = cancellation.cancelled() => break,
            _ = ticker.tick() => {
                let gids = states.lock().await.keys().cloned().collect::<Vec<_>>();
                for gid in gids {
                    tokio::select! {
                        _ = cancellation.cancelled() => return,
                        result = monitor_task(&aria2, &db, &states, &gid) => {
                            if let Err(error) = result {
                                tracing::error!(gid = %gid, error = %error, "下载监控操作失败");
                                finish_failed(&db, &states, &gid, format!("下载监控操作失败：{error}")).await;
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn monitor_task(
    aria2: &Aria2Manager,
    db: &DownloadDB,
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
) -> Result<()> {
    let client = aria2.create_rpc_client().ok_or_else(|| {
        DownloadError::Aria2(burncloud_download_aria2::Aria2Error::RpcError(
            "aria2 RPC 客户端未就绪".to_string(),
        ))
    })?;
    let status = client.tell_status(gid).await?;
    let task_status = match DownloadStatus::from_aria2(&status.status) {
        Some(status) => status,
        None => {
            finish_failed(
                db,
                states,
                gid,
                format!("aria2 返回未知任务状态：{}", status.status),
            )
            .await;
            return Ok(());
        }
    };
    let Some(snapshot) = snapshot(states, gid).await else {
        return Ok(());
    };
    let (incoming_total, incoming_completed, download_speed) = match (
        parse_length(&status.total_length, "totalLength"),
        parse_length(&status.completed_length, "completedLength"),
        parse_length(&status.download_speed, "downloadSpeed"),
    ) {
        (Ok(total), Ok(completed), Ok(speed)) => (total, completed, speed),
        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
            finish_failed(db, states, gid, error.to_string()).await;
            return Ok(());
        }
    };
    let (total_length, completed_length) = normalize_progress(
        snapshot.total_length,
        snapshot.completed_length,
        incoming_total,
        incoming_completed,
    );

    match task_status {
        DownloadStatus::Completed => {
            let final_size = total_length.max(completed_length);
            complete_task(&client, db, states, gid, snapshot, (final_size, final_size)).await
        }
        DownloadStatus::Failed => handle_failed(aria2, db, states, gid, &status, snapshot).await,
        DownloadStatus::Cancelled => {
            db.mark_cancelled(snapshot.db_id, gid).await?;
            finish_cancelled(states, gid).await;
            Ok(())
        }
        DownloadStatus::Pending
        | DownloadStatus::Active
        | DownloadStatus::Waiting
        | DownloadStatus::Paused => {
            update_progress(
                db,
                states,
                gid,
                &snapshot,
                task_status,
                (total_length, completed_length, download_speed),
            )
            .await
        }
    }
}

async fn resolve_completed_file_path(
    snapshot: &TaskSnapshot,
    reported_path: &str,
) -> std::result::Result<PathBuf, String> {
    let snapshot_dir = normalize_aria2_path(&snapshot.dir.to_string_lossy());
    let reported_path = normalize_aria2_path(reported_path);
    if !reported_path.starts_with(&snapshot_dir) {
        return Err(format!(
            "aria2 返回的文件路径超出下载目录：{}",
            reported_path.display()
        ));
    }

    let expected_path = snapshot_dir.join(&snapshot.filename);
    let reported_filename = reported_path.file_name().and_then(|name| name.to_str());
    let candidates = if reported_path == expected_path {
        vec![reported_path]
    } else if reported_filename == Some(snapshot.filename.as_str()) {
        // 只有文件名与数据库任务一致时才允许用规范化目录拼接路径兜底，避免误认其他下载文件。
        vec![reported_path, expected_path]
    } else {
        vec![reported_path]
    };
    let mut last_not_found = None;
    for candidate in candidates {
        for attempt in 0..3 {
            match tokio::fs::metadata(&candidate).await {
                Ok(metadata) if metadata.is_file() => return Ok(candidate),
                Ok(_) => return Err(format!("下载目标不是文件：{}", candidate.display())),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound && attempt < 2 => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    last_not_found = Some(error);
                    break;
                }
                Err(error) => {
                    return Err(format!("读取下载文件信息失败：{error}"));
                }
            }
        }
    }

    let error = last_not_found
        .map(|error| error.to_string())
        .unwrap_or_else(|| "文件路径不存在".to_string());
    Err(format!("读取下载文件信息失败：{error}"))
}

struct TaskSnapshot {
    db_id: i64,
    url: String,
    dir: PathBuf,
    filename: String,
    retry_count: u8,
    max_retries: u8,
    status: DownloadStatus,
    total_length: i64,
    completed_length: i64,
    download_speed: i64,
}

async fn snapshot(
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
) -> Option<TaskSnapshot> {
    let states = states.lock().await;
    let state = states.get(gid)?;
    Some(TaskSnapshot {
        db_id: state.db_id,
        url: state.url.clone(),
        dir: state.dir.clone(),
        filename: state.filename.clone(),
        retry_count: state.retry_count,
        max_retries: state.max_retries,
        status: state.status,
        total_length: state.total_length,
        completed_length: state.completed_length,
        download_speed: state.download_speed,
    })
}

async fn complete_task(
    client: &Aria2RpcClient,
    db: &DownloadDB,
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
    snapshot: TaskSnapshot,
    size: (i64, i64),
) -> Result<()> {
    let files = client.get_files(gid).await?;
    let Some(file) = files.first() else {
        finish_failed(db, states, gid, "aria2 完成任务未返回文件信息".to_string()).await;
        return Ok(());
    };
    let final_path = match resolve_completed_file_path(&snapshot, &file.path).await {
        Ok(path) => path,
        Err(error) => {
            finish_failed(db, states, gid, error).await;
            return Ok(());
        }
    };
    let final_path_text = final_path.to_string_lossy().into_owned();
    if let Err(error) = db
        .mark_completed(snapshot.db_id, gid, &final_path_text, size.0, size.1)
        .await
    {
        finish_failed(db, states, gid, format!("持久化下载完成状态失败：{error}")).await;
        return Ok(());
    }
    let record = match db.get_by_gid(gid).await {
        Ok(Some(record)) => record,
        Ok(None) => {
            finish_failed(
                db,
                states,
                gid,
                "数据库中找不到已完成的下载记录".to_string(),
            )
            .await;
            return Ok(());
        }
        Err(error) => {
            finish_failed(
                db,
                states,
                gid,
                format!("读取已完成的下载记录失败：{error}"),
            )
            .await;
            return Ok(());
        }
    };
    let database_path = match record.final_path.as_deref() {
        Some(path) => match existing_database_file(path).await {
            Ok(Some(path)) => path,
            Ok(None) => {
                finish_failed(
                    db,
                    states,
                    gid,
                    "数据库记录中的下载路径不是现存的绝对文件路径".to_string(),
                )
                .await;
                return Ok(());
            }
            Err(error) => {
                finish_failed(db, states, gid, error.to_string()).await;
                return Ok(());
            }
        },
        None => {
            finish_failed(
                db,
                states,
                gid,
                "已完成的下载记录缺少最终文件路径".to_string(),
            )
            .await;
            return Ok(());
        }
    };
    let waiters = take_waiters(states, gid).await;
    notify_waiters(gid, waiters, Ok(database_path)).await;
    Ok(())
}

async fn handle_failed(
    aria2: &Aria2Manager,
    db: &DownloadDB,
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
    status: &burncloud_download_aria2::DownloadStatus,
    snapshot: TaskSnapshot,
) -> Result<()> {
    let error = status.error_message.clone().unwrap_or_else(|| {
        format!(
            "aria2 errorCode={}",
            status.error_code.as_deref().unwrap_or("unknown")
        )
    });
    if snapshot.retry_count < snapshot.max_retries
        && is_retryable_error(status.error_code.as_deref())
    {
        if let Err(error) = retry_task(aria2, db, states, gid, &snapshot).await {
            finish_failed(db, states, gid, error).await;
        }
    } else {
        finish_failed(db, states, gid, error).await;
    }
    Ok(())
}

async fn update_progress(
    db: &DownloadDB,
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
    snapshot: &TaskSnapshot,
    status: DownloadStatus,
    progress: (i64, i64, i64),
) -> Result<()> {
    let (total_length, completed_length) = normalize_progress(
        snapshot.total_length,
        snapshot.completed_length,
        progress.0,
        progress.1,
    );
    let progress = (total_length, completed_length, progress.2);
    if snapshot.status == status
        && snapshot.total_length == progress.0
        && snapshot.completed_length == progress.1
        && snapshot.download_speed == progress.2
    {
        return Ok(());
    }
    db.update_task_progress(snapshot.db_id, gid, status.as_str(), progress)
        .await?;
    if let Some(state) = states.lock().await.get_mut(gid) {
        state.update_progress(status, progress.0, progress.1, progress.2);
    }
    Ok(())
}

async fn retry_task(
    aria2: &Aria2Manager,
    db: &DownloadDB,
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    old_gid: &str,
    snapshot: &TaskSnapshot,
) -> std::result::Result<(), String> {
    let client = aria2
        .create_rpc_client()
        .ok_or_else(|| "aria2 RPC 客户端未就绪".to_string())?;
    client
        .remove(old_gid)
        .await
        .map_err(|error| format!("移除旧 aria2 任务失败：{error}"))?;
    let directory = snapshot.dir.to_string_lossy().into_owned();
    let outcome = client
        .add_uri(
            vec![snapshot.url.clone()],
            Some(retry_options(&directory, &snapshot.filename)),
        )
        .await
        .map_err(|error| format!("重建 aria2 任务失败：{error}"))?;
    let new_gid = outcome.gid().to_string();
    let next_retry = snapshot.retry_count + 1;
    if let Err(error) = db
        .update_gid_by_id(snapshot.db_id, &new_gid, i64::from(next_retry))
        .await
    {
        if outcome.is_created() {
            return match client.remove(&new_gid).await {
                Ok(_) => Err(format!("更新重试任务记录失败：{error}")),
                Err(cleanup) => Err(format!(
                    "更新重试任务记录失败：{error}；移除新 aria2 任务失败：{cleanup}"
                )),
            };
        }
        return Err(format!("更新重试任务记录失败：{error}"));
    }

    let mut states = states.lock().await;
    let Some(mut state) = states.remove(old_gid) else {
        return Err(format!("重试任务 {old_gid} 已从监控表移除"));
    };
    state.retry_with_gid(new_gid.clone(), next_retry);
    states.insert(new_gid, state);
    Ok(())
}

async fn finish_failed(
    db: &DownloadDB,
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
    error: String,
) {
    let identity = {
        let states = states.lock().await;
        states
            .get(gid)
            .map(|state| (state.db_id, state.retry_count))
    };
    let Some((db_id, retry_count)) = identity else {
        return;
    };

    let persist_error = db
        .mark_failed(db_id, gid, i64::from(retry_count), &error)
        .await
        .err();
    let message = if let Some(persist_error) = persist_error {
        tracing::error!(gid = %gid, error = %persist_error, "持久化下载失败状态失败");
        format!("{error}; 写入失败状态时出错：{persist_error}")
    } else {
        error
    };
    let waiters = take_waiters(states, gid).await;
    notify_waiters(gid, waiters, Err(message)).await;
}

async fn finish_cancelled(
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
) {
    let waiters = take_waiters(states, gid).await;
    notify_waiters(gid, waiters, Err("aria2 任务已取消".to_string())).await;
}

async fn take_waiters(
    states: &Mutex<std::collections::HashMap<String, MonitorState>>,
    gid: &str,
) -> Vec<crate::manager::DownloadWaiter> {
    match states.lock().await.remove(gid) {
        Some(mut state) => state.take_waiters(),
        None => Vec::new(),
    }
}

async fn notify_waiters(
    gid: &str,
    waiters: Vec<crate::manager::DownloadWaiter>,
    result: std::result::Result<PathBuf, String>,
) {
    for waiter in waiters {
        if waiter.send(result.clone()).is_err() {
            tracing::debug!(gid = %gid, "下载调用方已停止等待");
        }
    }
}

fn normalize_progress(
    previous_total: i64,
    previous_completed: i64,
    incoming_total: i64,
    incoming_completed: i64,
) -> (i64, i64) {
    let total = previous_total.max(incoming_total).max(0);
    let completed = previous_completed.max(incoming_completed).max(0);
    // 未知长度的输入流有字节进展也不意味着已经达到 100%。
    if total == 0 {
        return (0, completed);
    }
    let total = total.max(previous_completed);
    (total, completed.min(total))
}

fn parse_length(value: &str, field: &str) -> Result<i64> {
    value.parse::<i64>().map_err(|error| {
        DownloadError::Failed(format!("aria2 字段 {field} 不是有效字节数：{error}"))
    })
}

fn normalize_aria2_path(path: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let path = path
            .strip_prefix("//?/")
            .or_else(|| path.strip_prefix("\\\\?\\"))
            .unwrap_or(path);
        PathBuf::from(path)
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(path)
    }
}

fn is_retryable_error(error_code: Option<&str>) -> bool {
    matches!(
        error_code.and_then(|code| code.parse::<u8>().ok()),
        Some(2 | 6 | 19 | 29)
    )
}

fn retry_options(dir: &str, filename: &str) -> DownloadOptions {
    DownloadOptions {
        dir: Some(dir.to_string()),
        out: Some(filename.to_string()),
        split: None,
        max_connection_per_server: None,
        continue_download: Some(true),
        allow_overwrite: Some(true),
        auto_file_renaming: Some(false),
    }
}

#[cfg(test)]
#[path = "../tests/support/monitor_helpers.rs"]
mod monitor_helpers_tests;
