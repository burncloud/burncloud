use burncloud_database::DatabaseError;
use std::error::Error as StdError;
use std::fmt::{self, Display, Formatter};
use thiserror::Error;

/// 下载管理和任务执行错误。
#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("数据库错误：{0}")]
    Database(#[from] DatabaseError),
    #[error("下载执行器错误：{0}")]
    Executor(#[source] Box<dyn StdError + Send + Sync>),
    /// 原生 HTTP 传输失败；通过错误链保留请求库的原始错误。
    ///
    /// # 注意
    /// 对外报告时应使用固定错误信息，不能展示可能含签名查询参数的 URL。
    #[error("HTTP 下载传输错误：{0}")]
    Transport(#[from] reqwest::Error),
    /// 下载文件或断点侧车的 I/O 操作失败。
    ///
    /// # Examples
    /// ```
    /// use burncloud_download::DownloadError;
    /// use std::error::Error;
    ///
    /// let error = DownloadError::from(std::io::Error::other("磁盘写入失败"));
    /// assert!(error.source().is_some());
    /// ```
    #[error("下载文件 I/O 错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("无效的下载 URL：{0}")]
    InvalidUrl(String),
    #[error("无效的下载目录：{0}")]
    InvalidDirectory(String),
    #[error("无法从 URL 提取有效文件名")]
    InvalidFilename,
    #[error("下载任务失败：{0}")]
    Failed(String),
    #[error("下载任务通知通道已关闭")]
    NotificationClosed,
    #[error("下载任务不存在")]
    TaskNotFound,
    #[error("下载任务不可取消：{0}")]
    TaskNotCancellable(String),
    #[error("操作失败：{operation}；清理任务也失败：{cleanup}")]
    Compensation { operation: String, cleanup: String },
    #[error("恢复数据库任务失败：{0}")]
    InvalidRecord(String),
}

pub(super) type Result<T> = std::result::Result<T, DownloadError>;

pub(super) fn executor_message(message: impl Into<String>) -> DownloadError {
    DownloadError::Executor(Box::new(std::io::Error::other(message.into())))
}

pub(super) fn executor_error<E>(message: impl Into<String>, source: E) -> DownloadError
where
    E: StdError + Send + Sync + 'static,
{
    DownloadError::Executor(Box::new(ExecutorErrorContext {
        message: message.into(),
        source,
    }))
}

#[derive(Debug)]
struct ExecutorErrorContext<E> {
    message: String,
    source: E,
}

impl<E: Display> Display for ExecutorErrorContext<E> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}：{}", self.message, self.source)
    }
}

impl<E> StdError for ExecutorErrorContext<E>
where
    E: StdError + 'static,
{
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self.source)
    }
}
