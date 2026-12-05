use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::{executor::ExecutorRuntime, DownloadError};

pub(super) const MAX_RETRIES: u8 = 1;
pub(super) type DownloadWaiter = oneshot::Sender<std::result::Result<PathBuf, String>>;

/// 下载任务对外暴露的统一状态。
///
/// # 示例
///
/// ```
/// use burncloud_download::DownloadTaskStatus;
///
/// assert!(matches!(DownloadTaskStatus::Queued, DownloadTaskStatus::Queued));
/// ```
///
/// # 注意
///
/// 执行器的等待与传输状态会统一映射为
/// `Queued` 或 `Downloading`，不会泄露底层执行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadTaskStatus {
    /// 任务已登记，等待执行器开始。
    Queued,
    /// 任务正在下载或重试。
    Downloading,
    /// 文件已写入，等待上层摘要校验。
    Verifying,
    /// 摘要校验成功，文件可供调用方使用。
    Succeeded,
    /// 任务以不可恢复错误结束。
    Failed,
    /// 任务已被用户取消。
    Cancelled,
}

/// 异步下载任务创建后立即返回的句柄。
///
/// # 示例
///
/// ```rust
/// use burncloud_download::{DownloadTaskHandle, DownloadTaskStatus};
///
/// let handle = DownloadTaskHandle {
///     task_id: 7,
///     status: DownloadTaskStatus::Queued,
/// };
/// assert_eq!(handle.task_id, 7);
/// ```
///
/// # 注意
///
/// 执行器任务标识只保存在管理器内部。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadTaskHandle {
    /// 下载数据库分配的稳定任务 ID。
    pub task_id: i64,
    /// 创建或复用时的初始任务状态。
    pub status: DownloadTaskStatus,
}

/// 下载管理器返回的任务快照。
///
/// # 示例
///
/// ```no_run
/// # async fn example(
/// #     manager: &burncloud_download::DownloadManager,
/// # ) -> Result<(), burncloud_download::DownloadError> {
/// if let Some(snapshot) = manager.get_task(7).await? {
///     println!("task {}: {:?}", snapshot.task_id, snapshot.status);
/// }
/// # Ok(())
/// # }
/// ```
///
/// # 注意
///
/// 快照只包含稳定任务 ID 和下载业务状态，不包含执行器任务标识。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadTaskSnapshot {
    /// 下载数据库分配的稳定任务 ID。
    pub task_id: i64,
    /// 原始下载地址。
    pub url: String,
    /// 下载目录的规范化绝对路径。
    pub download_dir: PathBuf,
    /// 下载文件名。
    pub filename: String,
    /// 当前统一任务状态。
    pub status: DownloadTaskStatus,
    /// 已完成字节数。
    pub completed_bytes: u64,
    /// 文件总字节数；执行器未提供时为空。
    pub total_bytes: Option<u64>,
    /// 当前下载速度，单位为字节 / 秒。
    pub download_speed: u64,
    /// 下载器记录的错误信息。
    pub error: Option<String>,
    /// 执行器完成后记录的最终文件路径。
    pub final_path: Option<PathBuf>,
    /// 上层摘要校验成功后持久化的实际 SHA-256 摘要。
    pub actual_sha256: Option<String>,
}

/// 创建并管理下载任务，持久化任务状态并监控下载进度。
///
/// # 示例
///
/// ```no_run
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let manager = burncloud_download::DownloadManager::new().await?;
/// let path = manager
///     .download("https://example.com/model.gguf", "models")
///     .await?;
/// println!("{}", path.display());
/// # Ok(())
/// # }
/// ```
///
/// # 注意
///
/// 创建管理器需要 Tokio 运行时，并会初始化数据库和 edl 服务。
pub struct DownloadManager {
    pub(super) executor: Arc<ExecutorRuntime>,
    pub(super) db: Arc<burncloud_database_sys::DownloadDB>,
    pub(super) task_states: Arc<Mutex<HashMap<i64, TaskRuntimeState>>>,
    pub(super) start_lock: Mutex<()>,
    pub(super) task_lock: Arc<Mutex<()>>,
    pub(super) cancellation: CancellationToken,
    pub(super) monitor: Option<JoinHandle<()>>,
}

/// 保存单个稳定任务 ID 在当前管理器生命周期中的运行状态。
pub(super) struct TaskRuntimeState {
    pub(super) task_id: i64,
    pub(super) executor_task_id: String,
    pub(super) url: String,
    pub(super) download_dir: PathBuf,
    pub(super) filename: String,
    pub(super) status: DownloadTaskStatus,
    pub(super) verification_required: bool,
    pub(super) retry_count: u8,
    pub(super) total_bytes: Option<u64>,
    pub(super) completed_bytes: u64,
    pub(super) download_speed: u64,
    pub(super) last_progress_at: Instant,
    pub(super) waiters: Vec<DownloadWaiter>,
}

impl TaskRuntimeState {
    pub(super) fn matches_key(
        &self,
        url: &str,
        directory: &std::path::Path,
        filename: &str,
    ) -> bool {
        self.url == url
            && self.download_dir.as_path() == directory
            && self.filename == filename
            && !matches!(
                self.status,
                DownloadTaskStatus::Succeeded
                    | DownloadTaskStatus::Failed
                    | DownloadTaskStatus::Cancelled
            )
    }

    pub(super) fn join(&mut self, verification_required: bool) -> DownloadTaskHandle {
        self.verification_required |= verification_required;
        DownloadTaskHandle {
            task_id: self.task_id,
            status: self.status,
        }
    }
}

/// aria2 任务在本地管理器中的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DownloadStatus {
    Pending,
    Active,
    Waiting,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

impl DownloadStatus {
    pub(super) fn from_aria2(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "active" => Some(Self::Active),
            "waiting" => Some(Self::Waiting),
            "paused" => Some(Self::Paused),
            "complete" | "completed" => Some(Self::Completed),
            "error" | "failed" => Some(Self::Failed),
            "removed" | "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Waiting => "waiting",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub(super) fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

/// 保存一个运行中任务及其等待者。
pub(super) struct MonitorState {
    pub(super) db_id: i64,
    pub(super) gid: String,
    pub(super) url: String,
    pub(super) dir: PathBuf,
    pub(super) filename: String,
    pub(super) status: DownloadStatus,
    pub(super) retry_count: u8,
    pub(super) max_retries: u8,
    pub(super) total_length: i64,
    pub(super) completed_length: i64,
    pub(super) download_speed: i64,
    pub(super) waiters: Vec<DownloadWaiter>,
}

impl MonitorState {
    pub(super) fn has_key(&self, url: &str, dir: &str, filename: &str) -> bool {
        self.url == url
            && self.dir.to_string_lossy() == dir
            && self.filename == filename
            && !self.status.is_terminal()
    }

    pub(super) fn update_progress(
        &mut self,
        status: DownloadStatus,
        total_length: i64,
        completed_length: i64,
        download_speed: i64,
    ) {
        self.status = status;
        self.total_length = total_length;
        self.completed_length = completed_length;
        self.download_speed = download_speed;
    }

    pub(super) fn retry_with_gid(&mut self, gid: String, retry_count: u8) {
        self.gid = gid;
        self.retry_count = retry_count;
        self.status = DownloadStatus::Pending;
    }

    pub(super) fn take_waiters(&mut self) -> Vec<DownloadWaiter> {
        std::mem::take(&mut self.waiters)
    }
}

impl Drop for DownloadManager {
    fn drop(&mut self) {
        self.cancellation.cancel();
        if let Some(monitor) = self.monitor.take() {
            monitor.abort();
        }
        self.executor.terminate_now();
        if let Ok(states) = self.task_states.try_lock() {
            if !states.is_empty() {
                tracing::warn!(
                    task_count = states.len(),
                    "下载管理器被丢弃时仍有运行期任务"
                );
            }
        }
    }
}

pub(super) fn invalid_record(message: impl Into<String>) -> DownloadError {
    DownloadError::InvalidRecord(message.into())
}

#[cfg(test)]
#[path = "../tests/support/manager_state.rs"]
mod manager_state_tests;
