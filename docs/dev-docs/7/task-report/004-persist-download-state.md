# 004 实现下载状态与摘要持久化

## 修改的信息

- 查询和状态写入统一使用稳定数据库 ID；进度只允许 `queued` 到 `downloading` 或保持当前活动状态，且不能改写终态。
- 完成写入要求绝对路径和有效字节数，并根据校验标记进入 `verifying` 或 `succeeded`；失败、取消与摘要结算均按当前状态条件更新。
- 取消重复请求与相同模型身份、相同成功摘要均幂等；身份冲突、摘要无效、状态冲突和未命中记录返回数据库错误。
- 摘要失败未提供实际摘要时写入 SQL `NULL`；新建记录同时初始化 `created_at` 与 `updated_at`，供后续创建时间排序使用。
- 更新数据库门面 README，并为变更的公开方法补充中文文档、示例及脱敏 tracing 日志。

## 修改的文件与文件内位置

- `crates/platform/storage/database-sys/src/download.rs`：`insert_task` 时间字段、`get_by_id`、`find_completed`、`update_task_progress`、`mark_completed`、`mark_failed`、`mark_cancelled`、`set_identity`、`mark_verified`、`mark_verification_failed`。
- `crates/platform/storage/database-sys/tests/download_state.rs`：查询、进度、完成、失败、取消、身份幂等及摘要结算测试。
- `crates/platform/storage/database-sys/README.md`：稳定 ID 与状态写入约束说明。

## 检查结果

- 状态测试：8 项通过，覆盖非法 ID / 字节数、未知总长度进度、状态转换、终态保护、取消幂等、身份冲突及摘要成功 / 失败。
- `cargo fmt --all -- --check`：通过。
- `cargo clippy -p burncloud-database-sys --lib`：通过。
- `cargo test -p burncloud-database-sys --test download_state`：8 项通过。
- `cargo test -p burncloud-database-sys --test download_facade`：4 项通过。
- `cargo test -p burncloud-database-sys --doc`：14 项通过。
- `cargo clippy -p burncloud-database-sys --all-targets` 与 `cargo test -p burncloud-database-sys`：未通过编译；`tests/download_and_installation.rs` 仍使用已删除的 `gid`、`uris` 字段以及旧的门面方法参数。库目标和新增门面 / 状态测试目标通过。
- PostgreSQL 实库测试未执行：`BURNCLOUD_TEST_POSTGRES_URL` 未设置；本任务数据库读写测试使用 SQLite。
- 日志检查：数据库错误记录稳定任务 ID 与错误链；摘要失败文本和来源 URL不写入日志。

## 追加符合性修复

- `mark_verified` 只校验实际 SHA-256 格式及任务状态，不再要求实际 SHA-256 与模型身份中的期望 `checksum` 相同；Node 同时支持非 SHA-256 的请求摘要算法，而数据库实际值统一保存为带 `sha256:` 前缀的 SHA-256。
- 更新摘要成功测试，覆盖未设置模型 `checksum` 时仍可按 `Verifying` 状态持久化实际摘要，并验证相同摘要重复提交幂等、不同摘要被拒绝。
- `cargo test -p burncloud-database-sys --test download_state`：9 项通过。
