# 005 实现模型下载查询

## 修改的信息

- `find_model_artifact` 校验六项模型与工件身份均非空，并按完整身份匹配；结果按创建时间倒序，时间相同时按稳定 ID 倒序。
- `model_downloads` 排除空白变体、工件 URI 或摘要，只返回完整工件身份记录，并按最新创建时间优先。
- `list` 只接受六种规范下载状态；无状态过滤和指定状态过滤均按创建时间倒序、稳定 ID 倒序排列。
- 查询使用当前稳定 ID 数据结构对应的数据库字段；数据库查询错误保留原错误并写入不含模型身份、URI 或摘要的 tracing 日志。
- `list` 在数据库门面使用 `Option<&str>`，并校验其为规范状态值，避免低层 `database-sys` 依赖上层 `burncloud-download` 状态类型。

## 修改的文件与文件内位置

- `crates/platform/storage/database-sys/src/download.rs`：`DownloadDB::find_model_artifact`、`DownloadDB::model_downloads`、`DownloadDB::list`。
- `crates/platform/storage/database-sys/tests/download_queries.rs`：完整身份最新记录、过滤不完整身份并排序、状态过滤与排序的集成测试。
- `crates/platform/storage/database-sys/README.md`：数据库门面查询能力及排序规则。

## 检查结果

- 完整身份查询：命中最新匹配记录；空身份返回错误；不同摘要不匹配。
- 模型下载列表：空白变体被排除，结果按创建时间倒序；仓库身份为空返回错误。
- 状态列表：全部记录按创建时间倒序，指定状态过滤有效，非规范状态返回错误。
- `cargo fmt --all -- --check` 与 `git diff --check`：通过。
- `cargo clippy -p burncloud-database-sys --lib`：通过。
- `cargo test -p burncloud-database-sys --test download_queries`：3 项通过。
- `cargo test -p burncloud-database-sys --doc`：17 项通过。
- `cargo test -p burncloud-database-sys` 与 `cargo clippy -p burncloud-database-sys --all-targets`：被既有 `tests/download_and_installation.rs` 阻塞；该文件仍引用已删除的 `gid`、`uris` 字段及旧方法签名，产生 43 项编译错误。storage 残留清理由任务 011 处理。
- 日志检查：三个查询均在数据库错误边界记录原始错误链与操作上下文；未记录 URL、模型身份或摘要。
