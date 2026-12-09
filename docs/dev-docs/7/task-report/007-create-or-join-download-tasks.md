# 007 实现下载任务创建与合并

## 修改的信息

- `DownloadTaskHandle` 只保留稳定 `task_id` 与创建时状态，不再暴露执行器任务标识。
- `start_download` 在持久化前校验并规范化 HTTP(S) 来源、下载目录和文件名；相同规范化活动键复用运行期任务，并以逻辑或合并摘要校验要求。
- 新任务先写入数据库，再通过 `edl` JSON-RPC 提交绝对输出路径。提交或运行期登记失败时，清理已创建的执行器任务并将记录标记为失败；补偿失败会返回 `Compensation`。
- 已完成记录仅在最终文件存在时复用。普通 `download` 通过稳定任务 ID 调用 `wait_for_task`。
- 同步更新 `burncloud-download` README 与句柄、创建函数的 API 文档。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/manager.rs`：`DownloadTaskHandle` 与 `TaskRuntimeState::{matches_key, join}`。
- `crates/platform/storage/download/src/executor.rs`：`EdlRpcClient::{add_uri, remove_task, call_with_params}`。
- `crates/platform/storage/download/src/operations.rs`：`start_download`、`start_download_internal`、`download`、`start_or_join`、`fail_registration`、`find_reusable_record`。
- `crates/platform/storage/download/src/utils.rs`：`validate_url` 返回规范化 URL 并去除 fragment。
- `crates/platform/storage/download/tests/support/executor_runtime.rs`：覆盖 `addUri` 请求体和稳定执行器 ID 响应。
- `crates/platform/storage/download/tests/support/manager_state.rs`：覆盖活动键匹配和摘要校验标记合并。
- `crates/platform/storage/download/README.md`：下载创建、任务标识和等待行为说明。

## 检查结果

- [x] 来源、目录边界和清理后的文件名在任务登记前校验。
- [x] 活动键查重受 `start_lock` 串行保护；加入请求共享稳定 `task_id`，校验要求只提升、不降级。
- [x] 数据库登记或执行器提交失败不会返回成功；已添加执行器移除与数据库失败状态补偿。
- [ ] 普通下载包装已连接 `wait_for_task`，并复用最终文件存在性检查；当前监控仍依赖待执行的 008/009 运行期状态迁移，端到端路径需在这些任务完成后复验。
- [x] `cargo fmt -p burncloud-download` 与 `git diff --check` 通过。
- [ ] `cargo check -p burncloud-download --lib`、`cargo clippy -p burncloud-download --all-targets`、`cargo test -p burncloud-download --lib` 被既有 aria2 残留及 008/009 迁移未完成阻塞；错误涉及 `monitor.rs` 的旧接口，以及 `operations.rs` 的旧状态表、字段和数据库签名。
- [x] 关键外部交互与失败补偿使用 `tracing` 记录稳定 `task_id` 和错误链；未记录来源 URL 或查询参数。
