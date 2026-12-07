# 009 实现下载任务查询取消与结算

## 修改的信息

- 快照改用稳定数据库 `task_id`，移除执行器任务 ID，并校验数据库字段后合并运行期进度。
- 增加任务身份绑定、摘要结果状态约束、任务取消、等待者通知与最终文件复查。
- 增加统一任务结算逻辑，持久化完成或失败结果后移除运行期状态并通知等待者。
- 更新下载模块 README 对快照字段的描述；为查询、取消、摘要和等待等公有 API 补充示例与注意事项。
- 任务属于关键 Rust 状态与外部交互路径。取消、结算、错误和等待者关闭均有 `tracing` 记录；日志只记录稳定任务 ID、状态及错误，不记录 URL、摘要或访问凭据。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/manager.rs`：`DownloadTaskSnapshot` 移除执行器 ID，并补充文档示例。
- `crates/platform/storage/download/src/operations.rs`：`get_task`、身份与摘要提交、`cancel_task`、`wait_for_task`、`finish_task` 及相关记录解析函数。
- `crates/platform/storage/download/src/executor.rs`：增加测试专用 JSON-RPC 客户端构造方法。
- `crates/platform/storage/download/tests/support/model_artifact_reuse.rs`：将既有复用测试迁移到执行器接口。
- `crates/platform/storage/download/tests/support/task_lifecycle.rs`：新增查询合并、取消、通知、摘要终态及最终文件检查测试。
- `crates/platform/storage/download/README.md`：说明任务快照不暴露执行器 ID。

## 检查结果

- 快照使用稳定 ID 查询；非法状态、负字节数、无效路径及不合法任务字段返回错误；运行期身份与数据库身份不一致时拒绝生成快照。
- 取消持有任务锁，按执行器移除、数据库取消、通知等待者的顺序处理；已取消任务重复调用返回原取消快照。
- 等待成功通知后重读数据库快照并检查最终文件；失败、取消和关闭通知通道均返回错误。
- 摘要成功与失败写入受 `Verifying` 状态约束，数据库条件更新避免覆盖其他历史终态；相同成功摘要重复提交保持幂等。
- `cargo fmt -p burncloud-download`：通过。
- `git diff --check`：通过。
- `cargo test -p burncloud-download --lib`：未能编译。错误位于尚待 008 迁移的 `src/monitor.rs` 旧 aria2 接口，以及 011 清理范围内的 `operations.rs::restore_incomplete` 旧字段和状态代码；当前无法执行本任务测试。完成 008 与 011 后需重新运行本包检查。
