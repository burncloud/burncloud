use super::EdlRpcClient;
use mockito::Matcher;
use serde_json::json;
use std::error::Error;
use std::fs;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::sleep;
use url::Url;

#[test]
#[allow(
    clippy::panic_in_result_fn,
    reason = "测试断言用于验证 edl 配置路径与内容"
)]
fn edl_process_config_uses_user_agent_and_project_timeout_in_platform_config_locations(
) -> Result<(), Box<dyn Error>> {
    let source_dir = tempfile::tempdir()?;
    let source = source_dir
        .path()
        .join(if cfg!(windows) { "edl.exe" } else { "edl" });
    fs::write(&source, b"edl fixture")?;

    let config = super::EdlProcessConfig::for_executable(source.clone())?;
    let download_dir = std::env::current_exe()?
        .parent()
        .ok_or("test executable path should have a parent")?
        .join("models");
    let download_dir = serde_json::to_string(&download_dir.to_string_lossy())?;
    let expected_config = format!(
        "download_dir = {download_dir}\nuser_agent = \"{}\"\ntimeout_secs = {}\n",
        super::EDL_USER_AGENT,
        super::EDL_TIMEOUT_SECS
    );

    #[cfg(windows)]
    {
        assert_ne!(config.executable, source);
        assert_eq!(fs::read(&config.executable)?, b"edl fixture");
        assert_eq!(
            fs::read_to_string(config._directory.path().join("config.toml"))?,
            expected_config
        );
    }

    #[cfg(not(windows))]
    {
        assert_eq!(config.executable, source);
        assert_eq!(
            fs::read_to_string(config._directory.path().join(".config/edl/config.toml"))?,
            expected_config
        );
        assert_eq!(
            fs::read_to_string(
                config
                    ._directory
                    .path()
                    .join("Library/Application Support/edl/config.toml")
            )?,
            expected_config
        );
    }

    Ok(())
}

#[tokio::test]
async fn checks_edl_readiness_and_closes_rpc_client_idempotently() {
    let mut server = mockito::Server::new_async().await;
    let mock = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "getGlobalStat",
            "params": [],
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"jsonrpc":"2.0","id":1,"result":{"active":0}}"#)
        .expect(1)
        .create_async()
        .await;
    let Ok(endpoint) = Url::parse(&format!("{}/jsonrpc", server.url())) else {
        panic!("mock RPC URL should be valid");
    };
    let client = match EdlRpcClient::new(endpoint) {
        Ok(client) => client,
        Err(error) => panic!("mock RPC client should initialize: {error}"),
    };

    let result = client.get_global_stat().await;
    assert_eq!(
        result
            .as_ref()
            .ok()
            .and_then(|value| value["active"].as_u64()),
        Some(0)
    );
    assert!(client.close().is_ok());
    assert!(client.close().is_ok());
    assert!(client.get_global_stat().await.is_err());
    mock.assert_async().await;
}

#[tokio::test]
async fn submits_absolute_output_path_and_reads_stable_executor_id() {
    let mut server = mockito::Server::new_async().await;
    let mock = server
        .mock("POST", "/jsonrpc")
        .match_body(Matcher::Json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "addUri",
            "params": {
                "url": "https://example.invalid/model.gguf?token=hidden",
                "out": "/models/model.gguf",
            },
        })))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"jsonrpc":"2.0","id":1,"result":"edl-task-1"}"#)
        .expect(1)
        .create_async()
        .await;
    let Ok(endpoint) = Url::parse(&format!("{}/jsonrpc", server.url())) else {
        panic!("mock RPC URL should be valid");
    };
    let client = match EdlRpcClient::new(endpoint) {
        Ok(client) => client,
        Err(error) => panic!("mock RPC client should initialize: {error}"),
    };

    let task_id = match client
        .add_uri(
            "https://example.invalid/model.gguf?token=hidden",
            "/models/model.gguf",
        )
        .await
    {
        Ok(task_id) => task_id,
        Err(error) => panic!("edl addUri should return a task ID: {error}"),
    };
    assert_eq!(task_id, "edl-task-1");
    mock.assert_async().await;
}

#[tokio::test]
async fn reaps_edl_child_and_allows_repeated_shutdown() {
    if std::env::var_os("BURNCLOUD_EXECUTOR_TEST_CHILD").is_some() {
        std::future::pending::<()>().await;
        return;
    }

    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => panic!("test executable path should be available: {error}"),
    };
    let mut child = match Command::new(executable)
        .arg("--exact")
        .arg("executor::executor_runtime_tests::reaps_edl_child_and_allows_repeated_shutdown")
        .env("BURNCLOUD_EXECUTOR_TEST_CHILD", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => panic!("test child process should start: {error}"),
    };
    sleep(Duration::from_millis(100)).await;
    assert!(matches!(child.try_wait(), Ok(None)));

    let Ok(endpoint) = Url::parse("http://127.0.0.1:1/jsonrpc") else {
        panic!("static RPC URL should be valid");
    };
    let rpc_client = match EdlRpcClient::new(endpoint.clone()) {
        Ok(client) => client,
        Err(error) => panic!("RPC client should initialize: {error}"),
    };
    let runtime = super::ExecutorRuntime {
        child: tokio::sync::Mutex::new(Some(child)),
        rpc_client,
        endpoint,
        _edl_config: None,
    };

    assert!(runtime.shutdown().await.is_ok());
    assert!(runtime.shutdown().await.is_ok());
}
