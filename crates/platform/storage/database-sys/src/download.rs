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

    /// 按稳定任务 ID 读取单条记录，避免每次 HTTP 轮询扫描完整历史。
    ///
    /// # Examples
    /// 已删除任务返回 `Ok(None)`，数据库读取错误作为 `Err` 返回。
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

        let rows = self
            .db
            .query_with_params(
                r#"INSERT INTO sys_downloads (url, status, download_dir, filename, updated_at)
                   VALUES (?, 'queued', ?, ?, ?) RETURNING id"#,
                vec![
                    url.to_string(),
                    download_dir.to_string(),
                    filename.to_string(),
                    Self::now_string(),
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

    /// 查找相同 URL、目录和文件名的已完成任务。
    pub async fn find_completed(
        &self,
        url: &str,
        download_dir: &str,
        filename: &str,
    ) -> Result<Option<SysDownload>> {
        self.db
            .fetch_optional_with_params::<SysDownload>(
                "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, \
                 download_dir, filename, connections, split, retry_count, error, final_path, \
                 completed_at, created_at, updated_at, model, source, revision, variant_id, artifact_uri, checksum, actual_sha256 FROM sys_downloads \
                 WHERE url = ? AND download_dir = ? AND filename = ? \
                   AND status = 'completed' AND final_path IS NOT NULL ORDER BY id DESC LIMIT 1",
                vec![
                    url.to_string(),
                    download_dir.to_string(),
                    filename.to_string(),
                ],
            )
            .await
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

    /// 更新任务状态和进度。
    pub async fn update_task_progress(
        &self,
        id: i64,
        gid: &str,
        status: &str,
        progress: (i64, i64, i64),
    ) -> Result<()> {
        let (total_length, completed_length, download_speed) = progress;
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = ?, total_length = ?, completed_length = ?, \
                 download_speed = ?, updated_at = ? WHERE id = ? AND gid = ? AND status IN ('pending','active','waiting','paused')",
                vec![
                    status.to_string(),
                    total_length.to_string(),
                    completed_length.to_string(),
                    download_speed.to_string(),
                    Self::now_string(),
                    id.to_string(),
                    gid.to_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "下载进度")?;
        Ok(())
    }

    /// 持久化成功状态和最终文件信息。
    pub async fn mark_completed(
        &self,
        id: i64,
        gid: &str,
        final_path: &str,
        total_length: i64,
        completed_length: i64,
    ) -> Result<()> {
        let now = Self::now_string();
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'completed', final_path = ?, total_length = ?, \
                 completed_length = ?, completed_at = ?, updated_at = ? WHERE id = ? AND gid = ? AND status IN ('pending','active','waiting','paused')",
                vec![
                    final_path.to_string(),
                    total_length.to_string(),
                    completed_length.to_string(),
                    now.clone(),
                    now,
                    id.to_string(),
                    gid.to_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "完成状态")?;
        Ok(())
    }

    /// 持久化失败状态。
    pub async fn mark_failed(
        &self,
        id: i64,
        gid: &str,
        retry_count: i64,
        error: &str,
    ) -> Result<()> {
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'failed', retry_count = ?, error = ?, \
                 updated_at = ? WHERE id = ? AND gid = ? AND status NOT IN ('cancelled', 'succeeded')",
                vec![
                    retry_count.to_string(),
                    error.to_string(),
                    Self::now_string(),
                    id.to_string(),
                    gid.to_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "失败状态")?;
        Ok(())
    }

    /// 持久化取消状态。
    pub async fn mark_cancelled(&self, id: i64, gid: &str) -> Result<()> {
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'cancelled', updated_at = ? \
                 WHERE id = ? AND gid = ? AND status NOT IN ('succeeded', 'failed')",
                vec![Self::now_string(), id.to_string(), gid.to_string()],
            )
            .await?;
        ensure_row_updated(result, "取消状态")?;
        Ok(())
    }

    /// 持久化完整模型身份，并限制更新只作用于当前稳定任务和 GID。
    #[expect(
        clippy::too_many_arguments,
        reason = "模型身份字段必须显式逐项写入，避免把数据库边界隐藏在无约束字符串中"
    )]
    pub async fn set_identity(
        &self,
        id: i64,
        gid: &str,
        model: &str,
        source: &str,
        revision: &str,
        variant_id: &str,
        artifact_uri: &str,
        checksum: &str,
    ) -> Result<()> {
        if [model, source, revision, variant_id, artifact_uri]
            .into_iter()
            .any(|value| value.trim().is_empty())
            || !valid_sha256(checksum)
        {
            return Err(DatabaseError::Query("下载模型身份字段无效".into()));
        }
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET model = ?, source = ?, revision = ?, variant_id = ?, \
                 artifact_uri = ?, checksum = ?, updated_at = ? WHERE id = ? AND gid = ? \
                 AND (model IS NULL OR (model = ? AND source = ? AND revision = ? AND variant_id = ? AND artifact_uri = ? AND checksum = ?))",
                vec![
                    model.to_string(),
                    source.to_string(),
                    revision.to_string(),
                    variant_id.to_string(),
                    artifact_uri.to_string(),
                    checksum.to_string(),
                    Self::now_string(),
                    id.to_string(),
                    gid.to_string(), model.into(), source.into(), revision.into(), variant_id.into(), artifact_uri.into(), checksum.into(),
                ],
            )
            .await?;
        ensure_row_updated(result, "下载身份")?;
        Ok(())
    }

    /// 持久化摘要校验成功的终态。
    pub async fn mark_verified(&self, id: i64, gid: &str, actual_sha256: &str) -> Result<()> {
        if !valid_sha256(actual_sha256) {
            return Err(DatabaseError::Query("实际 SHA-256 摘要无效".into()));
        }
        let now = Self::now_string();
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'succeeded', actual_sha256 = ?, \
                 completed_at = COALESCE(completed_at, ?), updated_at = ? WHERE id = ? AND gid = ? \
                 AND status IN ('completed', 'verifying') AND checksum = ? AND final_path IS NOT NULL AND final_path <> ''",
                vec![
                    actual_sha256.to_string(),
                    now.clone(),
                    now,
                    id.to_string(),
                    gid.to_string(),
                    actual_sha256.to_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "摘要校验成功")?;
        Ok(())
    }

    /// 持久化摘要校验失败的终态。
    pub async fn mark_verification_failed(
        &self,
        id: i64,
        gid: &str,
        actual_sha256: Option<&str>,
        error: &str,
    ) -> Result<()> {
        if actual_sha256.is_some_and(|digest| !valid_sha256(digest)) || error.trim().is_empty() {
            return Err(DatabaseError::Query("摘要失败状态字段无效".into()));
        }
        let result = self
            .db
            .execute_query_with_params(
                "UPDATE sys_downloads SET status = 'failed', actual_sha256 = ?, error = ?, \
                 updated_at = ? WHERE id = ? AND gid = ? \
                 AND status IN ('completed', 'verifying')",
                vec![
                    actual_sha256.unwrap_or_default().to_string(),
                    error.to_string(),
                    Self::now_string(),
                    id.to_string(),
                    gid.to_string(),
                ],
            )
            .await?;
        ensure_row_updated(result, "摘要校验失败")?;
        Ok(())
    }

    /// 按完整模型身份查找最新下载记录。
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
        self.db
            .fetch_optional_with_params::<SysDownload>(
                "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, \
                 download_dir, filename, connections, split, retry_count, error, final_path, \
                 completed_at, created_at, updated_at, model, source, revision, variant_id, \
                 artifact_uri, checksum, actual_sha256 FROM sys_downloads \
                 WHERE model = ? AND source = ? AND revision = ? AND variant_id = ? \
                   AND artifact_uri = ? AND checksum = ? ORDER BY id DESC LIMIT 1",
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
    }

    /// 查找指定仓库修订的下载记录，最新任务在前；旧记录不补造模型身份。
    ///
    /// # Examples
    /// 目录查询传入 `org/model`、`modelscope`、`master`，再逐变体匹配 URI 和摘要。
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
        self.db.fetch_all_with_params::<SysDownload>(
            "SELECT * FROM sys_downloads WHERE model = ? AND source = ? AND revision = ? \
             AND variant_id IS NOT NULL AND artifact_uri IS NOT NULL AND checksum IS NOT NULL ORDER BY id DESC",
            vec![model.into(), source.into(), revision.into()],
        ).await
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

    /// List downloads, optionally filtered by status
    pub async fn list(&self, status: Option<&str>) -> Result<Vec<SysDownload>> {
        match status {
            Some(s) => {
                self.db
                    .fetch_all_with_params::<SysDownload>(
                        "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, download_dir, filename, connections, split, retry_count, error, final_path, completed_at, created_at, updated_at, model, source, revision, variant_id, artifact_uri, checksum, actual_sha256 \
                         FROM sys_downloads WHERE status = ? ORDER BY created_at DESC",
                        vec![s.to_string()],
                    )
                    .await
            }
            None => {
                self.db
                    .fetch_all::<SysDownload>(
                        "SELECT id, gid, url, status, uris, total_length, completed_length, download_speed, download_dir, filename, connections, split, retry_count, error, final_path, completed_at, created_at, updated_at, model, source, revision, variant_id, artifact_uri, checksum, actual_sha256 \
                         FROM sys_downloads ORDER BY created_at DESC",
                    )
                    .await
            }
        }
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
