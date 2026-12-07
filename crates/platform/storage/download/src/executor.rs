#![allow(
    clippy::disallowed_types,
    reason = "edl JSON-RPC 协议边界需要动态 JSON 值"
)]

use std::env;
#[cfg(windows)]
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio::time::{sleep, Instant};
use url::Url;

use crate::error::{executor_error, executor_message};
use crate::DownloadError;

const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
const RPC_TIMEOUT: Duration = Duration::from_secs(2);
const EDL_TIMEOUT_SECS: u64 = 36_000;
const EDL_USER_AGENT: &str = "ExquisiteDownload/0.1.0";
const EDL_EXECUTABLE_NAME: &str = if cfg!(windows) { "edl.exe" } else { "edl" };
const WORKSPACE_DEBUG_DIR: &str = env!("BURNCLOUD_EDL_DEBUG_DIR");
const WORKSPACE_RELEASE_DIR: &str = env!("BURNCLOUD_EDL_RELEASE_DIR");

struct EdlCandidateFailure {
    path: PathBuf,
    reason: String,
}

struct EdlProcessConfig {
    _directory: tempfile::TempDir,
    executable: PathBuf,
}

impl EdlProcessConfig {
    fn new() -> Result<Self, DownloadError> {
        Self::for_executable(find_edl_executable()?)
    }

    fn for_executable(executable: PathBuf) -> Result<Self, DownloadError> {
        let directory = tempfile::Builder::new()
            .prefix("burncloud-edl-")
            .tempdir()
            .map_err(|error| executor_error("创建 edl 隔离配置目录失败", error))?;
        let download_dir = env::current_exe()
            .map_err(|error| executor_error("读取应用可执行文件路径失败", error))?
            .parent()
            .ok_or_else(|| executor_message("应用可执行文件路径无效"))?
            .join("models");
        let download_dir = serde_json::to_string(&download_dir.to_string_lossy())
            .map_err(|error| executor_error("序列化 edl 下载目录失败", error))?;
        let config = format!(
            "download_dir = {download_dir}\nuser_agent = \"{EDL_USER_AGENT}\"\ntimeout_secs = {EDL_TIMEOUT_SECS}\n"
        );

        #[cfg(windows)]
        let executable = {
            let path = directory.path().join("edl.exe");
            fs::copy(&executable, &path)
                .map_err(|error| executor_error("复制 edl 执行器失败", error))?;
            write_edl_config(&directory.path().join("config.toml"), &config)?;
            path
        };

        #[cfg(not(windows))]
        {
            write_edl_config(
                &directory
                    .path()
                    .join(".config")
                    .join("edl")
                    .join("config.toml"),
                &config,
            )?;
            write_edl_config(
                &directory
                    .path()
                    .join("Library")
                    .join("Application Support")
                    .join("edl")
                    .join("config.toml"),
                &config,
            )?;
        }

        Ok(Self {
            _directory: directory,
            executable,
        })
    }

    #[cfg(not(windows))]
    fn configure_command(&self, command: &mut Command) {
        command
            .env("HOME", self._directory.path())
            .env("XDG_CONFIG_HOME", self._directory.path().join(".config"));
    }

    #[cfg(windows)]
    fn configure_command(&self, _command: &mut Command) {}
}

fn find_edl_executable() -> Result<PathBuf, DownloadError> {
    find_edl_executable_with(
        env::var_os("BURNCLOUD_EDL_PATH").map(PathBuf::from),
        resolve_edl_executable,
    )
}

fn find_edl_executable_with(
    explicit_path: Option<PathBuf>,
    resolve_automatically: impl FnOnce() -> Result<PathBuf, DownloadError>,
) -> Result<PathBuf, DownloadError> {
    let Some(path) = explicit_path else {
        return resolve_automatically();
    };

    let display_path = if path.as_os_str().is_empty() {
        "<空路径>".to_owned()
    } else {
        path.display().to_string()
    };
    validate_edl_candidate(&path).map_err(|reason| {
        executor_message(format!(
            "BURNCLOUD_EDL_PATH 指向无效的 EDL：{display_path}（{reason}）"
        ))
    })?;
    Ok(path)
}

fn resolve_edl_executable() -> Result<PathBuf, DownloadError> {
    resolve_edl_executable_with(
        env::current_exe(),
        Path::new(WORKSPACE_DEBUG_DIR),
        Path::new(WORKSPACE_RELEASE_DIR),
        env::var_os("PATH"),
    )
}

fn resolve_edl_executable_with(
    current_executable: io::Result<PathBuf>,
    debug_dir: &Path,
    release_dir: &Path,
    path: Option<OsString>,
) -> Result<PathBuf, DownloadError> {
    let mut candidates = Vec::new();
    let mut failures = Vec::new();

    match current_executable {
        Ok(executable) => match executable.parent() {
            Some(directory) => candidates.push(directory.join(EDL_EXECUTABLE_NAME)),
            None => failures.push(EdlCandidateFailure {
                path: PathBuf::from("current_exe()"),
                reason: "可执行文件路径没有父目录".to_owned(),
            }),
        },
        Err(error) => failures.push(EdlCandidateFailure {
            path: PathBuf::from("current_exe()"),
            reason: format!("读取当前进程路径失败：{error}"),
        }),
    }

    candidates.push(debug_dir.join(EDL_EXECUTABLE_NAME));
    candidates.push(release_dir.join(EDL_EXECUTABLE_NAME));

    let mut path_failure = None;
    match path {
        Some(path) => {
            let directories: Vec<_> = env::split_paths(&path).collect();
            if directories.is_empty() {
                path_failure = Some("环境变量 PATH 未包含可搜索目录".to_owned());
            } else {
                candidates.extend(
                    directories
                        .into_iter()
                        .map(|directory| directory.join(EDL_EXECUTABLE_NAME)),
                );
            }
        }
        None => path_failure = Some("环境变量 PATH 未设置".to_owned()),
    }

    for candidate in candidates {
        match validate_edl_candidate(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(reason) => failures.push(EdlCandidateFailure {
                path: candidate,
                reason,
            }),
        }
    }

    if let Some(reason) = path_failure {
        failures.push(EdlCandidateFailure {
            path: PathBuf::from("PATH"),
            reason,
        });
    }

    let details = failures
        .iter()
        .map(|failure| format!("{}：{}", failure.path.display(), failure.reason))
        .collect::<Vec<_>>()
        .join("；");
    Err(executor_message(format!(
        "未能解析 EDL 可执行文件；已检查：{details}"
    )))
}

fn validate_edl_candidate(path: &Path) -> Result<(), String> {
    let metadata = fs::metadata(path).map_err(|error| format!("读取候选文件失败：{error}"))?;
    if !metadata.is_file() {
        return Err("候选不是普通文件".to_owned());
    }

    #[cfg(windows)]
    if !path
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    {
        return Err("Windows EDL 文件必须使用 .exe 后缀".to_owned());
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        if metadata.permissions().mode() & 0o111 == 0 {
            return Err("Unix EDL 文件没有执行权限".to_owned());
        }
    }

    Ok(())
}

fn write_edl_config(path: &std::path::Path, content: &str) -> Result<(), DownloadError> {
    let parent = path
        .parent()
        .ok_or_else(|| executor_message("edl 配置文件路径无效"))?;
    fs::create_dir_all(parent).map_err(|error| executor_error("创建 edl 配置目录失败", error))?;
    fs::write(path, content).map_err(|error| executor_error("写入 edl 配置文件失败", error))
}

pub(super) struct ExecutorRuntime {
    pub(super) child: Mutex<Option<Child>>,
    pub(super) rpc_client: EdlRpcClient,
    pub(super) endpoint: Url,
    _edl_config: Option<EdlProcessConfig>,
}

impl ExecutorRuntime {
    #[cfg(test)]
    pub(super) fn new_for_test(endpoint: Url) -> Result<Self, DownloadError> {
        let rpc_client = EdlRpcClient::new(endpoint.clone())?;
        Ok(Self {
            child: Mutex::new(None),
            rpc_client,
            endpoint,
            _edl_config: None,
        })
    }

    pub(super) async fn start() -> Result<Self, DownloadError> {
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr().map(|address| address.port()))
            .map_err(|error| executor_error("分配 RPC 端口失败", error))?;
        let endpoint = Url::parse(&format!("http://127.0.0.1:{port}/jsonrpc"))
            .map_err(|error| executor_error("构造 RPC 地址失败", error))?;
        let rpc_client = EdlRpcClient::new(endpoint.clone())?;
        let edl_config = EdlProcessConfig::new()?;
        let mut command = Command::new(&edl_config.executable);
        edl_config.configure_command(&mut command);
        let child = command
            .arg("rpc")
            .arg("--listen")
            .arg(format!("127.0.0.1:{port}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| executor_error("启动 edl 子进程失败", error))?;
        let runtime = Self {
            child: Mutex::new(Some(child)),
            rpc_client,
            endpoint,
            _edl_config: Some(edl_config),
        };

        if let Err(operation) = runtime.wait_until_ready().await {
            let cleanup = runtime.shutdown().await;
            return match cleanup {
                Ok(()) => Err(operation),
                Err(cleanup) => Err(DownloadError::Compensation {
                    operation: operation.to_string(),
                    cleanup: cleanup.to_string(),
                }),
            };
        }

        tracing::info!(endpoint = %runtime.endpoint, "edl JSON-RPC 服务已就绪");
        Ok(runtime)
    }

    pub(super) async fn shutdown(&self) -> Result<(), DownloadError> {
        let rpc_result = self.rpc_client.close();
        let child_result = self.stop_child().await;

        match (rpc_result, child_result) {
            (Ok(()), Ok(())) => {
                tracing::info!(endpoint = %self.endpoint, "edl 执行器已关闭并回收");
                Ok(())
            }
            (Err(rpc_error), Ok(())) => Err(rpc_error),
            (Ok(()), Err(child_error)) => Err(child_error),
            (Err(rpc_error), Err(child_error)) => {
                tracing::error!(
                    rpc_error = ?rpc_error,
                    child_error = ?child_error,
                    "关闭 edl RPC 与子进程均失败"
                );
                Err(executor_message(format!(
                    "关闭 JSON-RPC 失败：{rpc_error}；终止 edl 子进程失败：{child_error}"
                )))
            }
        }
    }

    pub(super) async fn is_child_running(&self) -> Result<bool, DownloadError> {
        let mut child = self.child.lock().await;
        let Some(process) = child.as_mut() else {
            return Ok(false);
        };
        let status = process
            .try_wait()
            .map_err(|error| executor_error("读取 edl 子进程状态失败", error))?;
        if let Some(status) = status {
            // try_wait 已回收退出状态，移除句柄以保持后续查询幂等。
            child.take();
            tracing::info!(status = %status, "edl 子进程已退出并回收");
            Ok(false)
        } else {
            Ok(true)
        }
    }

    pub(super) fn terminate_now(&self) {
        if let Err(error) = self.rpc_client.close() {
            tracing::error!(error = ?error, "Drop 兜底关闭 edl JSON-RPC 失败");
        }

        self.terminate_child_now();
    }

    fn terminate_child_now(&self) {
        match self.child.try_lock() {
            Ok(mut child) => {
                if let Some(child) = child.as_mut() {
                    terminate_child_process(child);
                }
            }
            Err(_) => tracing::error!("Drop 兜底无法取得 edl 子进程句柄"),
        }
    }

    async fn wait_until_ready(&self) -> Result<(), DownloadError> {
        let deadline = Instant::now() + STARTUP_TIMEOUT;

        loop {
            {
                let mut child = self.child.lock().await;
                let Some(child) = child.as_mut() else {
                    return Err(executor_message("edl 子进程在服务就绪前已关闭"));
                };
                match child.try_wait() {
                    Ok(Some(status)) => {
                        return Err(executor_message(format!(
                            "edl 子进程在服务就绪前退出：{status}"
                        )));
                    }
                    Ok(None) => {}
                    Err(error) => {
                        return Err(executor_error("读取 edl 子进程状态失败", error));
                    }
                }
            }

            match self.rpc_client.get_global_stat().await {
                Ok(_) => return Ok(()),
                Err(error) => {
                    if Instant::now() >= deadline {
                        return Err(executor_error("等待 edl JSON-RPC 服务就绪超时", error));
                    }
                    sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }

    async fn stop_child(&self) -> Result<(), DownloadError> {
        let mut child = self.child.lock().await;
        let Some(process) = child.as_mut() else {
            return Ok(());
        };
        let status = process
            .try_wait()
            .map_err(|error| executor_error("读取 edl 子进程状态失败", error))?;
        if let Some(status) = status {
            child.take();
            tracing::info!(status = %status, "edl 子进程已退出并回收");
            return Ok(());
        }

        process
            .start_kill()
            .map_err(|error| executor_error("终止 edl 子进程失败", error))?;
        process
            .wait()
            .await
            .map_err(|error| executor_error("回收 edl 子进程失败", error))?;
        child.take();
        Ok(())
    }
}

fn terminate_child_process(child: &mut Child) {
    match child.try_wait() {
        Ok(Some(_)) => {}
        Ok(None) => {
            if let Err(error) = child.start_kill() {
                tracing::error!(error = ?error, "Drop 兜底终止 edl 子进程失败");
            }
        }
        Err(error) => {
            tracing::error!(error = ?error, "Drop 兜底检查 edl 子进程状态失败");
        }
    }
}

#[cfg(test)]
#[path = "../tests/support/executor_runtime.rs"]
mod executor_runtime_tests;

#[cfg(test)]
#[path = "../tests/support/executor_paths.rs"]
mod executor_path_tests;

pub(super) struct EdlRpcClient {
    client: StdMutex<Option<reqwest::Client>>,
    endpoint: Url,
    request_id: AtomicU64,
}

impl EdlRpcClient {
    fn new(endpoint: Url) -> Result<Self, DownloadError> {
        let client = reqwest::Client::builder()
            .timeout(RPC_TIMEOUT)
            .build()
            .map_err(|error| executor_error("创建 RPC 客户端失败", error))?;
        Ok(Self {
            client: StdMutex::new(Some(client)),
            endpoint,
            request_id: AtomicU64::new(1),
        })
    }

    pub(super) async fn get_global_stat(&self) -> Result<Value, DownloadError> {
        let result = self.call("getGlobalStat").await?;
        if !result.is_object() {
            return Err(executor_message("edl getGlobalStat 返回了无效结果"));
        }
        Ok(result)
    }

    pub(super) async fn add_uri(&self, url: &str, output: &str) -> Result<String, DownloadError> {
        let result = self
            .call_with_params("addUri", json!({ "url": url, "out": output }))
            .await?;
        result
            .as_str()
            .filter(|task_id| !task_id.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| executor_message("edl addUri 未返回有效任务 ID"))
    }

    pub(super) async fn task_status(&self, task_id: &str) -> Result<Value, DownloadError> {
        let result = self
            .call_with_params("tellStatus", json!([task_id]))
            .await?;
        if !result.is_object() {
            return Err(executor_message("edl tellStatus 返回了无效任务"));
        }
        Ok(result)
    }

    pub(super) async fn remove_task(&self, task_id: &str) -> Result<(), DownloadError> {
        self.call_with_params("remove", json!([task_id])).await?;
        Ok(())
    }

    async fn call(&self, method: &str) -> Result<Value, DownloadError> {
        self.call_with_params(method, json!([])).await
    }

    async fn call_with_params(&self, method: &str, params: Value) -> Result<Value, DownloadError> {
        let client = self
            .client
            .lock()
            .map_err(|_| executor_message("RPC 客户端锁已损坏"))?
            .as_ref()
            .cloned()
            .ok_or_else(|| executor_message("RPC 客户端已关闭"))?;
        let id = self.request_id.fetch_add(1, Ordering::Relaxed);
        let response = client
            .post(self.endpoint.clone())
            .json(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": method,
                "params": params,
            }))
            .send()
            .await
            .map_err(|error| executor_error("调用 edl RPC 失败", error))?
            .error_for_status()
            .map_err(|error| executor_error("edl RPC HTTP 错误", error))?;
        let response: Value = response
            .json()
            .await
            .map_err(|error| executor_error("解析 edl RPC 响应失败", error))?;

        if response.get("id") != Some(&json!(id)) {
            return Err(executor_message("edl RPC 响应编号与请求不匹配"));
        }
        if let Some(error) = response.get("error") {
            return Err(executor_message(format!(
                "edl RPC 返回错误：{}",
                error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("未知错误")
            )));
        }
        response
            .get("result")
            .cloned()
            .ok_or_else(|| executor_message("edl RPC 响应缺少 result"))
    }

    fn close(&self) -> Result<(), DownloadError> {
        let mut client = self
            .client
            .lock()
            .map_err(|_| executor_message("RPC 客户端锁已损坏"))?;
        drop(client.take());
        Ok(())
    }
}
