# 003 实现下载数据库门面基础操作

## 修改的信息

- `DownloadDB::new` 使用 `Database::new` 初始化连接并运行迁移；共享与拥有型构造器确认数据库已初始化，并按参数语义复用或取得数据库所有权。
- `insert_task` 移除执行器 ID 入参，以参数化 `INSERT ... RETURNING id` 仅建立 `queued` 记录并返回数据库稳定 ID；不写入执行器字段。
- 为初始化、共享连接和任务登记增加脱敏 tracing 事件，并补充公开方法的中文文档与示例。

## 修改的文件与文件内位置

- `crates/platform/storage/database-sys/Cargo.toml`：增加 workspace tracing 依赖。
- `crates/platform/storage/database-sys/src/download.rs`：`DownloadDB` 文档及 `new`、`new_shared_db`、`new_with_db`、`insert_task`。
- `crates/platform/storage/database-sys/tests/download_facade.rs`：默认数据库迁移、共享连接、拥有型构造及稳定 ID / `queued` 状态测试。

## 检查结果

- 默认构造测试确认建库迁移后可插入并按稳定 ID 读取任务。
- 共享构造测试确认插入数据可由原共享 `Database` 连接读取；拥有型构造测试确认可正常写入和读取。
- 插入测试确认相同参数返回不同正数 ID，记录状态为 `queued`，且来源、目录和文件名正确。
- `cargo fmt --all -- --check`：通过。
- `cargo clippy -p burncloud-database-sys --lib`：通过。
- `cargo test -p burncloud-database-sys --test download_facade`：4 项通过。
- `cargo test -p burncloud-database-sys --doc`：5 项通过。
- `cargo clippy -p burncloud-database-sys --all-targets` 与 `cargo test -p burncloud-database-sys`：被旧 `tests/download_and_installation.rs` 阻断；该文件仍访问迁移已移除的 `gid`、`uris` 字段，并有调用点使用旧四参数 `insert_task`。本任务新增的目标测试和库目标均通过。
- 日志检查：初始化和数据库写入均记录带上下文的错误链；成功事件只记录数据库类型或稳定任务 ID，不记录来源 URL。
