#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    reason = "测试断言允许直接失败，生产代码仍通过 Result 返回错误"
)]

use std::error::Error;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use tokio::process::{Child, Command};
use url::Url;

const TEST_CHILD_ENV: &str = "BURNCLOUD_DOWNLOAD_MANAGER_TEST_CHILD";

type TestResult<T> = Result<T, Box<dyn Error>>;

fn spawn_test_child(test_name: &str) -> TestResult<Child> {
    let executable = std::env::current_exe()?;
    Ok(Command::new(executable)
        .arg("--exact")
        .arg(test_name)
        .env(TEST_CHILD_ENV, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?)
}

async fn manager_with_child(directory: &Path, child: Child) -> TestResult<super::DownloadManager> {
    let database = burncloud_database::create_database_with_url(&burncloud_database::sqlite_url(
        &directory
            .join("manager-shutdown.sqlite")
            .to_string_lossy()
            .replace('\\', "/"),
        cfg!(windows),
        true,
    ))
    .await?;
    let downloads = burncloud_database_sys::DownloadDB::new_with_db(database).await?;
    let endpoint = Url::parse("http://127.0.0.1:1/jsonrpc")?;
    let executor = crate::executor::ExecutorRuntime::new_for_test(endpoint)?;
    *executor.child.lock().await = Some(child);

    Ok(super::DownloadManager {
        executor: Arc::new(executor),
        db: Arc::new(downloads),
        task_states: Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
        start_lock: tokio::sync::Mutex::new(()),
        task_lock: Arc::new(tokio::sync::Mutex::new(())),
        cancellation: Default::default(),
        monitor: None,
    })
}

#[tokio::test]
async fn public_shutdown_is_idempotent() -> TestResult<()> {
    if std::env::var_os(TEST_CHILD_ENV).is_some() {
        std::future::pending::<()>().await;
        return Ok(());
    }

    let temp = tempfile::tempdir()?;
    let child =
        spawn_test_child("operations::manager_shutdown_tests::public_shutdown_is_idempotent")?;
    let mut manager = manager_with_child(temp.path(), child).await?;

    assert!(manager.is_executor_running().await?);
    manager.shutdown().await?;
    manager.shutdown().await?;
    assert!(!manager.is_executor_running().await?);
    Ok(())
}

#[tokio::test]
async fn public_executor_status_tracks_running_exited_and_reaped_states() -> TestResult<()> {
    if std::env::var_os(TEST_CHILD_ENV).is_some() {
        std::future::pending::<()>().await;
        return Ok(());
    }

    let temp = tempfile::tempdir()?;
    let child = spawn_test_child(
        "operations::manager_shutdown_tests::public_executor_status_tracks_running_exited_and_reaped_states",
    )?;
    let manager = manager_with_child(temp.path(), child).await?;

    assert!(manager.is_executor_running().await?);
    {
        let mut child = manager.executor.child.lock().await;
        let process = child
            .as_mut()
            .ok_or_else(|| std::io::Error::other("edl 测试子进程句柄不存在"))?;
        process.start_kill()?;
        process.wait().await?;
    }
    assert!(!manager.is_executor_running().await?);
    assert!(!manager.is_executor_running().await?);
    Ok(())
}
