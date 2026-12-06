use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::error::{executor_error, executor_message, DownloadError, Result};
use crate::executor::ExecutorRuntime;
use crate::manager::{
    invalid_record, DownloadManager, DownloadTaskHandle, DownloadTaskSnapshot, DownloadTaskStatus,
    DownloadWaiter,
};
use crate::monitor::monitor_loop;
use crate::utils::{
    existing_database_file, extract_filename_from_url, normalize_download_dir, sanitize_filename,
    validate_url,
};

struct RuntimeTaskRegistration {
    task_id: i64,
    executor_task_id: String,
    url: String,
    directory: PathBuf,
    filename: String,
    verification_required: bool,
}

impl DownloadManager {
    /// 初始化下载数据库、edl 服务与监控循环。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let manager = burncloud_download::DownloadManager::new().await?;
    /// # drop(manager);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 此方法需要 Tokio 运行时，并会启动 edl 服务。
    pub async fn new() -> Result<Self> {
        Self::with_store(burncloud_database_sys::DownloadDB::new().await?).await
    }

    /// 使用主服务的数据库连接启动下载器，使目录读取与下载写入始终指向同一数据库。
    ///
    /// # Examples
    /// ```no_run
    /// # async fn example(db: std::sync::Arc<burncloud_database::Database>) -> Result<(), burncloud_download::DownloadError> {
    /// let manager = burncloud_download::DownloadManager::with_database(db).await?;
    /// # Ok(()) }
    /// ```
    /// # Notes
    /// 与 `new` 一样会启动 edl 服务，不会恢复数据库中的未完成任务。
    pub async fn with_database(db: Arc<burncloud_database::Database>) -> Result<Self> {
        Self::with_store(burncloud_database_sys::DownloadDB::new_shared_db(db).await?).await
    }

    async fn with_store(db: burncloud_database_sys::DownloadDB) -> Result<Self> {
        let db = Arc::new(db);
        let executor = Arc::new(ExecutorRuntime::start().await?);
        let task_states = Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new()));
        let cancellation = CancellationToken::new();
        let mut manager = Self {
            executor,
            db,
            task_states,
            start_lock: tokio::sync::Mutex::new(()),
            task_lock: Arc::new(tokio::sync::Mutex::new(())),
            cancellation,
            monitor: None,
        };
        let executor = Arc::clone(&manager.executor);
        let db = Arc::clone(&manager.db);
        let task_states = Arc::clone(&manager.task_states);
        let task_lock = Arc::clone(&manager.task_lock);
        let cancellation = manager.cancellation.clone();
        manager.monitor = Some(tokio::spawn(async move {
            monitor_loop(executor, db, task_states, task_lock, cancellation).await;
        }));

        Ok(manager)
    }

    /// 关闭监控循环、JSON-RPC 客户端与 edl 子进程。
    ///
    /// 重复调用安全；若某一步失败会返回 `DownloadError`，保留仍需重试的资源句柄。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_download::DownloadError> {
    /// let mut manager = burncloud_download::DownloadManager::new().await?;
    /// manager.shutdown().await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 错误
    ///
    /// 监控循环等待、JSON-RPC 关闭或子进程终止 / 回收失败时返回错误。
    ///
    /// # 注意
    ///
    /// 调用方应在不再提交下载任务时关闭管理器；关闭会取消并等待监控循环。
    pub async fn shutdown(&mut self) -> Result<()> {
        self.cancellation.cancel();
        let monitor_result = match self.monitor.take() {
            Some(monitor) => monitor
                .await
                .map_err(|error| executor_error("等待下载监控循环退出失败", error)),
            None => Ok(()),
        };
        let executor_result = self.executor.shutdown().await;

        let result = match (monitor_result, executor_result) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
            (Err(monitor_error), Err(executor_error)) => {
                tracing::error!(
                    monitor_error = ?monitor_error,
                    executor_error = ?executor_error,
                    "关闭下载管理器时监控与执行器均失败"
                );
                Err(executor_message(format!(
                    "{monitor_error}；关闭执行器也失败：{executor_error}"
                )))
            }
        };
        if let Err(error) = &result {
            tracing::error!(error = ?error, "关闭下载管理器失败");
        }
        result
    }

    /// 查询 edl 子进程是否仍在运行。
    ///
    /// 已退出的子进程会在查询时回收；句柄已回收时返回 `false`。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_download::DownloadError> {
    /// let manager = burncloud_download::DownloadManager::new().await?;
    /// let running = manager.is_executor_running().await?;
    /// # let _ = running;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 错误
    ///
    /// 操作系统无法读取子进程状态时返回 `DownloadError::Executor`。
    ///
    /// # 注意
    ///
    /// 此查询只检查当前子进程，不会启动或重启执行器。
    pub async fn is_executor_running(&self) -> Result<bool> {
        self.executor.is_child_running().await
    }

    /// 创建或复用下载任务，并在任务登记后立即返回。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// let handle = manager
    ///     .start_download("https://example.com/model.gguf", "models", true)
    ///     .await?;
    /// println!("task {}", handle.task_id);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 此方法校验并登记任务后立即返回；调用方只需保存稳定 `task_id`。
    ///
    /// `verification_required` 为 `true` 时，传输完成后等待调用方提交摘要校验结果。
    pub async fn start_download(
        &self,
        url: &str,
        dir: &str,
        verification_required: bool,
    ) -> Result<DownloadTaskHandle> {
        self.start_download_internal(url, dir, verification_required)
            .await
    }

    async fn start_download_internal(
        &self,
        url: &str,
        dir: &str,
        verification_required: bool,
    ) -> Result<DownloadTaskHandle> {
        let url = validate_url(url).await?.to_string();
        let filename = extract_filename_from_url(&url)
            .as_deref()
            .map(sanitize_filename)
            .transpose()?
            .ok_or(DownloadError::InvalidFilename)?;
        let directory = normalize_download_dir(dir).await?;
        let directory_text = directory.to_string_lossy().into_owned();

        let _start_guard = self.start_lock.lock().await;
        {
            let mut states = self.task_states.lock().await;
            if let Some(state) = states
                .values_mut()
                .find(|state| state.matches_key(&url, &directory, &filename))
            {
                return Ok(state.join(verification_required));
            }
        }

        if let Some(record) = self
            .find_reusable_record(&url, &directory_text, &filename)
            .await?
        {
            return handle_from_record(&record);
        }

        self.start_or_join(&url, directory, filename, verification_required)
            .await
    }

    /// 按稳定任务 ID 读取并合并数据库记录和运行期状态。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// if let Some(snapshot) = manager.get_task(7).await? {
    ///     println!("task {}: {:?}", snapshot.task_id, snapshot.status);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 不存在的任务返回 `None`；损坏的持久化字段返回 `InvalidRecord`。
    pub async fn get_task(&self, task_id: i64) -> Result<Option<DownloadTaskSnapshot>> {
        if task_id <= 0 {
            return Err(invalid_record("下载任务 ID 必须为正数"));
        }
        let Some(record) = self.db.get_by_id(task_id).await? else {
            return Ok(None);
        };
        let mut snapshot = snapshot_from_record(record, task_id)?;
        let runtime = self.task_states.lock().await;
        if let Some(state) = runtime.get(&task_id) {
            merge_runtime_state(&mut snapshot, task_id, state)?;
        }

        Ok(Some(snapshot))
    }

    /// 将模型仓库身份绑定到稳定下载任务。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// let handle = manager
    ///     .start_download("https://example.com/model.bin", "models", true)
    ///     .await?;
    /// manager
    ///     .set_task_identity(
    ///         handle.task_id,
    ///         "org/model",
    ///         "huggingface",
    ///         "main",
    ///         "default",
    ///         "https://example.com/model.bin",
    ///         "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ///     )
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 相同身份的重复写入幂等成功；不同身份会返回错误。
    ///
    /// # Errors
    ///
    /// 任务不存在、身份字段无效、任务状态不允许写入或数据库操作失败时返回错误。
    #[expect(
        clippy::too_many_arguments,
        reason = "下载身份字段必须显式逐项传递，保持数据库身份契约可审计"
    )]
    pub async fn set_task_identity(
        &self,
        task_id: i64,
        model: &str,
        source: &str,
        revision: &str,
        variant_id: &str,
        artifact_uri: &str,
        checksum: &str,
    ) -> Result<()> {
        self.get_task(task_id)
            .await?
            .ok_or(DownloadError::TaskNotFound)?;
        self.db
            .set_identity(
                task_id,
                model,
                source,
                revision,
                variant_id,
                artifact_uri,
                checksum,
            )
            .await?;
        Ok(())
    }

    /// 将处于 `Verifying` 的任务提交为摘要校验成功。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// manager
    ///     .mark_task_verified(
    ///         7,
    ///         "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ///     )
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 已成功且实际摘要相同的重复提交幂等成功，其他终态不会被覆盖。
    ///
    /// # Errors
    ///
    /// 任务不存在、状态不是 `Verifying`、摘要无效或数据库写入失败时返回错误。
    pub async fn mark_task_verified(&self, task_id: i64, actual_sha256: &str) -> Result<()> {
        let _task_guard = self.task_lock.lock().await;
        let snapshot = self
            .get_task(task_id)
            .await?
            .ok_or(DownloadError::TaskNotFound)?;
        if snapshot.status == DownloadTaskStatus::Succeeded
            && snapshot.actual_sha256.as_deref() == Some(actual_sha256)
        {
            self.db.mark_verified(task_id, actual_sha256).await?;
            return Ok(());
        }
        if snapshot.status != DownloadTaskStatus::Verifying {
            return Err(invalid_record(format!(
                "任务 {task_id} 当前状态 {:?} 不允许提交摘要成功",
                snapshot.status
            )));
        }
        self.db.mark_verified(task_id, actual_sha256).await?;
        Ok(())
    }

    /// 将处于 `Verifying` 的任务提交为摘要校验失败。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// manager
    ///     .mark_task_verification_failed(7, None, "摘要不匹配")
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 此方法不删除文件；文件清理和重新下载由 Node preparation 负责。
    ///
    /// # Errors
    ///
    /// 任务不存在、状态不是 `Verifying`、字段无效或数据库写入失败时返回错误。
    pub async fn mark_task_verification_failed(
        &self,
        task_id: i64,
        actual_sha256: Option<&str>,
        error: &str,
    ) -> Result<()> {
        let _task_guard = self.task_lock.lock().await;
        let snapshot = self
            .get_task(task_id)
            .await?
            .ok_or(DownloadError::TaskNotFound)?;
        if snapshot.status != DownloadTaskStatus::Verifying {
            return Err(invalid_record(format!(
                "任务 {task_id} 当前状态 {:?} 不允许提交摘要失败",
                snapshot.status
            )));
        }
        self.db
            .mark_verification_failed(task_id, actual_sha256, error)
            .await?;
        Ok(())
    }

    /// 取消仍处于可取消状态的下载任务并通知全部等待者。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// let snapshot = manager.cancel_task(7).await?;
    /// assert_eq!(snapshot.status, burncloud_download::DownloadTaskStatus::Cancelled);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 执行器取消先于数据库状态写入；持久化失败会返回补偿错误，调用方不得把它当作已取消。
    pub async fn cancel_task(&self, task_id: i64) -> Result<DownloadTaskSnapshot> {
        let _task_guard = self.task_lock.lock().await;
        let _start_guard = self.start_lock.lock().await;
        let Some(snapshot) = self.get_task(task_id).await? else {
            return Err(DownloadError::TaskNotFound);
        };
        if snapshot.status == DownloadTaskStatus::Cancelled {
            return Ok(snapshot);
        }
        let should_remove_executor = match snapshot.status {
            DownloadTaskStatus::Succeeded | DownloadTaskStatus::Failed => {
                return Err(DownloadError::TaskNotCancellable(format!(
                    "任务当前状态为 {:?}",
                    snapshot.status
                )));
            }
            DownloadTaskStatus::Queued | DownloadTaskStatus::Downloading => true,
            DownloadTaskStatus::Verifying | DownloadTaskStatus::Cancelled => false,
        };
        if should_remove_executor {
            self.remove_executor_task(task_id).await?;
        }

        self.persist_cancellation(task_id, should_remove_executor)
            .await?;

        let waiters = self
            .task_states
            .lock()
            .await
            .remove(&task_id)
            .map(|mut state| std::mem::take(&mut state.waiters))
            .unwrap_or_default();
        notify_cancelled_waiters(task_id, waiters).await;
        self.get_task(task_id)
            .await?
            .ok_or(DownloadError::TaskNotFound)
    }

    async fn remove_executor_task(&self, task_id: i64) -> Result<()> {
        let executor_task_id = self
            .task_states
            .lock()
            .await
            .get(&task_id)
            .map(|state| state.executor_task_id.clone())
            .ok_or_else(|| executor_message("活动任务缺少运行期执行器映射"))?;
        if let Err(error) = self
            .executor
            .rpc_client
            .remove_task(&executor_task_id)
            .await
        {
            tracing::error!(task_id, error = ?error, "取消 edl 下载任务失败");
            return Err(error);
        }
        tracing::info!(task_id, "edl 下载任务已取消");
        Ok(())
    }

    async fn persist_cancellation(&self, task_id: i64, executor_was_removed: bool) -> Result<()> {
        if let Err(error) = self.db.mark_cancelled(task_id).await {
            return Err(DownloadError::Compensation {
                operation: error.to_string(),
                cleanup: if executor_was_removed {
                    "执行器任务已移除，无法自动恢复原任务".to_string()
                } else {
                    "无需移除执行器任务".to_string()
                },
            });
        }
        Ok(())
    }

    /// 等待指定下载任务完成并返回现存的最终文件路径。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// let handle = manager
    ///     .start_download("https://example.com/model.gguf", "models", true)
    ///     .await?;
    /// let path = manager.wait_for_task(handle.task_id).await?;
    /// println!("{}", path.display());
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # 注意
    ///
    /// 等待复用运行期任务状态中的通知通道；等待者关闭不会影响后台下载。
    pub async fn wait_for_task(&self, task_id: i64) -> Result<PathBuf> {
        if task_id <= 0 {
            return Err(invalid_record("下载任务 ID 必须为正数"));
        }
        let receiver = {
            let _start_guard = self.start_lock.lock().await;
            let mut states = self.task_states.lock().await;
            states.get_mut(&task_id).and_then(|state| {
                matches!(
                    state.status,
                    DownloadTaskStatus::Queued | DownloadTaskStatus::Downloading
                )
                .then(|| {
                    let (sender, receiver) = oneshot::channel();
                    state.waiters.push(sender);
                    receiver
                })
            })
        };
        if let Some(receiver) = receiver {
            receive_result(receiver).await?;
        }
        let snapshot = self
            .get_task(task_id)
            .await?
            .ok_or(DownloadError::TaskNotFound)?;
        match snapshot.status {
            DownloadTaskStatus::Succeeded | DownloadTaskStatus::Verifying => {
                final_path_from_snapshot(&snapshot).await
            }
            DownloadTaskStatus::Failed => Err(DownloadError::Failed(
                snapshot.error.unwrap_or_else(|| "下载任务失败".to_string()),
            )),
            DownloadTaskStatus::Cancelled => Err(DownloadError::Failed(
                snapshot
                    .error
                    .unwrap_or_else(|| "下载任务已取消".to_string()),
            )),
            DownloadTaskStatus::Queued | DownloadTaskStatus::Downloading => {
                Err(DownloadError::NotificationClosed)
            }
        }
    }

    #[cfg(test)]
    pub(super) async fn finish_task(
        &self,
        task_id: i64,
        result: std::result::Result<PathBuf, DownloadError>,
    ) -> Result<()> {
        settle_task(
            &self.task_lock,
            &self.db,
            &self.task_states,
            task_id,
            result,
        )
        .await
    }

    /// 下载 HTTP 或 HTTPS 资源，并在任务完成后返回最终文件路径。
    ///
    /// # 示例
    ///
    /// ```no_run
    /// # async fn example(
    /// #     manager: &burncloud_download::DownloadManager,
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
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
    /// 这是普通下载的等待包装：登记不要求摘要校验的任务，再等待同一稳定任务 ID。
    pub async fn download(&self, url: &str, dir: &str) -> Result<PathBuf> {
        let handle = self.start_download_internal(url, dir, false).await?;
        self.wait_for_task(handle.task_id).await
    }

    async fn start_or_join(
        &self,
        url: &str,
        directory: PathBuf,
        filename: String,
        verification_required: bool,
    ) -> Result<DownloadTaskHandle> {
        let directory_text = directory.to_string_lossy().into_owned();
        let task_id = self.db.insert_task(url, &directory_text, &filename).await?;
        let output_path = directory.join(&filename);
        let executor_task_id = self
            .submit_executor_task(task_id, url, &output_path)
            .await?;
        self.register_runtime_task(RuntimeTaskRegistration {
            task_id,
            executor_task_id,
            url: url.to_string(),
            directory,
            filename,
            verification_required,
        })
        .await
    }

    async fn submit_executor_task(
        &self,
        task_id: i64,
        url: &str,
        output_path: &std::path::Path,
    ) -> Result<String> {
        match self
            .executor
            .rpc_client
            .add_uri(url, &output_path.to_string_lossy())
            .await
        {
            Ok(executor_task_id) => Ok(executor_task_id),
            Err(operation) => {
                let error = self.fail_registration(task_id, None, operation).await;
                tracing::error!(task_id, error = ?error, "提交 edl 下载任务失败");
                Err(error)
            }
        }
    }

    async fn register_runtime_task(
        &self,
        registration: RuntimeTaskRegistration,
    ) -> Result<DownloadTaskHandle> {
        let RuntimeTaskRegistration {
            task_id,
            executor_task_id,
            url,
            directory,
            filename,
            verification_required,
        } = registration;
        let state = crate::manager::TaskRuntimeState {
            task_id,
            executor_task_id: executor_task_id.clone(),
            url,
            download_dir: directory,
            filename,
            status: DownloadTaskStatus::Queued,
            verification_required,
            retry_count: 0,
            total_bytes: None,
            completed_bytes: 0,
            download_speed: 0,
            last_progress_at: std::time::Instant::now(),
            waiters: Vec::new(),
        };
        let handle = DownloadTaskHandle {
            task_id,
            status: state.status,
        };
        let mut states = self.task_states.lock().await;
        if states.contains_key(&task_id) {
            drop(states);
            let operation = invalid_record(format!(
                "稳定任务 ID {task_id} 已存在于下载管理器运行期状态表"
            ));
            let error = self
                .fail_registration(task_id, Some(&executor_task_id), operation)
                .await;
            tracing::error!(task_id, error = ?error, "登记 edl 下载任务到运行期状态表失败");
            return Err(error);
        }
        states.insert(task_id, state);
        tracing::info!(task_id, status = "queued", "下载任务已登记并提交给 edl");
        Ok(handle)
    }

    async fn fail_registration(
        &self,
        task_id: i64,
        executor_task_id: Option<&str>,
        operation: DownloadError,
    ) -> DownloadError {
        let mut cleanup_errors = Vec::new();
        if let Some(executor_task_id) = executor_task_id {
            if let Err(error) = self.executor.rpc_client.remove_task(executor_task_id).await {
                cleanup_errors.push(format!("移除 edl 任务失败：{error}"));
            }
        }
        let operation_message = operation.to_string();
        if let Err(error) = self.db.mark_failed(task_id, 0, &operation_message).await {
            cleanup_errors.push(format!("持久化下载任务失败状态失败：{error}"));
        }

        if cleanup_errors.is_empty() {
            operation
        } else {
            DownloadError::Compensation {
                operation: operation_message,
                cleanup: cleanup_errors.join("；"),
            }
        }
    }

    async fn find_reusable_record(
        &self,
        url: &str,
        directory: &str,
        filename: &str,
    ) -> Result<Option<burncloud_database_sys::SysDownload>> {
        let Some(record) = self.db.find_completed(url, directory, filename).await? else {
            return Ok(None);
        };
        let Some(path) = record.final_path.as_deref() else {
            return Ok(None);
        };
        if existing_database_file(path).await?.is_some() {
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }
}

fn snapshot_from_record(
    record: burncloud_database_sys::SysDownload,
    task_id: i64,
) -> Result<DownloadTaskSnapshot> {
    if record.id != task_id {
        return Err(invalid_record(format!(
            "查询任务 ID {task_id} 与数据库记录 ID {} 不一致",
            record.id
        )));
    }
    let status = status_from_record(&record.status).ok_or_else(|| {
        invalid_record(format!(
            "任务 {} 的数据库状态无效：{}",
            record.id, record.status
        ))
    })?;
    let url = record_url(&record)?;
    let download_dir = record_download_dir(&record)?;
    let filename = record_filename(&record)?;
    let (total_bytes, completed_bytes, download_speed) = record_progress(&record)?;
    let final_path = record_final_path(&record, status)?;
    validate_optional_record_fields(&record)?;

    Ok(DownloadTaskSnapshot {
        task_id: record.id,
        url,
        download_dir,
        filename,
        status,
        completed_bytes,
        total_bytes,
        download_speed,
        error: record.error,
        final_path,
        actual_sha256: record.actual_sha256,
    })
}

fn record_progress(
    record: &burncloud_database_sys::SysDownload,
) -> Result<(Option<u64>, u64, u64)> {
    let total_bytes = record
        .total_length
        .map(|value| non_negative_bytes(value, "total_length"))
        .transpose()?
        .filter(|value| *value > 0);
    let completed_bytes = record
        .completed_length
        .map(|value| non_negative_bytes(value, "completed_length"))
        .transpose()?
        .unwrap_or(0);
    let download_speed = record
        .download_speed
        .map(|value| non_negative_bytes(value, "download_speed"))
        .transpose()?
        .unwrap_or(0);
    if total_bytes.is_some_and(|total| completed_bytes > total) {
        return Err(invalid_record(format!(
            "任务 {} 的已完成字节数大于总字节数",
            record.id
        )));
    }
    Ok((total_bytes, completed_bytes, download_speed))
}

fn record_final_path(
    record: &burncloud_database_sys::SysDownload,
    status: DownloadTaskStatus,
) -> Result<Option<PathBuf>> {
    let final_path = record
        .final_path
        .as_ref()
        .map(|path| {
            if path.trim().is_empty() {
                return Err(invalid_record(format!("任务 {} 的最终路径为空", record.id)));
            }
            let path = PathBuf::from(path);
            if !path.is_absolute() {
                return Err(invalid_record(format!(
                    "任务 {} 的最终路径不是绝对路径",
                    record.id
                )));
            }
            Ok(path)
        })
        .transpose()?;
    if matches!(
        status,
        DownloadTaskStatus::Verifying | DownloadTaskStatus::Succeeded
    ) && final_path.is_none()
    {
        return Err(invalid_record(format!(
            "任务 {} 的完成状态缺少最终路径",
            record.id
        )));
    }
    Ok(final_path)
}

fn validate_optional_record_fields(record: &burncloud_database_sys::SysDownload) -> Result<()> {
    if record
        .error
        .as_deref()
        .is_some_and(|error| error.trim().is_empty())
    {
        return Err(invalid_record(format!("任务 {} 的错误信息为空", record.id)));
    }
    if record
        .actual_sha256
        .as_deref()
        .is_some_and(|digest| !valid_sha256(digest))
    {
        return Err(invalid_record(format!("任务 {} 的实际摘要无效", record.id)));
    }
    Ok(())
}

fn merge_runtime_state(
    snapshot: &mut DownloadTaskSnapshot,
    task_id: i64,
    state: &crate::manager::TaskRuntimeState,
) -> Result<()> {
    if state.task_id != task_id
        || state.url != snapshot.url
        || state.download_dir != snapshot.download_dir
        || state.filename != snapshot.filename
    {
        return Err(invalid_record(format!(
            "任务 {} 的运行期身份与数据库记录不一致",
            snapshot.task_id
        )));
    }
    if !matches!(
        snapshot.status,
        DownloadTaskStatus::Verifying
            | DownloadTaskStatus::Succeeded
            | DownloadTaskStatus::Failed
            | DownloadTaskStatus::Cancelled
    ) {
        snapshot.status = state.status;
        snapshot.total_bytes = state.total_bytes;
        snapshot.completed_bytes = state.completed_bytes;
        snapshot.download_speed = state.download_speed;
    }
    if snapshot
        .total_bytes
        .is_some_and(|total| snapshot.completed_bytes > total)
    {
        return Err(invalid_record(format!(
            "任务 {} 的运行期已完成字节数大于总字节数",
            snapshot.task_id
        )));
    }
    Ok(())
}

pub(super) async fn settle_task(
    task_lock: &tokio::sync::Mutex<()>,
    db: &burncloud_database_sys::DownloadDB,
    task_states: &tokio::sync::Mutex<
        std::collections::HashMap<i64, crate::manager::TaskRuntimeState>,
    >,
    task_id: i64,
    result: std::result::Result<PathBuf, DownloadError>,
) -> Result<()> {
    let _task_guard = task_lock.lock().await;
    let (expected_path, retry_count, verification_required) = {
        let states = task_states.lock().await;
        let state = states
            .get(&task_id)
            .ok_or_else(|| invalid_record(format!("任务 {task_id} 不在运行期状态表中")))?;
        if matches!(
            state.status,
            DownloadTaskStatus::Succeeded
                | DownloadTaskStatus::Failed
                | DownloadTaskStatus::Cancelled
        ) {
            return Err(invalid_record(format!(
                "任务 {task_id} 已处于终态 {:?}",
                state.status
            )));
        }
        (
            state.download_dir.join(&state.filename),
            state.retry_count,
            state.verification_required,
        )
    };

    let notification = persist_task_result(
        db,
        task_id,
        &expected_path,
        retry_count,
        verification_required,
        result,
    )
    .await?;

    let waiters = task_states
        .lock()
        .await
        .remove(&task_id)
        .map(|mut state| std::mem::take(&mut state.waiters))
        .unwrap_or_default();
    notify_task_waiters(task_id, waiters, &notification);
    log_settlement_result(task_id, verification_required, &notification);

    Ok(())
}

async fn persist_task_result(
    db: &burncloud_database_sys::DownloadDB,
    task_id: i64,
    expected_path: &std::path::Path,
    retry_count: u8,
    verification_required: bool,
    result: std::result::Result<PathBuf, DownloadError>,
) -> Result<std::result::Result<PathBuf, DownloadError>> {
    match result {
        Ok(path) => {
            if !path.is_absolute() || path != expected_path {
                return Err(invalid_record(format!(
                    "任务 {task_id} 的最终路径与登记目标不一致"
                )));
            }
            let Some(path) = existing_database_file(&path.to_string_lossy()).await? else {
                return Err(DownloadError::Failed(
                    "下载任务的最终文件不存在或不是普通文件".to_string(),
                ));
            };
            let file_length = tokio::fs::metadata(&path).await?.len();
            let file_length = i64::try_from(file_length)
                .map_err(|_| invalid_record("下载文件大小超出数据库范围"))?;
            db.mark_completed(
                task_id,
                &path.to_string_lossy(),
                file_length,
                file_length,
                verification_required,
            )
            .await?;
            Ok(Ok(path))
        }
        Err(error) => {
            db.mark_failed(task_id, i64::from(retry_count), &error.to_string())
                .await?;
            Ok(Err(error))
        }
    }
}

fn notify_task_waiters(
    task_id: i64,
    waiters: Vec<DownloadWaiter>,
    notification: &std::result::Result<PathBuf, DownloadError>,
) {
    for waiter in waiters {
        let result = match notification {
            Ok(path) => Ok(path.clone()),
            Err(error) => Err(error.to_string()),
        };
        if waiter.send(result).is_err() {
            tracing::debug!(task_id, "下载任务等待者已关闭");
        }
    }
}

fn log_settlement_result(
    task_id: i64,
    verification_required: bool,
    notification: &std::result::Result<PathBuf, DownloadError>,
) {
    match notification {
        Ok(_) => {
            let status = if verification_required {
                "verifying"
            } else {
                "succeeded"
            };
            tracing::info!(task_id, status, "下载任务已完成并通知等待者");
        }
        Err(error) => {
            let error_kind = match &error {
                DownloadError::Database(_) => "database",
                DownloadError::Executor(_) => "executor",
                DownloadError::Transport(_) => "transport",
                DownloadError::Io(_) => "io",
                DownloadError::InvalidUrl(_) => "invalid_url",
                DownloadError::InvalidDirectory(_) => "invalid_directory",
                DownloadError::InvalidFilename => "invalid_filename",
                DownloadError::Failed(_) => "download",
                DownloadError::NotificationClosed => "notification",
                DownloadError::TaskNotFound => "not_found",
                DownloadError::TaskNotCancellable(_) => "not_cancellable",
                DownloadError::Compensation { .. } => "compensation",
                DownloadError::InvalidRecord(_) => "invalid_record",
            };
            tracing::warn!(
                task_id,
                error_kind,
                status = "failed",
                "下载任务失败并通知等待者"
            );
        }
    }
}

pub(super) fn status_from_record(value: &str) -> Option<DownloadTaskStatus> {
    match value {
        "queued" => Some(DownloadTaskStatus::Queued),
        "downloading" => Some(DownloadTaskStatus::Downloading),
        "verifying" => Some(DownloadTaskStatus::Verifying),
        "succeeded" => Some(DownloadTaskStatus::Succeeded),
        "failed" => Some(DownloadTaskStatus::Failed),
        "cancelled" => Some(DownloadTaskStatus::Cancelled),
        _ => None,
    }
}

fn handle_from_record(record: &burncloud_database_sys::SysDownload) -> Result<DownloadTaskHandle> {
    let status = status_from_record(&record.status).ok_or_else(|| {
        invalid_record(format!(
            "任务 {} 的数据库状态无效：{}",
            record.id, record.status
        ))
    })?;
    Ok(DownloadTaskHandle {
        task_id: record.id,
        status,
    })
}

fn record_url(record: &burncloud_database_sys::SysDownload) -> Result<String> {
    if record.url.trim().is_empty() {
        return Err(invalid_record(format!("任务 {} 缺少有效 URL", record.id)));
    }
    let url = url::Url::parse(&record.url)
        .map_err(|error| invalid_record(format!("任务 {} 的 URL 无效：{error}", record.id)))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(invalid_record(format!(
            "任务 {} 的 URL 协议或主机无效",
            record.id
        )));
    }
    Ok(record.url.clone())
}

fn record_download_dir(record: &burncloud_database_sys::SysDownload) -> Result<PathBuf> {
    if record.download_dir.trim().is_empty() {
        return Err(invalid_record(format!("任务 {} 缺少下载目录", record.id)));
    }
    let directory = PathBuf::from(&record.download_dir);
    if !directory.is_absolute() {
        return Err(invalid_record(format!(
            "任务 {} 的下载目录不是绝对路径",
            record.id
        )));
    }
    Ok(directory)
}

fn record_filename(record: &burncloud_database_sys::SysDownload) -> Result<String> {
    if record.filename.trim().is_empty() {
        return Err(invalid_record(format!("任务 {} 缺少有效文件名", record.id)));
    }
    let filename = sanitize_filename(&record.filename)
        .map_err(|_| invalid_record(format!("任务 {} 的文件名无效", record.id)))?;
    if filename != record.filename {
        return Err(invalid_record(format!(
            "任务 {} 的文件名未按跨平台规则清理",
            record.id
        )));
    }
    Ok(filename)
}

fn non_negative_bytes(value: i64, field: &str) -> Result<u64> {
    u64::try_from(value).map_err(|_| invalid_record(format!("任务字段 {field} 不能为负数")))
}

fn valid_sha256(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn final_path_from_snapshot(snapshot: &DownloadTaskSnapshot) -> Result<PathBuf> {
    let Some(path) = snapshot.final_path.as_deref() else {
        return Err(DownloadError::Failed(
            "下载任务缺少最终文件路径".to_string(),
        ));
    };
    existing_database_file(&path.to_string_lossy())
        .await?
        .ok_or_else(|| DownloadError::Failed("下载任务的最终文件路径无效".to_string()))
}

async fn notify_cancelled_waiters(task_id: i64, waiters: Vec<DownloadWaiter>) {
    for waiter in waiters {
        if waiter.send(Err("下载任务已取消".to_string())).is_err() {
            tracing::debug!(task_id, "下载任务等待者已关闭");
        }
    }
}

async fn receive_result(
    receiver: oneshot::Receiver<std::result::Result<PathBuf, String>>,
) -> Result<PathBuf> {
    match receiver.await {
        Ok(Ok(path)) => Ok(path),
        Ok(Err(error)) => Err(DownloadError::Failed(error)),
        Err(_) => Err(DownloadError::NotificationClosed),
    }
}

#[cfg(test)]
#[path = "../tests/support/model_artifact_reuse.rs"]
mod model_artifact_reuse_tests;

#[cfg(test)]
#[path = "../tests/support/task_lifecycle.rs"]
mod task_lifecycle_tests;

#[cfg(test)]
#[path = "../tests/support/manager_shutdown.rs"]
mod manager_shutdown_tests;
