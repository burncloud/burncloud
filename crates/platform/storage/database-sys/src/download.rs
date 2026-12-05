//! Database persistence for download module

use burncloud_database::sqlx::Row;
use burncloud_database::{Database, DatabaseError, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// 使用稳定数据库 ID 持久化的下载任务。
///
/// # Examples
///
/// ```
/// use burncloud_database_sys::SysDownload;
///
/// let task = SysDownload {
///     id: 7,
///     url: "https://example.invalid/model.bin".to_owned(),
///     status: "queued".to_owned(),
///     total_length: None,
///     completed_length: Some(0),
///     download_speed: Some(0),
///     download_dir: "/models".to_owned(),
///     filename: "model.bin".to_owned(),
///     retry_count: 0,
///     error: None,
///     final_path: None,
///     completed_at: None,
///     created_at: None,
///     updated_at: None,
///     model: None,
///     source: None,
///     revision: None,
///     variant_id: None,
///     artifact_uri: None,
///     checksum: None,
///     actual_sha256: None,
/// };
/// assert_eq!(task.id, 7);
/// ```
///
/// # Notes
///
/// 下载执行器的运行期任务 ID 不会写入该记录；`id` 是唯一稳定身份。
#[derive(sqlx::FromRow, Serialize, Deserialize, Clone)]
pub struct SysDownload {
    /// 数据库稳定主键。
    pub id: i64,
    /// 下载来源。
    pub url: String,
    /// 统一下载生命周期状态。
    pub status: String,
    /// 文件总字节数。
    pub total_length: Option<i64>,
    /// 已完成字节数。
    pub completed_length: Option<i64>,
    /// 当前下载速度。
    pub download_speed: Option<i64>,
    /// 规范化目标目录。
    pub download_dir: String,
    /// 输出文件名。
    pub filename: String,
    /// 重试次数。
    pub retry_count: i64,
    /// 失败原因。
    pub error: Option<String>,
    /// 最终文件路径。
    pub final_path: Option<String>,
    /// 完成时间。
    pub completed_at: Option<String>,
    /// 创建时间。
    pub created_at: Option<String>,
    /// 更新时间。
    pub updated_at: Option<String>,
    /// 模型仓库身份。
    pub model: Option<String>,
    /// 模型来源。
    pub source: Option<String>,
    /// 仓库修订号。
    pub revision: Option<String>,
    /// 模型变体标识。
    pub variant_id: Option<String>,
    /// 实际工件 URI。
    pub artifact_uri: Option<String>,
    /// 请求期望的 SHA-256 摘要。
    pub checksum: Option<String>,
    /// 文件实际 SHA-256 摘要。
    pub actual_sha256: Option<String>,
}

/// 下载任务数据库门面。
pub struct DownloadDB {
    db: Arc<Database>,
}

impl DownloadDB {
    /// 使用默认数据库配置初始化下载数据库门面。
    ///
    /// `Database::new` 会建立连接并运行数据库迁移；任一步失败都会原样返回错误。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// # let _ = downloads;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn new() -> Result<Self> {
        match Database::new().await {
            Ok(db) => {
                tracing::info!(database_kind = %db.kind(), "下载数据库已初始化");
                Ok(Self { db: Arc::new(db) })
            }
            Err(error) => {
                tracing::error!(error = ?error, "初始化下载数据库失败");
                Err(error)
            }
        }
    }

    /// 按稳定任务 ID 读取单条记录。
    ///
    /// 不存在的任务返回 `Ok(None)`，数据库错误会传播给调用方。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// let task = downloads.get_by_id(1).await?;
    /// # let _ = task;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get_by_id(&self, id: i64) -> Result<Option<SysDownload>> {
        if id <= 0 {
            return Err(DatabaseError::Query("下载任务 ID 必须为正数".into()));
        }
        self.db
            .fetch_optional_with_params(
                "SELECT * FROM sys_downloads WHERE id = ?",
                vec![id.to_string()],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "按稳定 ID 查询下载任务失败");
                error
            })
    }

    /// 复用已初始化的共享数据库连接创建下载数据库门面。
    ///
    /// 不会创建新连接或运行迁移。传入尚未初始化的数据库时返回数据库错误。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use std::sync::Arc;
    /// use burncloud_database::Database;
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let database = Arc::new(Database::new().await?);
    /// let downloads = DownloadDB::new_shared_db(database).await?;
    /// # let _ = downloads;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// 数据库尚未初始化时返回 `DatabaseError::NotInitialized`。
    pub async fn new_shared_db(db: Arc<Database>) -> Result<Self> {
        if let Err(error) = db.get_connection() {
            tracing::error!(error = ?error, "共享下载数据库尚未初始化");
            return Err(error);
        }
        tracing::debug!("复用已初始化的共享下载数据库");
        Ok(Self { db })
    }

    /// 取得已初始化数据库的拥有权并创建下载数据库门面。
    ///
    /// 不会创建新连接或运行迁移。传入尚未初始化的数据库时返回数据库错误。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database::Database;
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let database = Database::new().await?;
    /// let downloads = DownloadDB::new_with_db(database).await?;
    /// # let _ = downloads;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// 数据库尚未初始化时返回 `DatabaseError::NotInitialized`。
    pub async fn new_with_db(db: Database) -> Result<Self> {
        if let Err(error) = db.get_connection() {
            tracing::error!(error = ?error, "下载数据库尚未初始化");
            return Err(error);
        }
        tracing::debug!("取得已初始化下载数据库的拥有权");
        Ok(Self { db: Arc::new(db) })
    }

    fn now_string() -> String {
        Utc::now().to_rfc3339()
    }

    /// Add a new download record
    pub async fn add(
        &self,
        gid: &str,
        uris: Vec<String>,
        download_dir: Option<&str>,
        filename: Option<&str>,
    ) -> Result<()> {
        let uris_json = serde_json::to_string(&uris)?;
        let result = self
            .db
            .execute_query_with_params(
                r#"
                INSERT INTO sys_downloads (gid, status, uris, download_dir, filename, updated_at)
                VALUES (?, 'active', ?, ?, ?, ?)
                "#,
                vec![
                    gid.to_string(),
                    uris_json,
                    download_dir.unwrap_or("").to_string(),
                    filename.unwrap_or("").to_string(),
                    Self::now_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "新增下载记录")?;
        Ok(())
    }

    /// 插入一条等待执行的下载任务并返回稳定数据库 ID。
    ///
    /// 来源、目录和文件名须已由下载管理器校验并规范化。该方法只写入 `queued` 记录；
    /// 执行器任务 ID 仅在执行器接受任务后由管理器维护，不会写入数据库。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// let task_id = downloads
    ///     .insert_task(
    ///         "https://example.invalid/model.bin",
    ///         "/models",
    ///         "model.bin",
    ///     )
    ///     .await?;
    /// # let _ = task_id;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn insert_task(&self, url: &str, download_dir: &str, filename: &str) -> Result<i64> {
        debug_assert!(!url.trim().is_empty());
        debug_assert!(!download_dir.trim().is_empty());
        debug_assert!(!filename.trim().is_empty());

        let now = Self::now_string();
        let rows = self
            .db
            .query_with_params(
                r#"INSERT INTO sys_downloads
                   (url, status, download_dir, filename, created_at, updated_at)
                   VALUES (?, 'queued', ?, ?, ?, ?) RETURNING id"#,
                vec![
                    url.to_string(),
                    download_dir.to_string(),
                    filename.to_string(),
                    now.clone(),
                    now,
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(error = ?error, "写入等待中的下载任务失败");
                error
            })?;
        let row = rows.into_iter().next().ok_or_else(|| {
            let error = DatabaseError::Query("插入下载任务后未返回稳定 ID".into());
            tracing::error!(error = ?error, "读取新建下载任务 ID 失败");
            error
        })?;
        let task_id = row.try_get::<i64, _>(0).map_err(|error| {
            tracing::error!(error = ?error, "读取新建下载任务 ID 失败");
            DatabaseError::from(error)
        })?;
        tracing::info!(task_id, status = "queued", "下载任务已登记");
        Ok(task_id)
    }

    /// 按 GID 读取任务。
    pub async fn get_by_gid(&self, gid: &str) -> Result<Option<SysDownload>> {
        self.db
            .fetch_optional_with_params::<SysDownload>(
                "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, \
                 download_dir, filename, connections, split, retry_count, error, final_path, \
                 completed_at, created_at, updated_at, model, source, revision, variant_id, artifact_uri, checksum, actual_sha256 FROM sys_downloads WHERE gid = ?",
                vec![gid.to_string()],
            )
            .await
    }

    /// 列出需要恢复的任务。
    pub async fn list_incomplete(&self) -> Result<Vec<SysDownload>> {
        self.db
            .fetch_all::<SysDownload>(
                "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, \
                 download_dir, filename, connections, split, retry_count, error, final_path, \
                 completed_at, created_at, updated_at, model, source, revision, variant_id, artifact_uri, checksum, actual_sha256 FROM sys_downloads \
                 WHERE status IN ('pending', 'active', 'waiting', 'paused') ORDER BY id",
            )
            .await
    }

    /// 查找相同来源和目标下最新的可复用完成任务。
    ///
    /// 只返回处于 `verifying` 或 `succeeded` 且已保存最终路径的记录。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// let task = downloads
    ///     .find_completed("https://example.invalid/model.bin", "/models", "model.bin")
    ///     .await?;
    /// # let _ = task;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn find_completed(
        &self,
        url: &str,
        download_dir: &str,
        filename: &str,
    ) -> Result<Option<SysDownload>> {
        debug_assert!(!url.trim().is_empty());
        debug_assert!(!download_dir.trim().is_empty());
        debug_assert!(!filename.trim().is_empty());

        self.db
            .fetch_optional_with_params::<SysDownload>(
                "SELECT * FROM sys_downloads \
                 WHERE url = ? AND download_dir = ? AND filename = ? \
                   AND status IN ('verifying', 'succeeded') \
                   AND final_path IS NOT NULL AND final_path <> '' ORDER BY id DESC LIMIT 1",
                vec![
                    url.to_string(),
                    download_dir.to_string(),
                    filename.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(error = ?error, "查找可复用下载任务失败");
                error
            })
    }

    /// 更新 GID，并保留稳定数据库主键。
    pub async fn update_gid_by_id(&self, id: i64, gid: &str, retry_count: i64) -> Result<()> {
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET gid = ?, retry_count = ?, status = 'pending', \
                 error = NULL, updated_at = ? WHERE id = ? AND status IN ('pending','active','waiting','paused')",
                vec![
                    gid.to_string(),
                    retry_count.to_string(),
                    Self::now_string(),
                    id.to_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "GID 和数据库 ID")?;
        Ok(())
    }

    /// 按稳定任务 ID 更新非终态任务的状态和进度。
    ///
    /// `total_length == 0` 表示总长度未知；其余字节数与速度不得为负，且已知总长度不得小于已完成数。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads
    ///     .update_task_progress(1, "downloading", (100, 40, 8))
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn update_task_progress(
        &self,
        id: i64,
        status: &str,
        progress: (i64, i64, i64),
    ) -> Result<()> {
        let (total_length, completed_length, download_speed) = progress;
        if id <= 0
            || !matches!(status, "queued" | "downloading")
            || total_length < 0
            || completed_length < 0
            || download_speed < 0
            || (total_length > 0 && completed_length > total_length)
        {
            return Err(DatabaseError::Query("下载进度字段无效".into()));
        }
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = ?, total_length = ?, completed_length = ?, \
                 download_speed = ?, updated_at = ? WHERE id = ? \
                 AND (status = ? OR (status = 'queued' AND ? = 'downloading'))",
                vec![
                    status.to_string(),
                    total_length.to_string(),
                    completed_length.to_string(),
                    download_speed.to_string(),
                    Self::now_string(),
                    id.to_string(),
                    status.to_string(),
                    status.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "更新下载进度时数据库写入失败");
                error
            })?;
        ensure_row_updated(result, "下载进度").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化下载进度失败");
            error
        })?;
        tracing::debug!(
            task_id = id,
            status,
            completed_length,
            total_length,
            "下载进度已持久化"
        );
        Ok(())
    }

    /// 保存最终文件信息，并按摘要校验要求结算任务。
    ///
    /// 只允许从 `downloading` 状态完成。`verification_required` 为 true 时进入 `verifying`，
    /// 否则直接进入 `succeeded`。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads
    ///     .mark_completed(1, "/models/model.bin", 100, 100, true)
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mark_completed(
        &self,
        id: i64,
        final_path: &str,
        total_length: i64,
        completed_length: i64,
        verification_required: bool,
    ) -> Result<()> {
        if id <= 0
            || final_path.trim().is_empty()
            || !std::path::Path::new(final_path).is_absolute()
            || total_length < 0
            || completed_length < 0
            || completed_length > total_length
        {
            return Err(DatabaseError::Query("下载完成字段无效".into()));
        }
        let status = if verification_required {
            "verifying"
        } else {
            "succeeded"
        };
        let now = Self::now_string();
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = ?, final_path = ?, total_length = ?, \
                 completed_length = ?, completed_at = ?, updated_at = ? WHERE id = ? AND status = 'downloading'",
                vec![
                    status.to_string(),
                    final_path.to_string(),
                    total_length.to_string(),
                    completed_length.to_string(),
                    now.clone(),
                    now,
                    id.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "写入下载完成状态时数据库操作失败");
                error
            })?;
        ensure_row_updated(result, "完成状态").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化下载完成状态失败");
            error
        })?;
        tracing::info!(task_id = id, status, "下载文件完成状态已持久化");
        Ok(())
    }

    /// 将可结算任务标记为 `failed`，并保存重试次数与失败原因。
    ///
    /// 不允许覆盖 `succeeded`、`failed` 或 `cancelled` 终态。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads.mark_failed(1, 1, "传输失败").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mark_failed(&self, id: i64, retry_count: i64, error: &str) -> Result<()> {
        if id <= 0 || retry_count < 0 || error.trim().is_empty() {
            return Err(DatabaseError::Query("下载失败状态字段无效".into()));
        }
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'failed', retry_count = ?, error = ?, \
                 updated_at = ? WHERE id = ? AND status IN ('queued', 'downloading', 'verifying')",
                vec![
                    retry_count.to_string(),
                    error.to_string(),
                    Self::now_string(),
                    id.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "写入下载失败状态时数据库操作失败");
                error
            })?;
        ensure_row_updated(result, "失败状态").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化下载失败状态失败");
            error
        })?;
        tracing::info!(
            task_id = id,
            retry_count,
            status = "failed",
            "下载任务失败状态已持久化"
        );
        Ok(())
    }

    /// 将仍可取消的任务标记为 `cancelled`。
    ///
    /// 已取消任务重复调用时幂等成功；其他终态不会被覆盖。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads.mark_cancelled(1).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mark_cancelled(&self, id: i64) -> Result<()> {
        if id <= 0 {
            return Err(DatabaseError::Query("下载任务 ID 必须为正数".into()));
        }
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'cancelled', updated_at = ? \
                 WHERE id = ? AND status IN ('queued', 'downloading', 'verifying')",
                vec![Self::now_string(), id.to_string()],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "写入下载取消状态时数据库操作失败");
                error
            })?;
        if result.rows_affected() == 0
            && self
                .get_by_id(id)
                .await?
                .is_some_and(|record| record.status == "cancelled")
        {
            tracing::debug!(task_id = id, "下载任务已取消，重复请求幂等成功");
            return Ok(());
        }
        ensure_row_updated(result, "取消状态").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化下载取消状态失败");
            error
        })?;
        tracing::info!(
            task_id = id,
            status = "cancelled",
            "下载任务取消状态已持久化"
        );
        Ok(())
    }

    /// 为下载任务写入完整模型与工件身份。
    ///
    /// 重复写入相同身份幂等成功；身份不同或任务状态不允许变更时返回数据库错误。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads
    ///     .set_identity(
    ///         1,
    ///         "org/model",
    ///         "huggingface",
    ///         "main",
    ///         "model.bin",
    ///         "https://example.invalid/model.bin",
    ///         "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ///     )
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    #[expect(
        clippy::too_many_arguments,
        reason = "模型身份字段必须显式逐项写入，避免把数据库边界隐藏在无约束字符串中"
    )]
    pub async fn set_identity(
        &self,
        id: i64,
        model: &str,
        source: &str,
        revision: &str,
        variant_id: &str,
        artifact_uri: &str,
        checksum: &str,
    ) -> Result<()> {
        if id <= 0
            || [model, source, revision, variant_id, artifact_uri]
                .into_iter()
                .any(|value| value.trim().is_empty())
            || !valid_sha256(checksum)
        {
            return Err(DatabaseError::Query("下载模型身份字段无效".into()));
        }
        if let Some(record) = self.get_by_id(id).await? {
            if record.model.as_deref() == Some(model)
                && record.source.as_deref() == Some(source)
                && record.revision.as_deref() == Some(revision)
                && record.variant_id.as_deref() == Some(variant_id)
                && record.artifact_uri.as_deref() == Some(artifact_uri)
                && record.checksum.as_deref() == Some(checksum)
            {
                return Ok(());
            }
            if record.model.is_some()
                || record.source.is_some()
                || record.revision.is_some()
                || record.variant_id.is_some()
                || record.artifact_uri.is_some()
                || record.checksum.is_some()
            {
                return Err(DatabaseError::Query("下载任务模型身份冲突".into()));
            }
        }
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET model = ?, source = ?, revision = ?, variant_id = ?, \
                 artifact_uri = ?, checksum = ?, updated_at = ? WHERE id = ? \
                 AND status IN ('queued', 'downloading', 'verifying') \
                 AND ((model IS NULL AND source IS NULL AND revision IS NULL AND variant_id IS NULL \
                       AND artifact_uri IS NULL AND checksum IS NULL) \
                      OR (model = ? AND source = ? AND revision = ? AND variant_id = ? \
                          AND artifact_uri = ? AND checksum = ?))",
                vec![
                    model.to_string(),
                    source.to_string(),
                    revision.to_string(),
                    variant_id.to_string(),
                    artifact_uri.to_string(),
                    checksum.to_string(),
                    Self::now_string(),
                    id.to_string(),
                    model.to_string(),
                    source.to_string(),
                    revision.to_string(),
                    variant_id.to_string(),
                    artifact_uri.to_string(),
                    checksum.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "写入下载模型身份时数据库操作失败");
                error
            })?;
        if result.rows_affected() == 0
            && self.get_by_id(id).await?.is_some_and(|record| {
                record.model.as_deref() == Some(model)
                    && record.source.as_deref() == Some(source)
                    && record.revision.as_deref() == Some(revision)
                    && record.variant_id.as_deref() == Some(variant_id)
                    && record.artifact_uri.as_deref() == Some(artifact_uri)
                    && record.checksum.as_deref() == Some(checksum)
            })
        {
            return Ok(());
        }
        ensure_row_updated(result, "下载身份").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化下载模型身份失败");
            error
        })?;
        tracing::info!(task_id = id, "下载模型身份已持久化");
        Ok(())
    }

    /// 将 `verifying` 任务结算为 `succeeded` 并保存实际 SHA-256。
    ///
    /// 已成功且摘要相同的重复调用幂等成功；其他状态或摘要不匹配返回错误。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads
    ///     .mark_verified(
    ///         1,
    ///         "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ///     )
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mark_verified(&self, id: i64, actual_sha256: &str) -> Result<()> {
        if id <= 0 || !valid_sha256(actual_sha256) {
            return Err(DatabaseError::Query("实际 SHA-256 摘要无效".into()));
        }
        if let Some(record) = self.get_by_id(id).await? {
            if record.status == "succeeded"
                && record.actual_sha256.as_deref() == Some(actual_sha256)
                && record.checksum.as_deref() == Some(actual_sha256)
                && record
                    .final_path
                    .as_deref()
                    .is_some_and(|path| !path.is_empty())
            {
                return Ok(());
            }
        }
        let now = Self::now_string();
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'succeeded', actual_sha256 = ?, \
                 completed_at = COALESCE(completed_at, ?), updated_at = ? WHERE id = ? \
                 AND status = 'verifying' AND checksum = ? \
                 AND final_path IS NOT NULL AND final_path <> ''",
                vec![
                    actual_sha256.to_string(),
                    now.clone(),
                    now,
                    id.to_string(),
                    actual_sha256.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(task_id = id, error = ?error, "写入摘要校验成功状态时数据库操作失败");
                error
            })?;
        ensure_row_updated(result, "摘要校验成功").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化摘要校验成功状态失败");
            error
        })?;
        tracing::info!(
            task_id = id,
            status = "succeeded",
            "下载摘要校验成功状态已持久化"
        );
        Ok(())
    }

    /// 将 `verifying` 任务标记为摘要校验失败。
    ///
    /// `actual_sha256` 可在摘要已计算时提供；错误文本不得为空。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example() -> Result<(), burncloud_database_sys::DatabaseError> {
    /// use burncloud_database_sys::DownloadDB;
    ///
    /// let downloads = DownloadDB::new().await?;
    /// downloads
    ///     .mark_verification_failed(1, None, "摘要不匹配")
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn mark_verification_failed(
        &self,
        id: i64,
        actual_sha256: Option<&str>,
        error: &str,
    ) -> Result<()> {
        if id <= 0
            || actual_sha256.is_some_and(|digest| !valid_sha256(digest))
            || error.trim().is_empty()
        {
            return Err(DatabaseError::Query("摘要失败状态字段无效".into()));
        }
        let result = match actual_sha256 {
            Some(actual_sha256) => self
                .db
                .execute_query_with_params(
                    "UPDATE sys_downloads SET status = 'failed', actual_sha256 = ?, error = ?, \
                         updated_at = ? WHERE id = ? AND status = 'verifying'",
                    vec![
                        actual_sha256.to_string(),
                        error.to_string(),
                        Self::now_string(),
                        id.to_string(),
                    ],
                )
                .await
                .map_err(|error| {
                    tracing::error!(task_id = id, error = ?error, "写入摘要失败状态时数据库操作失败");
                    error
                })?,
            None => self
                .db
                .execute_query_with_params(
                    "UPDATE sys_downloads SET status = 'failed', actual_sha256 = NULL, error = ?, \
                         updated_at = ? WHERE id = ? AND status = 'verifying'",
                    vec![error.to_string(), Self::now_string(), id.to_string()],
                )
                .await
                .map_err(|error| {
                    tracing::error!(task_id = id, error = ?error, "写入摘要失败状态时数据库操作失败");
                    error
                })?,
        };
        ensure_row_updated(result, "摘要校验失败").map_err(|error| {
            tracing::error!(task_id = id, error = ?error, "持久化摘要校验失败状态失败");
            error
        })?;
        tracing::info!(
            task_id = id,
            status = "failed",
            "下载摘要校验失败状态已持久化"
        );
        Ok(())
    }

    /// 按完整模型和工件身份查找最新下载记录。
    ///
    /// 所有身份字段都必须非空；返回记录按创建时间倒序，时间相同时按稳定 ID 倒序。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example(db: &burncloud_database_sys::DownloadDB) -> Result<(), burncloud_database_sys::DatabaseError> {
    /// let task = db
    ///     .find_model_artifact(
    ///         "org/model",
    ///         "huggingface",
    ///         "main",
    ///         "model.gguf",
    ///         "https://example.invalid/model.gguf",
    ///         "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ///     )
    ///     .await?;
    /// # let _ = task;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Notes
    ///
    /// 只匹配六项身份完全相同的记录；不完整的历史身份不会被推断或补齐。
    #[expect(
        clippy::too_many_arguments,
        reason = "查询必须显式匹配模型、来源、版本、变体、URI 和摘要六项身份"
    )]
    pub async fn find_model_artifact(
        &self,
        model: &str,
        source: &str,
        revision: &str,
        variant_id: &str,
        artifact_uri: &str,
        checksum: &str,
    ) -> Result<Option<SysDownload>> {
        if [model, source, revision, variant_id, artifact_uri, checksum]
            .iter()
            .any(|value| value.trim().is_empty())
        {
            return Err(DatabaseError::Query(
                "模型和工件身份字段不能为空".to_string(),
            ));
        }
        self.db
            .fetch_optional_with_params::<SysDownload>(
                "SELECT * FROM sys_downloads \
                 WHERE model = ? AND source = ? AND revision = ? AND variant_id = ? \
                   AND artifact_uri = ? AND checksum = ? \
                 ORDER BY created_at IS NULL ASC, created_at DESC, id DESC LIMIT 1",
                vec![
                    model.to_string(),
                    source.to_string(),
                    revision.to_string(),
                    variant_id.to_string(),
                    artifact_uri.to_string(),
                    checksum.to_string(),
                ],
            )
            .await
            .map_err(|error| {
                tracing::error!(error = ?error, "按完整模型工件身份查询下载记录失败");
                error
            })
    }

    /// 查找指定仓库修订且具有完整工件身份的下载记录。
    ///
    /// 变体标识、工件 URI 和摘要均须存在且非空；结果按创建时间倒序，时间相同时按稳定 ID 倒序。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example(db: &burncloud_database_sys::DownloadDB) -> Result<(), burncloud_database_sys::DatabaseError> {
    /// let tasks = db.model_downloads("org/model", "huggingface", "main").await?;
    /// # let _ = tasks;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Notes
    ///
    /// 旧记录中缺少任一变体身份字段时不会进入结果列表。
    pub async fn model_downloads(
        &self,
        model: &str,
        source: &str,
        revision: &str,
    ) -> Result<Vec<SysDownload>> {
        if [model, source, revision]
            .iter()
            .any(|v| v.trim().is_empty())
        {
            return Err(DatabaseError::Query("模型仓库身份不完整".into()));
        }
        self.db
            .fetch_all_with_params::<SysDownload>(
                "SELECT * FROM sys_downloads WHERE model = ? AND source = ? AND revision = ? \
                 AND variant_id IS NOT NULL AND TRIM(variant_id) <> '' \
                 AND artifact_uri IS NOT NULL AND TRIM(artifact_uri) <> '' \
                 AND checksum IS NOT NULL AND TRIM(checksum) <> '' \
                 ORDER BY created_at IS NULL ASC, created_at DESC, id DESC",
                vec![model.into(), source.into(), revision.into()],
            )
            .await
            .map_err(|error| {
                tracing::error!(error = ?error, "查询模型下载列表失败");
                error
            })
    }

    /// Update download status
    pub async fn update_status(&self, gid: &str, status: &str) -> Result<()> {
        self.db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = ?, updated_at = ? WHERE gid = ?",
                vec![status.to_string(), Self::now_string(), gid.to_string()],
            )
            .await?;
        Ok(())
    }

    /// Update download progress
    pub async fn update_progress(
        &self,
        gid: &str,
        total_length: i64,
        completed_length: i64,
        download_speed: i64,
    ) -> Result<()> {
        self.db
            .execute_query_with_params(
                "UPDATE sys_downloads SET total_length = ?, completed_length = ?, download_speed = ?, updated_at = ? WHERE gid = ?",
                vec![
                    total_length.to_string(),
                    completed_length.to_string(),
                    download_speed.to_string(),
                    Self::now_string(),
                    gid.to_string(),
                ],
            )
            .await?;
        Ok(())
    }

    /// Delete a download record
    pub async fn delete(&self, gid: &str) -> Result<()> {
        self.db
            .execute_query_with_params(
                "DELETE FROM sys_downloads WHERE gid = ?",
                vec![gid.to_string()],
            )
            .await?;
        Ok(())
    }

    /// 按可选的统一状态列出下载记录。
    ///
    /// `status` 只接受 `queued`、`downloading`、`verifying`、`succeeded`、`failed` 和
    /// `cancelled`。结果按创建时间倒序，时间相同时按稳定 ID 倒序。
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn example(db: &burncloud_database_sys::DownloadDB) -> Result<(), burncloud_database_sys::DatabaseError> {
    /// let tasks = db.list(Some("downloading")).await?;
    /// # let _ = tasks;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Notes
    ///
    /// 无效状态返回查询错误；传入 `None` 时返回全部记录。
    pub async fn list(&self, status: Option<&str>) -> Result<Vec<SysDownload>> {
        if status.is_some_and(|value| {
            !matches!(
                value,
                "queued" | "downloading" | "verifying" | "succeeded" | "failed" | "cancelled"
            )
        }) {
            return Err(DatabaseError::Query("下载任务状态无效".to_string()));
        }
        let result = match status {
            Some(status) => {
                self.db
                    .fetch_all_with_params::<SysDownload>(
                        "SELECT * FROM sys_downloads WHERE status = ? \
                         ORDER BY created_at IS NULL ASC, created_at DESC, id DESC",
                        vec![status.to_string()],
                    )
                    .await
            }
            None => {
                self.db
                    .fetch_all::<SysDownload>(
                        "SELECT * FROM sys_downloads \
                         ORDER BY created_at IS NULL ASC, created_at DESC, id DESC",
                    )
                    .await
            }
        };
        result.map_err(|error| {
            tracing::error!(error = ?error, "按状态查询下载列表失败");
            error
        })
    }

    /// 按 GID 查询单条下载记录。
    ///
    /// 只有查询成功且 GID 不存在时才返回 `Ok(None)`；查询失败会向调用方传播，不能被误认为记录不存在。
    pub async fn get(&self, gid: &str) -> Result<Option<SysDownload>> {
        self.db
            .fetch_optional_with_params::<SysDownload>(
                "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, download_dir, filename, connections, split, retry_count, error, final_path, completed_at, created_at, updated_at, model, source, revision, variant_id, artifact_uri, checksum, actual_sha256 \
                 FROM sys_downloads WHERE gid = ?",
                vec![gid.to_string()],
            )
            .await
    }

    /// Update the GID of a download record (used when restoring incomplete downloads)
    pub async fn update_gid(&self, old_gid: &str, new_gid: &str) -> Result<()> {
        self.db
            .execute_query_with_params(
                "UPDATE sys_downloads SET gid = ?, updated_at = ? WHERE gid = ?",
                vec![new_gid.to_string(), Self::now_string(), old_gid.to_string()],
            )
            .await?;
        Ok(())
    }
}

fn ensure_row_updated(
    result: burncloud_database::sqlx::any::AnyQueryResult,
    operation: &str,
) -> Result<()> {
    if result.rows_affected() == 0 {
        return Err(DatabaseError::Query(format!(
            "未找到需要更新的下载记录：{operation}"
        )));
    }
    Ok(())
}

fn valid_sha256(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}
