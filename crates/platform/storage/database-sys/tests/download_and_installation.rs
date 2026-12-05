#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    reason = "Test-only file: the assertions are the test, and clippy.toml's allow-panic-in-tests does not recognise #[tokio::test]"
)]
//! 安装回执、设置项与数据库错误传播集成测试。
//!
//! 下载数据库门面和 task_id 生命周期由 `download_facade`、`download_queries`、`download_state` 分层覆盖。

use burncloud_database::sqlite_url;
use burncloud_database_sys::{InstallerDB, SettingDatabase, SysInstallation};

/// 使用真实迁移创建临时数据库，并在守卫释放时删除文件。
///
/// 使用数据库 crate 提供的 URL 构造函数，避免 Windows 路径被 SQLite 拒绝。
struct TempDb {
    path: std::path::PathBuf,
}

impl TempDb {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "bc_sysdb_{}_{}_{}.sqlite",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("the clock is after the epoch")
                .as_nanos()
        ));
        std::fs::remove_file(&path).ok();
        Self { path }
    }

    fn url(&self) -> String {
        sqlite_url(
            &self.path.to_string_lossy().replace('\\', "/"),
            cfg!(windows),
            true,
        )
    }

    /// 基于新数据库创建安装记录门面。
    async fn installations(&self) -> Result<InstallerDB, Box<dyn std::error::Error>> {
        let db = burncloud_database::create_database_with_url(&self.url()).await?;
        Ok(InstallerDB::new_with_db(db).await?)
    }

    /// 基于新数据库创建设置项门面。
    async fn settings(&self) -> Result<SettingDatabase, Box<dyn std::error::Error>> {
        let db = burncloud_database::create_database_with_url(&self.url()).await?;
        Ok(SettingDatabase::new_with_db(db).await?)
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm"] {
            let mut candidate = self.path.clone().into_os_string();
            candidate.push(suffix);
            let candidate = std::path::PathBuf::from(candidate);
            if candidate.exists() {
                std::fs::remove_file(&candidate).ok();
            }
        }
    }
}

// -------------------------------------------------------------------------------------------
// installations: the receipt
// -------------------------------------------------------------------------------------------

/// 构造仅包含测试所需字段的安装记录。
fn installation(id: &str) -> SysInstallation {
    SysInstallation {
        software_id: id.to_string(),
        name: format!("software {id}"),
        version: Some("1.0.0".to_string()),
        status: "installing".to_string(),
        install_dir: Some("/opt/test".to_string()),
        install_method: Some("script".to_string()),
        installed_at: None,
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        error_message: None,
    }
}

#[tokio::test]
async fn an_installation_receipt_moves_through_its_states() -> Result<(), Box<dyn std::error::Error>>
{
    // "安装记录状态更新". The three helpers are the documented way through the lifecycle, and each must leave the
    // fields the next stage reads in a sensible state -- in particular `installed_at`, which only a successful
    // install should set.
    let temp = TempDb::new("inst_states");
    let installations = temp.installations().await?;

    installations.mark_installing("app", "Test App").await?;
    let installing = installations
        .get("app")
        .await?
        .expect("the record exists after mark_installing");
    println!(
        "installing: status={} installed_at={:?}",
        installing.status, installing.installed_at
    );
    assert_eq!(installing.status, "installing");
    assert_eq!(installing.name, "Test App");
    // **`installed_at` comes back as `Some("")`, not `None`.** `mark_installing` sets the field to `None`, and
    // the column is a nullable `DATETIME`, so the obvious expectation is `None`. It is not: `upsert` binds
    // `record.installed_at.clone().unwrap_or_default()`, so a `None` becomes an **empty string** and the column
    // holds `''` rather than SQL `NULL`.
    //
    // The consequence is not cosmetic, and it is why this is asserted rather than noted:
    // `ON CONFLICT ... installed_at = COALESCE(excluded.installed_at, sys_installations.installed_at)` was
    // written to **keep** an existing installation time when a later upsert does not carry one. Because the
    // excluded value is `''` and not `NULL`, `COALESCE` returns `''` rather than falling through, so the
    // intended preservation does not happen -- the write wins with an empty string.
    //
    // Recorded, not fixed: binding a real `NULL` needs a parameter API that can carry an `Option`, and this
    // store binds `Vec<String>`. Changing that is a change to the binding layer, not to this function.
    assert_eq!(
        installing.installed_at.as_deref(),
        Some(""),
        "a `None` timestamp is stored as an empty string, so a caller testing `is_some()` sees a value"
    );
    assert!(
        installing.install_dir.as_deref().unwrap_or("").is_empty(),
        "and the other optional text columns behave the same way"
    );

    installations
        .mark_failed("app", "the download was corrupt")
        .await?;
    let failed = installations
        .get("app")
        .await?
        .expect("the record survives a failure");
    println!(
        "failed: status={} error={:?}",
        failed.status, failed.error_message
    );
    assert_eq!(failed.status, "failed");
    assert_eq!(
        failed.error_message.as_deref(),
        Some("the download was corrupt"),
        "the failure reason must be recorded, or a retry has nothing to report"
    );
    // The same empty-string-instead-of-NULL pattern as above: a failed install still reports `Some("")` for its
    // timestamp rather than `None`, so "was it installed?" cannot be answered with `is_some()`.
    assert_eq!(
        failed.installed_at.as_deref(),
        Some(""),
        "a failure is not an installation, but the timestamp field is an empty string rather than absent"
    );

    // A retry succeeds, and the error from the previous attempt must not linger.
    installations
        .mark_installed(
            "app",
            "Test App",
            Some("2.0.0"),
            Some("/opt/app"),
            Some("script"),
        )
        .await?;
    let installed = installations.get("app").await?.expect("the record exists");
    println!(
        "installed: status={} version={:?} installed_at={:?} error={:?}",
        installed.status, installed.version, installed.installed_at, installed.error_message
    );
    assert_eq!(installed.status, "installed");
    assert_eq!(installed.version.as_deref(), Some("2.0.0"));
    assert!(
        installed.installed_at.is_some(),
        "a successful install records when it happened"
    );
    assert_eq!(installed.install_dir.as_deref(), Some("/opt/app"));

    // The status filter is a separate axis, and the record now appears under its new status.
    let listed = installations.list(Some("installed")).await?;
    assert!(
        listed.iter().any(|r| r.software_id == "app"),
        "the record is listed under its current status"
    );
    assert!(
        installations
            .list(Some("failed"))
            .await?
            .iter()
            .all(|r| r.software_id != "app"),
        "and not under the one it left"
    );

    Ok(())
}

#[tokio::test]
async fn an_upsert_replaces_the_receipt_for_the_same_software_and_adds_another(
) -> Result<(), Box<dyn std::error::Error>> {
    // `upsert` is keyed on `software_id`, so the same id replaces and a different id adds. The row count is the
    // assertion that distinguishes the two, and it is what a wrong key would break.
    let temp = TempDb::new("inst_upsert");
    let installations = temp.installations().await?;

    installations.upsert(&installation("one")).await?;
    installations.upsert(&installation("one")).await?;
    let after_two_same = installations.list(None).await?;
    println!(
        "after two upserts of `one`: {} row(s)",
        after_two_same.len()
    );
    assert_eq!(
        after_two_same.len(),
        1,
        "the same id replaces rather than duplicating"
    );

    installations.upsert(&installation("two")).await?;
    let after_other = installations.list(None).await?;
    assert_eq!(after_other.len(), 2, "a different id adds");

    // An update through `upsert` really changes the stored row rather than leaving the old values.
    let mut changed = installation("one");
    changed.name = "renamed".to_string();
    changed.version = Some("9.9.9".to_string());
    installations.upsert(&changed).await?;

    let one = installations.get("one").await?.expect("still there");
    assert_eq!(one.name, "renamed");
    assert_eq!(one.version.as_deref(), Some("9.9.9"));

    // `update_status` with an error message is the other way to record a failure, and it must store the message.
    installations
        .update_status("two", "failed", Some("disk full"))
        .await?;
    let two = installations.get("two").await?.expect("still there");
    assert_eq!(two.status, "failed");
    assert_eq!(two.error_message.as_deref(), Some("disk full"));

    // Deleting one leaves the other, so the key is not shared.
    installations.delete("one").await?;
    assert!(installations.get("one").await?.is_none());
    assert!(installations.get("two").await?.is_some());

    Ok(())
}

#[tokio::test]
async fn installations_survive_a_reopen_so_a_restart_can_read_them(
) -> Result<(), Box<dyn std::error::Error>> {
    // The point of a receipt: a record written before a restart must be readable after one. Two handles on the
    // same file, in sequence, with the first closed in between -- the shape a restart has.
    let temp = TempDb::new("inst_restart");

    {
        let installations = temp.installations().await?;
        installations
            .mark_installed(
                "persisted",
                "Persisted",
                Some("3.1.4"),
                Some("/opt/persisted"),
                Some("npm"),
            )
            .await?;
        // The handle is dropped here, which closes the pool.
    }

    let reopened = temp.installations().await?;
    let row = reopened
        .get("persisted")
        .await?
        .expect("a record written before the reopen is readable after it");
    println!(
        "after reopen: status={} version={:?} method={:?}",
        row.status, row.version, row.install_method
    );
    assert_eq!(row.status, "installed");
    assert_eq!(row.version.as_deref(), Some("3.1.4"));
    assert_eq!(row.install_method.as_deref(), Some("npm"));
    assert!(row.installed_at.is_some(), "the timestamp survives too");

    Ok(())
}

// -------------------------------------------------------------------------------------------
// settings: upsert, delete and the error path
// -------------------------------------------------------------------------------------------

#[tokio::test]
async fn settings_upsert_replaces_and_delete_removes() -> Result<(), Box<dyn std::error::Error>> {
    // `setting_database_tests.rs` already covers get/set/delete/list in eleven tests, so this adds only the
    // structure-level property the plan names: an upsert is a **replace**, and the row count says so.
    let temp = TempDb::new("set_upsert");
    let settings = temp.settings().await?;

    settings.set("k", "first").await?;
    settings.set("k", "second").await?;
    let rows = settings.list_all().await?;
    println!("after two sets of one key: {} row(s)", rows.len());
    assert_eq!(
        rows.len(),
        1,
        "the same key replaces rather than accumulating"
    );
    assert_eq!(settings.get("k").await?.as_deref(), Some("second"));

    // A distinct key adds.
    settings.set("other", "value").await?;
    assert_eq!(settings.list_all().await?.len(), 2);

    // Deleting a key that is not there is not an error, and does not change the count.
    settings.delete("absent").await?;
    assert_eq!(
        settings.list_all().await?.len(),
        2,
        "deleting nothing removes nothing"
    );
    settings.delete("k").await?;
    assert_eq!(settings.list_all().await?.len(), 1);
    assert_eq!(settings.get("k").await?, None, "and the key is gone");

    Ok(())
}

#[tokio::test]
async fn a_failing_query_is_an_error_for_installation_and_settings_stores(
) -> Result<(), Box<dyn std::error::Error>> {
    // 表被删除后，安装和设置查询都必须传播数据库错误，不能伪装成记录不存在。
    // 通过删除数据表制造查询失败，保留原连接以观察错误传播。
    let temp = TempDb::new("errors");

    let installations = temp.installations().await?;
    let settings = temp.settings().await?;

    installations.mark_installing("s", "S").await?;
    settings.set("k", "v").await?;

    // 通过独立连接删除数据表，保留门面连接以验证错误传播。
    let observer = burncloud_database::create_database_with_url(&temp.url()).await?;
    for table in ["sys_installations", "sys_settings"] {
        observer
            .execute_query(&format!("DROP TABLE {table}"))
            .await?;
    }
    observer.close().await?;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    // 安装记录查询错误不得被误读为“尚未安装”。
    let receipt = installations.get("s").await;
    match &receipt {
        Ok(Some(_)) => panic!("a broken lookup returned a receipt"),
        // `Ok(None)` is the wrong answer and the dangerous one: it means "never installed", so a caller would
        // reinstall or overwrite.
        Ok(None) => panic!("a broken lookup returned Ok(None), which reads as \"not installed\""),
        Err(e) => println!("installation get -> {e}"),
    }
    assert!(receipt.is_err());
    assert!(installations.list(None).await.is_err());
    assert!(installations
        .mark_installed("s", "S", None, None, None)
        .await
        .is_err());

    // 设置项查询错误不得被误读为“未配置”。
    let got = settings.get("k").await;
    match &got {
        Ok(Some(v)) => panic!("a broken lookup returned {v:?}"),
        Ok(None) => panic!("a broken lookup returned Ok(None), which reads as \"not configured\""),
        Err(e) => println!("setting get -> {e}"),
    }
    assert!(got.is_err());
    assert!(settings.list_all().await.is_err());

    Ok(())
}
