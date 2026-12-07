# 006 实现下载管理器生命周期

## 修改的信息

- 新增 `ExecutorRuntime`，通过 `edl rpc --listen 127.0.0.1:<port>` 启动本地服务，以 `getGlobalStat` 确认服务就绪；启动失败时关闭 RPC 客户端并终止、回收子进程，清理失败时返回补偿错误。
- 将管理器运行期任务表改为稳定数据库 ID 索引，并保存执行器运行期 ID、任务状态和等待者。
- 管理器启动不再扫描或恢复数据库中的未完成任务。正常关闭先取消并等待监控循环，再关闭 RPC 客户端并终止、回收 edl；重复关闭幂等。`Drop` 只发出同步终止兜底。
- 新增 RPC 握手、幂等关闭和子进程回收测试。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/executor.rs`：执行器启动、JSON-RPC 客户端、服务就绪检查、异步清理与同步终止兜底。
- `crates/platform/storage/download/src/manager.rs`：`TaskRuntimeState`、`DownloadManager` 生命周期字段及同步 `Drop` 兜底。
- `crates/platform/storage/download/src/operations.rs`：`new`、`with_database`、`with_store` 与私有 `shutdown`。
- `crates/platform/storage/download/src/monitor.rs`：edl 生命周期健康监控循环。
- `crates/platform/storage/download/src/error.rs`：执行器错误与错误源保留。
- `crates/platform/storage/download/src/lib.rs`：注册执行器模块。
- `crates/platform/storage/download/tests/support/executor_runtime.rs`：RPC 客户端和子进程回收测试。

## 检查结果

- 生命周期顺序：启动路径先完成 RPC 就绪探测再启动监控；关闭路径先取消并等待监控，再关闭 RPC，最后终止并等待子进程退出。
- 历史任务恢复：`with_store` 不再调用 `restore_incomplete`，初始运行期任务表为空。
- 重复关闭：RPC 客户端关闭与子进程停止均可重复调用。
- `cargo fmt --all`：通过。
- `cargo fmt --all -- --check`：通过。
- `cargo clippy -p burncloud-download --all-targets` 与 `cargo test -p burncloud-download`：因迁移中尚未替换的旧 aria2 操作、监控实现和测试辅助代码无法编译；相关剩余引用及旧数据库调用由后续任务处理，当前环境未能执行新增生命周期测试。
- 本机 PATH 中没有 `edl` 可执行文件，未进行真实子进程启动验证；RPC 行为按上游 `exquisite-download` 0.1.4 源码实现，并由 mock RPC 测试覆盖。
- 日志检查：记录服务就绪 / 关闭、监控退出及错误上下文；日志仅含本地 RPC 地址和错误，不记录下载 URL 或凭据。
