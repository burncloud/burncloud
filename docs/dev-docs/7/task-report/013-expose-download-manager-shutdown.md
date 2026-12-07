# 013 暴露下载管理器关闭与子进程状态查询

## 修改的信息

- 将 `DownloadManager::shutdown(&mut self)` 暴露为跨 crate API，重复关闭安全，并保留失败后仍需重试的子进程句柄。
- 新增 `DownloadManager::is_executor_running(&self)` 与内部子进程状态读取；进程退出后回收句柄，已回收时返回 `false`，状态读取错误向调用方传播。
- 为两个 API 添加中文 rustdoc 示例、README 说明和独立运行期测试；补充跨 crate 可见性测试。
- 在 edl JSON-RPC 实现和响应测试夹具标注动态 JSON lint 例外；二者是协议边界。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/operations.rs`：`DownloadManager::shutdown` 与 `is_executor_running` 文档及方法；注册生命周期测试模块。
- `crates/platform/storage/download/src/executor.rs`：新增 `ExecutorRuntime::is_child_running`；调整 `stop_child`，终止和回收成功后才移除句柄；标注 JSON-RPC 协议边界 lint 例外。
- `crates/platform/storage/download/tests/support/manager_shutdown.rs`：覆盖公开关闭的重复调用，以及子进程运行、退出、回收后的状态查询。
- `crates/platform/storage/download/tests/public_surface.rs`：分别验证两个方法可跨 crate 访问。
- `crates/platform/storage/download/tests/support/monitor_helpers.rs`：标注 JSON-RPC 测试夹具的动态 JSON lint 例外。
- `crates/platform/storage/download/README.md`：新增管理器生命周期说明与示例。

## 检查结果

- 验收：关闭可重复调用；公开状态查询对运行中、退出后和已回收句柄分别返回正确结果。
- 验收：终止或等待失败时，代码在成功后才从 `Option<Child>` 移除句柄；状态读取错误转换为 `DownloadError::Executor`。
- 测试：`cargo test -p burncloud-download` 为 51 passed、1 ignored，2 个错误来源测试、3 个公有接口测试和 29 个文档测试通过。
- Clippy：`cargo clippy -p burncloud-download --all-targets` 通过。
- 格式：`cargo fmt --all` 通过。
- workspace Clippy 与 workspace 测试未通过编译：`crates/interfaces/server` 的两个 `start_download` 调用缺少第三个参数，另有旧测试引用 `DownloadError::Aria2`。该目录不在本任务登记的可写工作区中。
- 日志检查：进程退出并回收时记录状态；关闭失败沿用包含错误链的结构化日志。新增日志不含敏感信息。
