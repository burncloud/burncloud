# 011 清理 storage 中的 aria2 残留

## 修改的信息

- 删除独立的 `download-aria2` crate 及其 RPC、进程、管理器和契约测试。
- 删除 `burncloud-download` 中旧 aria2 入口、GID 恢复流程及旧状态类型；保留独立原生 HTTP 下载实现。
- 移除 storage 下载文档、源码与测试中的 aria2 专属引用。
- 从汇总测试中移除依赖旧 GID 数据结构的下载用例；当前 task_id 数据库行为仍由 `download_facade.rs`、`download_queries.rs` 和 `download_state.rs` 覆盖。

## 修改的文件与文件内位置

- `crates/platform/storage/download-aria2/`：删除旧 crate 全部源码及测试。
- `crates/platform/storage/download/src/main.rs`：删除旧下载入口。
- `crates/platform/storage/download/src/manager.rs`：删除旧 aria2 状态转换及监控状态结构。
- `crates/platform/storage/download/src/operations.rs`：删除未完成任务恢复、GID 重建和 aria2 RPC 辅助逻辑。
- `crates/platform/storage/download/{README.md,src/catalog.rs,src/http.rs,src/lib.rs,src/utils.rs,tests/support/manager_state.rs}`：清理旧引用。
- `crates/platform/storage/database-sys/tests/download_and_installation.rs`：保留安装、设置测试及两类存储的错误传播检查。

## 检查结果

- 验收：`rg -i aria2 crates/platform/storage` 无匹配。
- 验收：原生 HTTP 下载行为覆盖通过；`cargo test -p burncloud-download` 为 49 passed、1 ignored，另有 2 个集成测试、1 个公有接口测试和 27 个文档测试通过。
- 验收：`cargo test -p burncloud-database-sys` 全部通过，含 32 个测试与 17 个文档测试；`cargo clippy -p burncloud-database-sys --all-targets` 通过。
- 格式：`cargo fmt --all` 通过。
- workspace Clippy 未通过：现有 JSON-RPC 执行器及协议测试夹具使用 `serde_json::Value`，触发 workspace `disallowed_types` lint。
- workspace 测试未通过编译：`crates/interfaces/server` 有两个 `start_download` 调用缺少第三个参数，且旧测试仍引用已移除的 `DownloadError::Aria2`；该目录不在本任务登记的可写工作区中。
- 日志检查：本任务为旧代码清理，未新增关键业务路径或日志字段；不涉及新增敏感信息日志。

## 追加符合性修复

- 从 `DownloadDB` 删除遗留的 GID 写入、查询、状态更新、进度更新、恢复列表与删除方法；下载记录只通过稳定数据库 ID 操作。
- README 补充说明下载数据库门面不再暴露执行器 GID 操作入口。
- `rg` 检查 storage 与 Node 中无上述旧下载门面调用；本轮下载 crate 全测试通过，旧的只读 server 调用仍按原报告记为 workspace 外阻塞。
