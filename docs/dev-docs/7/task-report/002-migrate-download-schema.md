# 002 迁移下载任务持久化模型

## 修改的信息

- 增加 SQLite 与 PostgreSQL 的 `0021_exquisite_download` 迁移，将下载状态统一为 `queued`、`downloading`、`verifying`、`succeeded`、`failed`、`cancelled`。
- 保留稳定数据库 ID、来源、目标、进度、错误、完成信息和模型工件身份；将旧 `uris` 中可用的 HTTP(S) 地址写入 `url`，并移除执行器专属列。
- 未完成的历史任务迁移为 `failed` 并注明不会自动恢复；完成记录按摘要是否存在、匹配或待校验映射到相应状态。
- 更新 `SysDownload` 与 `database-sys` README，去除执行器 ID、URI 数组和连接参数字段。
- 更新旧 `downloads` 表重命名兼容逻辑，并为 0021 迁移记录开始、成功和失败事件；日志不包含来源 URL。

## 修改的文件与文件内位置

- `crates/platform/storage/database/src/migration/mod.rs`：登记 SQLite / PostgreSQL 0021 迁移，并在执行与版本登记边界记录迁移结果。
- `crates/platform/storage/database/src/migration/sqlite_0021.rs`：事务重建下载表、映射历史记录并重建索引。
- `crates/platform/storage/database/migrations/sqlite/0021_exquisite_download.sql`：标记由 Rust 事务处理的 SQLite 迁移。
- `crates/platform/storage/database/migrations/postgres/0021_exquisite_download.sql`：迁移 PostgreSQL 下载数据、约束和索引。
- `crates/platform/storage/database/src/schema/rename.rs`：构建旧 `downloads` 数据迁移投影，提取可用 URL 并统一状态与错误语义。
- `crates/platform/storage/database-sys/src/download.rs`：更新 `SysDownload` 字段及 API 文档示例。
- `crates/platform/storage/database-sys/README.md`：说明稳定任务身份和持久化状态。
- `crates/platform/storage/database/src/migration/sqlite_0021_tests.rs`：验证稳定字段保留、状态映射及执行器列移除。
- `crates/platform/storage/database/src/migration/local_deployments_tests.rs`：验证从 0019 基线升级后下载记录保留且新迁移只登记一次。
- `crates/platform/storage/database/tests/migration_rename_tests.rs`：验证旧表迁移的未完成状态、未知状态、完成状态和多 URI 来源提取。

## 检查结果

- SQLite / PostgreSQL 迁移均登记了新任务字段和统一状态映射；SQLite 实际升级测试通过。PostgreSQL 迁移 SQL 已加入版本目录，但因 `BURNCLOUD_TEST_POSTGRES_URL` 未设置，未执行 PostgreSQL 实库升级测试。
- SQLite 升级回归确认保留稳定 ID、来源、进度和模型身份，并将未完成任务标记失败；旧表重命名回归确认可用 URL 与状态映射。
- SQLite 迁移回归确认 `gid`、`uris`、`connections`、`split` 不存在于新表；PostgreSQL 迁移包含对应列删除语句。
- `cargo fmt --all`：通过。
- `cargo clippy -p burncloud-database --all-targets`：通过，无警告。
- `cargo test -p burncloud-database`：通过；PostgreSQL 升级测试因缺少测试 URL 按仓库设置忽略。
- `cargo check -p burncloud-database-sys --lib`、`cargo clippy -p burncloud-database-sys --lib`、library tests 与 `SysDownload` doc-test：通过。
- `cargo clippy -p burncloud-database-sys --all-targets`：未通过；现有 `tests/download_and_installation.rs` 仍按旧模型访问 `gid`、`uris` 及可空目标字段。这些门面测试随执行顺序由任务 003 / 004 更新，本任务未改动其门面 API。
- 日志检查：数据库迁移为外部交互任务；新增 tracing span 和开始、完成、失败记录，错误事件保留错误值，未记录 URL 等敏感来源信息。
