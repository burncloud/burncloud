use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use burncloud_download::{DownloadError, DownloadManager, DownloadTaskHandle, DownloadTaskStatus};
use md5::Context as Md5Context;
use sha1::Sha1;
use sha2::{Digest as HashDigest, Sha256, Sha384, Sha512};
use tokio::io::AsyncReadExt;
use tokio::sync::{Mutex, Notify};
use url::Url;

use super::artifact_request::ArtifactRequest;
use super::{
    ArtifactPrepareError, ArtifactVerificationStatus, Digest, DigestAlgorithm, PreparedArtifact,
};

/// 由 Node 组合根使用的工件准备端口。
#[async_trait]
pub trait ArtifactPreparation: Send + Sync {
    /// 准备请求中的工件，并返回本地工件或准备错误。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// use burncloud_node_runtime::{ArtifactPreparation, Digest};
    /// use url::Url;
    ///
    /// # async fn example<P: ArtifactPreparation>(
    /// #     preparer: &P,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// let _artifact = preparer
    ///     .prepare(
    ///         Url::parse("https://modelscope.cn/models/example/resolve/main/model.gguf")?,
    ///         Digest::parse(
    ///             "sha256:0000000000000000000000000000000000000000000000000000000000000000",
    ///         )?,
    ///     )
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 实现必须拒绝不支持的来源，并且不能把未通过摘要校验的路径作为成功回执返回。
    /// 来源拒绝、管理器启动、下载和文件读取 / 删除失败返回 `PrepareFailed`；
    /// 摘要不匹配或校验结果无法持久化时返回空路径的 `Failed` 回执。
    /// 管理器关闭失败会记录日志，不改变已生成的工件回执。
    async fn prepare(
        &self,
        url: Url,
        expected_digest: Digest,
    ) -> Result<PreparedArtifact, ArtifactPrepareError>;
}

/// Node 侧管理下载器生命周期的真实工件准备器。
pub struct ArtifactPreparer {
    lifecycle: Mutex<ArtifactPreparerLifecycle>,
    lifecycle_changed: Notify,
}

#[derive(Default)]
struct ArtifactPreparerLifecycle {
    download_manager: Option<Arc<DownloadManager>>,
    ref_count: usize,
    closing: bool,
}

#[derive(Debug)]
struct DigestVerification {
    matches_expected: bool,
    actual_sha256: String,
}

impl ArtifactPreparer {
    /// 创建尚未启动下载管理器的工件准备器。
    ///
    /// # 示例
    ///
    /// ```
    /// use burncloud_node_runtime::ArtifactPreparer;
    ///
    /// let _preparer = ArtifactPreparer::new();
    /// ```
    ///
    /// # 注意
    ///
    /// 下载管理器只会在首个准备请求进入时启动，并在最后一个请求释放后停止。
    pub fn new() -> Self {
        Self {
            lifecycle: Mutex::new(ArtifactPreparerLifecycle::default()),
            lifecycle_changed: Notify::new(),
        }
    }

    /// 下载并校验指定的远程工件。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// use burncloud_node_runtime::{ArtifactPreparer, Digest};
    /// use url::Url;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let preparer = ArtifactPreparer::new();
    /// let artifact = preparer
    ///     .prepare(
    ///         Url::parse("https://modelscope.cn/models/example/resolve/main/model.gguf")?,
    ///         Digest::parse(
    ///             "sha256:0000000000000000000000000000000000000000000000000000000000000000",
    ///         )?,
    ///     )
    ///     .await?;
    /// assert!(artifact.is_verified());
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 只接受受支持主机名的 HTTP(S) URL。摘要不匹配时最多重新下载并校验一次；
    /// 两次校验均失败会返回 `Failed` 回执而不是未校验路径。来源拒绝、管理器启动、
    /// 下载和文件读取 / 删除失败返回 `PrepareFailed`；摘要结果无法持久化时会删除
    /// 工件并返回空路径的 `Failed` 回执。管理器关闭失败会记录日志，不改变工件回执。
    pub async fn prepare(
        &self,
        url: Url,
        expected_digest: Digest,
    ) -> Result<PreparedArtifact, ArtifactPrepareError> {
        let source = super::ArtifactSource::try_from(&url).map_err(|error| {
            let error_kind = match &error {
                super::ArtifactSourceError::Empty => "empty",
                super::ArtifactSourceError::InvalidUrl(_) => "invalid_url",
                super::ArtifactSourceError::UnsupportedScheme(_) => "unsupported_scheme",
                super::ArtifactSourceError::UnsupportedHost(_) => "unsupported_host",
            };
            tracing::warn!(error_kind, "拒绝不受支持的工件来源");
            ArtifactPrepareError::PrepareFailed(error.to_string())
        })?;
        let request = ArtifactRequest::new(source, expected_digest);
        let manager = self.acquire_manager().await?;
        let result = self.prepare_with_manager(&manager, &request).await;
        // 先释放当前请求持有的引用，再让生命周期计数归零，确保管理器可以立即停止。
        drop(manager);
        let release_result = self.release_manager().await;

        resolve_prepare_and_release(result, release_result)
    }

    async fn acquire_manager(&self) -> Result<Arc<DownloadManager>, ArtifactPrepareError> {
        loop {
            let notified = self.lifecycle_changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            let mut lifecycle = self.lifecycle.lock().await;
            if lifecycle.closing {
                drop(lifecycle);
                notified.await;
                continue;
            }

            if let Some(manager) = lifecycle.download_manager.as_ref().map(Arc::clone) {
                if lifecycle.ref_count == 0 {
                    return Err(ArtifactPrepareError::PrepareFailed(
                        "download manager lifecycle state is incomplete".to_string(),
                    ));
                }
                lifecycle.ref_count += 1;
                return Ok(manager);
            }

            if lifecycle.ref_count != 0 {
                return Err(ArtifactPrepareError::PrepareFailed(
                    "download manager lifecycle state is incomplete".to_string(),
                ));
            }

            match DownloadManager::new().await {
                Ok(manager) => {
                    tracing::info!("工件准备器已启动下载管理器");
                    let manager = Arc::new(manager);
                    lifecycle.download_manager = Some(Arc::clone(&manager));
                    lifecycle.ref_count = 1;
                    return Ok(manager);
                }
                Err(error) => {
                    tracing::error!(error = ?error, "启动工件下载管理器失败");
                    return Err(ArtifactPrepareError::PrepareFailed(error.to_string()));
                }
            }
        }
    }

    async fn release_manager(&self) -> Result<(), ArtifactPrepareError> {
        let manager = {
            let mut lifecycle = self.lifecycle.lock().await;
            assert!(
                lifecycle.ref_count > 0,
                "artifact preparer reference count must be positive before release"
            );
            lifecycle.ref_count -= 1;
            if lifecycle.ref_count > 0 {
                return Ok(());
            }
            if lifecycle.closing {
                return Err(ArtifactPrepareError::PrepareFailed(
                    "download manager is already closing".to_string(),
                ));
            }

            let manager = lifecycle.download_manager.take().ok_or_else(|| {
                ArtifactPrepareError::PrepareFailed(
                    "download manager lifecycle state is incomplete".to_string(),
                )
            })?;
            lifecycle.closing = true;
            manager
        };

        let shutdown_result = Self::shutdown_manager(manager).await;

        let lifecycle_consistent = {
            let mut lifecycle = self.lifecycle.lock().await;
            let consistent = lifecycle.closing
                && lifecycle.ref_count == 0
                && lifecycle.download_manager.is_none();
            lifecycle.closing = false;
            consistent
        };
        self.lifecycle_changed.notify_waiters();

        if !lifecycle_consistent {
            tracing::error!("关闭下载管理器后生命周期状态不一致");
            return Err(ArtifactPrepareError::PrepareFailed(
                "download manager lifecycle state is inconsistent".to_string(),
            ));
        }

        shutdown_result
    }

    async fn shutdown_manager(manager: Arc<DownloadManager>) -> Result<(), ArtifactPrepareError> {
        let mut manager = Arc::try_unwrap(manager).map_err(|manager| {
            let strong_count = Arc::strong_count(&manager);
            tracing::error!(
                strong_count,
                "最后一个准备请求释放时下载管理器仍有其他共享引用"
            );
            ArtifactPrepareError::PrepareFailed(
                "download manager lifecycle state is inconsistent".to_string(),
            )
        })?;
        tracing::info!("工件准备器正在关闭下载管理器");

        match manager.shutdown().await {
            Ok(()) => Ok(()),
            Err(first_error) => {
                tracing::warn!(
                    attempt = 1,
                    error = ?first_error,
                    "首次关闭下载管理器失败，准备重试"
                );
                Self::retry_manager_shutdown(&mut manager, first_error).await
            }
        }
    }

    async fn retry_manager_shutdown(
        manager: &mut DownloadManager,
        first_error: DownloadError,
    ) -> Result<(), ArtifactPrepareError> {
        match manager.shutdown().await {
            Ok(()) => Ok(()),
            Err(second_error) => {
                tracing::warn!(
                    attempt = 2,
                    first_error = ?first_error,
                    error = ?second_error,
                    "重试关闭下载管理器失败，检查执行器状态"
                );
                Self::confirm_executor_stopped(manager, second_error).await
            }
        }
    }

    async fn confirm_executor_stopped(
        manager: &DownloadManager,
        shutdown_error: DownloadError,
    ) -> Result<(), ArtifactPrepareError> {
        match manager.is_executor_running().await {
            Ok(false) => {
                tracing::warn!(
                    error = ?shutdown_error,
                    "执行器已退出，忽略关闭错误"
                );
                Ok(())
            }
            Ok(true) => Err(ArtifactPrepareError::PrepareFailed(format!(
                "download manager shutdown failed while executor is still running: {shutdown_error}"
            ))),
            Err(status_error) => {
                tracing::error!(
                    shutdown_error = ?shutdown_error,
                    status_error = ?status_error,
                    "无法确认关闭失败后的执行器状态"
                );
                Err(ArtifactPrepareError::PrepareFailed(format!(
                    "download manager shutdown and executor status checks failed: {shutdown_error}; {status_error}"
                )))
            }
        }
    }

    fn build_receipt(
        &self,
        path: PathBuf,
        verified: bool,
    ) -> Result<PreparedArtifact, ArtifactPrepareError> {
        let status = if verified {
            ArtifactVerificationStatus::Verified
        } else {
            ArtifactVerificationStatus::Failed
        };
        // 失败回执不能泄露已删除或待删除的下载路径，避免下游误用未验证文件。
        let receipt_path = if verified { path } else { PathBuf::new() };
        PreparedArtifact::new(receipt_path, status)
            .map_err(|error| ArtifactPrepareError::PrepareFailed(error.to_string()))
    }

    async fn download_artifact(
        &self,
        manager: &DownloadManager,
        request: &ArtifactRequest,
    ) -> Result<(DownloadTaskHandle, PathBuf), ArtifactPrepareError> {
        let handle = match request.source() {
            super::ArtifactSource::Http(url) => manager
                .start_download(url.as_str(), "models", true)
                .await
                .map_err(|error| {
                    tracing::error!(
                        error_kind = download_error_category(&error),
                        "创建工件下载任务失败"
                    );
                    ArtifactPrepareError::PrepareFailed(error.to_string())
                })?,
        };
        tracing::info!(
            task_id = handle.task_id,
            status = ?handle.status,
            "已创建或复用工件下载任务"
        );
        let path = manager
            .wait_for_task(handle.task_id)
            .await
            .map_err(|error| {
                tracing::error!(
                    task_id = handle.task_id,
                    error_kind = download_error_category(&error),
                    "等待工件下载任务失败"
                );
                ArtifactPrepareError::PrepareFailed(error.to_string())
            })?;
        if path.as_os_str().is_empty() || !path.is_absolute() {
            return Err(ArtifactPrepareError::PrepareFailed(
                "download manager returned an unavailable artifact path".to_string(),
            ));
        }
        Ok((handle, path))
    }

    async fn verify_file_digest(
        &self,
        path: &Path,
        expected_digest: &Digest,
    ) -> Result<DigestVerification, ArtifactPrepareError> {
        let mut file = tokio::fs::File::open(path).await.map_err(|error| {
            tracing::error!(error = ?error, "打开工件文件进行摘要校验失败");
            ArtifactPrepareError::PrepareFailed(error.to_string())
        })?;
        let mut digest = FileDigest::new(expected_digest.algorithm());
        let mut sha256 = Sha256::new();
        let mut buffer = vec![0_u8; 64 * 1024];

        loop {
            let bytes_read = file.read(&mut buffer).await.map_err(|error| {
                tracing::error!(error = ?error, "读取工件文件进行摘要校验失败");
                ArtifactPrepareError::PrepareFailed(error.to_string())
            })?;
            if bytes_read == 0 {
                break;
            }
            digest.update(&buffer[..bytes_read]);
            sha256.update(&buffer[..bytes_read]);
        }

        Ok(DigestVerification {
            matches_expected: digest.finalize() == expected_digest.value(),
            actual_sha256: format!("sha256:{}", hex::encode(sha256.finalize())),
        })
    }

    async fn prepare_with_manager(
        &self,
        manager: &DownloadManager,
        request: &ArtifactRequest,
    ) -> Result<PreparedArtifact, ArtifactPrepareError> {
        let (first_handle, first_path) = self.download_artifact(manager, request).await?;
        let first_verification = match self
            .verify_file_digest(&first_path, request.expected_digest())
            .await
        {
            Ok(verification) => verification,
            Err(error) => {
                if let Err(persist_error) = self
                    .persist_verification_failure(manager, &first_handle, None, &error.to_string())
                    .await
                {
                    tracing::error!(
                        task_id = first_handle.task_id,
                        error = ?persist_error,
                        "文件读取失败后持久化校验失败状态失败"
                    );
                }
                return Err(self
                    .cleanup_after_verification_error(first_handle.task_id, &first_path, error)
                    .await);
            }
        };
        if first_verification.matches_expected {
            if let Err(error) = self
                .persist_verification_success(
                    manager,
                    &first_handle,
                    &first_verification.actual_sha256,
                )
                .await
            {
                return self
                    .failed_receipt_after_persistence_error(
                        first_handle.task_id,
                        &first_path,
                        error,
                    )
                    .await;
            }
            return self.build_receipt(first_path, true);
        }

        if let Err(error) = self
            .persist_verification_failure(
                manager,
                &first_handle,
                Some(&first_verification.actual_sha256),
                "artifact digest mismatch",
            )
            .await
        {
            tracing::error!(
                task_id = first_handle.task_id,
                error = ?error,
                "摘要不匹配后持久化失败状态失败，仍按契约执行一次全新下载"
            );
        }
        self.remove_downloaded_file(first_handle.task_id, &first_path)
            .await?;

        let (retry_handle, retry_path) = self.download_artifact(manager, request).await?;
        let retry_verification = match self
            .verify_file_digest(&retry_path, request.expected_digest())
            .await
        {
            Ok(verification) => verification,
            Err(error) => {
                if let Err(persist_error) = self
                    .persist_verification_failure(manager, &retry_handle, None, &error.to_string())
                    .await
                {
                    tracing::error!(
                        task_id = retry_handle.task_id,
                        error = ?persist_error,
                        "复验文件读取失败后持久化校验失败状态失败"
                    );
                }
                return Err(self
                    .cleanup_after_verification_error(retry_handle.task_id, &retry_path, error)
                    .await);
            }
        };
        if retry_verification.matches_expected {
            if let Err(error) = self
                .persist_verification_success(
                    manager,
                    &retry_handle,
                    &retry_verification.actual_sha256,
                )
                .await
            {
                return self
                    .failed_receipt_after_persistence_error(
                        retry_handle.task_id,
                        &retry_path,
                        error,
                    )
                    .await;
            }
            return self.build_receipt(retry_path, true);
        }

        if let Err(error) = self
            .persist_verification_failure(
                manager,
                &retry_handle,
                Some(&retry_verification.actual_sha256),
                "artifact digest mismatch",
            )
            .await
        {
            tracing::error!(
                task_id = retry_handle.task_id,
                error = ?error,
                "摘要重试失败后持久化失败状态失败，返回空路径失败回执"
            );
        }
        self.remove_downloaded_file(retry_handle.task_id, &retry_path)
            .await?;
        self.build_receipt(PathBuf::new(), false)
    }

    async fn remove_downloaded_file(
        &self,
        task_id: i64,
        path: &Path,
    ) -> Result<(), ArtifactPrepareError> {
        match tokio::fs::remove_file(path).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => {
                tracing::error!(task_id, error = ?error, "删除不可交付的工件文件失败");
                Err(ArtifactPrepareError::PrepareFailed(error.to_string()))
            }
        }
    }

    async fn cleanup_after_verification_error(
        &self,
        task_id: i64,
        path: &Path,
        verification_error: ArtifactPrepareError,
    ) -> ArtifactPrepareError {
        match self.remove_downloaded_file(task_id, path).await {
            Ok(()) => verification_error,
            Err(cleanup_error) => ArtifactPrepareError::PrepareFailed(format!(
                "{verification_error}; failed to remove artifact after verification failure: {cleanup_error}"
            )),
        }
    }

    async fn failed_receipt_after_persistence_error(
        &self,
        task_id: i64,
        path: &Path,
        persistence_error: ArtifactPrepareError,
    ) -> Result<PreparedArtifact, ArtifactPrepareError> {
        tracing::error!(
            task_id,
            error = ?persistence_error,
            "无法持久化摘要结果，删除工件并返回失败回执"
        );
        self.remove_downloaded_file(task_id, path).await?;
        self.build_receipt(PathBuf::new(), false)
    }

    async fn persist_verification_success(
        &self,
        manager: &DownloadManager,
        handle: &DownloadTaskHandle,
        actual_sha256: &str,
    ) -> Result<(), ArtifactPrepareError> {
        let snapshot = manager
            .get_task(handle.task_id)
            .await
            .map_err(|error| {
                tracing::error!(
                    task_id = handle.task_id,
                    error = ?error,
                    "读取工件下载任务状态失败"
                );
                ArtifactPrepareError::PrepareFailed(error.to_string())
            })?
            .ok_or_else(|| {
                ArtifactPrepareError::PrepareFailed(
                    "download task disappeared before digest persistence".to_string(),
                )
            })?;

        match snapshot.status {
            DownloadTaskStatus::Verifying => manager
                .mark_task_verified(handle.task_id, actual_sha256)
                .await
                .map_err(|error| {
                    tracing::error!(
                        task_id = handle.task_id,
                        error = ?error,
                        "持久化工件摘要成功结果失败"
                    );
                    ArtifactPrepareError::PrepareFailed(error.to_string())
                }),
            DownloadTaskStatus::Succeeded => Ok(()),
            status => Err(ArtifactPrepareError::PrepareFailed(format!(
                "download task {} cannot be marked verified from {status:?}",
                handle.task_id
            ))),
        }
    }

    async fn persist_verification_failure(
        &self,
        manager: &DownloadManager,
        handle: &DownloadTaskHandle,
        actual_sha256: Option<&str>,
        reason: &str,
    ) -> Result<(), ArtifactPrepareError> {
        let snapshot = manager
            .get_task(handle.task_id)
            .await
            .map_err(|error| {
                tracing::error!(
                    task_id = handle.task_id,
                    error = ?error,
                    "读取工件下载任务状态失败"
                );
                ArtifactPrepareError::PrepareFailed(error.to_string())
            })?
            .ok_or_else(|| {
                ArtifactPrepareError::PrepareFailed(
                    "download task disappeared before digest persistence".to_string(),
                )
            })?;

        match snapshot.status {
            DownloadTaskStatus::Verifying => manager
                .mark_task_verification_failed(handle.task_id, actual_sha256, reason)
                .await
                .map_err(|error| {
                    tracing::error!(
                        task_id = handle.task_id,
                        error = ?error,
                        "持久化工件摘要失败结果失败"
                    );
                    ArtifactPrepareError::PrepareFailed(error.to_string())
                }),
            DownloadTaskStatus::Succeeded => Ok(()),
            status => Err(ArtifactPrepareError::PrepareFailed(format!(
                "download task {} cannot be marked verification failed from {status:?}",
                handle.task_id
            ))),
        }
    }
}

#[async_trait]
impl ArtifactPreparation for ArtifactPreparer {
    async fn prepare(
        &self,
        url: Url,
        expected_digest: Digest,
    ) -> Result<PreparedArtifact, ArtifactPrepareError> {
        ArtifactPreparer::prepare(self, url, expected_digest).await
    }
}

enum FileDigest {
    Md5(Md5Context),
    Sha1(Sha1),
    Sha256(Sha256),
    Sha384(Sha384),
    Sha512(Sha512),
}

impl FileDigest {
    fn new(algorithm: DigestAlgorithm) -> Self {
        match algorithm {
            DigestAlgorithm::Md5 => Self::Md5(Md5Context::new()),
            DigestAlgorithm::Sha1 => Self::Sha1(Sha1::new()),
            DigestAlgorithm::Sha256 => Self::Sha256(Sha256::new()),
            DigestAlgorithm::Sha384 => Self::Sha384(Sha384::new()),
            DigestAlgorithm::Sha512 => Self::Sha512(Sha512::new()),
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Md5(context) => context.consume(bytes),
            Self::Sha1(digest) => digest.update(bytes),
            Self::Sha256(digest) => digest.update(bytes),
            Self::Sha384(digest) => digest.update(bytes),
            Self::Sha512(digest) => digest.update(bytes),
        }
    }

    fn finalize(self) -> String {
        match self {
            Self::Md5(context) => hex::encode(context.compute().0),
            Self::Sha1(digest) => hex::encode(digest.finalize()),
            Self::Sha256(digest) => hex::encode(digest.finalize()),
            Self::Sha384(digest) => hex::encode(digest.finalize()),
            Self::Sha512(digest) => hex::encode(digest.finalize()),
        }
    }
}

impl Default for ArtifactPreparer {
    fn default() -> Self {
        Self::new()
    }
}

fn download_error_category(error: &DownloadError) -> &'static str {
    match error {
        DownloadError::Database(_) => "database",
        DownloadError::Executor(_) => "executor",
        DownloadError::Transport(_) => "transport",
        DownloadError::Io(_) => "io",
        DownloadError::InvalidUrl(_) => "invalid_url",
        DownloadError::InvalidDirectory(_) => "invalid_directory",
        DownloadError::InvalidFilename => "invalid_filename",
        DownloadError::Failed(_) => "failed",
        DownloadError::NotificationClosed => "notification_closed",
        DownloadError::TaskNotFound => "task_not_found",
        DownloadError::TaskNotCancellable(_) => "task_not_cancellable",
        DownloadError::Compensation { .. } => "compensation",
        DownloadError::InvalidRecord(_) => "invalid_record",
    }
}

fn resolve_prepare_and_release(
    prepare_result: Result<PreparedArtifact, ArtifactPrepareError>,
    release_result: Result<(), ArtifactPrepareError>,
) -> Result<PreparedArtifact, ArtifactPrepareError> {
    match (prepare_result, release_result) {
        (Err(prepare_error), Err(shutdown_error)) => {
            tracing::error!(
                prepare_error = "prepare_failed",
                shutdown_error = ?shutdown_error,
                "工件准备与下载管理器关闭均失败，保留准备错误"
            );
            Err(prepare_error)
        }
        (Err(prepare_error), Ok(())) => Err(prepare_error),
        (Ok(artifact), Err(shutdown_error)) => {
            tracing::error!(error = ?shutdown_error, "工件准备成功但下载管理器关闭失败");
            Ok(artifact)
        }
        (Ok(artifact), Ok(())) => Ok(artifact),
    }
}

#[cfg(test)]
#[path = "../../tests/support/artifact_preparer_lifecycle.rs"]
mod lifecycle_tests;

#[cfg(test)]
#[path = "../../tests/support/artifact_preparer_receipt.rs"]
mod receipt_tests;

#[cfg(test)]
#[path = "../../tests/support/artifact_preparer_digest.rs"]
mod digest_tests;

#[cfg(test)]
#[path = "../../tests/support/artifact_preparer_prepare.rs"]
mod prepare_tests;

#[cfg(test)]
#[path = "../../tests/support/artifact_preparer_error_handling.rs"]
mod error_handling_tests;

#[cfg(test)]
#[path = "../../tests/support/artifact_preparer_test_database.rs"]
mod test_database;
