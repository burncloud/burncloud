#![allow(
    clippy::disallowed_types,
    reason = "edl JSON-RPC 协议边界需要动态 JSON 值"
)]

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

pub(super) struct ExecutorRuntime {
    pub(super) child: Mutex<Option<Child>>,
    pub(super) rpc_client: EdlRpcClient,
    pub(super) endpoint: Url,
}

impl ExecutorRuntime {
    #[cfg(test)]
    pub(super) fn new_for_test(endpoint: Url) -> Result<Self, DownloadError> {
        let rpc_client = EdlRpcClient::new(endpoint.clone())?;
        Ok(Self {
            child: Mutex::new(None),
            rpc_client,
            endpoint,
        })
    }

    pub(super) async fn start() -> Result<Self, DownloadError> {
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr().map(|address| address.port()))
            .map_err(|error| executor_error("分配 RPC 端口失败", error))?;
        let endpoint = Url::parse(&format!("http://127.0.0.1:{port}/jsonrpc"))
            .map_err(|error| executor_error("构造 RPC 地址失败", error))?;
        let rpc_client = EdlRpcClient::new(endpoint.clone())?;
        let child = Command::new("edl")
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

        match self.child.try_lock() {
            Ok(mut child) => {
                let Some(child) = child.as_mut() else {
                    return;
                };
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

#[cfg(test)]
#[path = "../tests/support/executor_runtime.rs"]
mod executor_runtime_tests;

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
