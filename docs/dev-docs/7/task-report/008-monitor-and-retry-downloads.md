# 008 实现下载监控与重试

## 修改的信息

- 将下载监控切换为查询 `edl` JSON-RPC 任务状态，并按稳定 `task_id` 更新统一任务状态、进度及速度。
- 增加最多一次的运行期重试：检查来源、目标目录、范围支持、ETag、连续分片偏移和分片文件实际长度；检查点无效时清理旧执行器任务并从头提交。重试只更新内存中的执行器任务 ID，稳定 `task_id` 保持不变。
- 完成与失败统一交给结算流程处理；监控在持久化前检查运行期映射和终态，迟到轮询不能覆盖已取消或其他终态任务。
- 监控记录状态变化、进度、重试与失败上下文；重试错误链中的 URL 整段脱敏，避免记录签名查询参数。目录不匹配的检查点现被拒绝。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/executor.rs`：`EdlRpcClient::task_status`，封装 `tellStatus` 查询。
- `crates/platform/storage/download/src/monitor.rs`：`monitor_loop`、`monitor_task`、进度持久化、`retry_task`、检查点校验及执行器状态解析。
- `crates/platform/storage/download/src/manager.rs`：共享任务锁及运行期进度采样时间。
- `crates/platform/storage/download/src/operations.rs`：启动监控循环、初始化运行期进度采样时间，并复用统一结算函数。
- `crates/platform/storage/download/tests/support/monitor_helpers.rs`：状态解析、重试规则、检查点目录与文件长度、稳定任务 ID 映射及迟到完成轮询测试。
- `crates/platform/storage/download/tests/support/manager_state.rs`、`model_artifact_reuse.rs`、`task_lifecycle.rs`：适配运行期状态和共享任务锁字段。

## 检查结果

- 监控响应解析为 `Pending`、`Downloading`、`Paused`、`Completed` 或 `Error`；未知状态和非法字节数返回记录错误。
- 重试保留数据库稳定 `task_id`，只替换运行期执行器 ID；重试失败进入统一失败结算。
- 检查点必须匹配来源、最终路径和下载目录，并满足来源支持范围请求、ETag 有效、分片连续、偏移合法且临时文件长度一致。无效检查点不续传。
- 迟到轮询在状态持久化和结算前检查当前执行器映射与终态；已取消或已移除的任务不会被完成轮询覆盖。
- 日志使用 `tracing` 记录任务 ID、状态、重试次数及错误链；重试失败日志会将错误文本中的 HTTP(S) URL 替换为脱敏标记，不记录下载 URL 或签名查询参数。
- `cargo fmt -p burncloud-download`、`cargo fmt -p burncloud-download -- --check`、`git diff --check`：通过。
- `cargo clippy -p burncloud-download --all-targets`、`cargo test -p burncloud-download --lib`：未能完成编译。错误集中在 `operations.rs::restore_incomplete` 对旧 `burncloud_download_aria2`、`gid`、`uris` 及旧运行期字段的引用，属于执行顺序第 011 项清理范围；008 测试代码自身的类型错误已修复。

## 追加符合性修复

- 新增 `DownloadDB::update_task_retry_count`，在执行器接受重试任务后按稳定 `task_id` 和当前 `downloading` 状态顺序递增并持久化重试次数；写入失败时清理新执行器任务并进入失败结算。
- 增加重试次数单次递增、拒绝重复 / 跳号以及完成后保留重试次数的数据库回归测试。
- `cargo test -p burncloud-download`：51 项通过、1 项忽略；错误来源测试 2 项、公有接口测试 3 项、文档测试 29 项通过。下载状态测试 9 项通过。
