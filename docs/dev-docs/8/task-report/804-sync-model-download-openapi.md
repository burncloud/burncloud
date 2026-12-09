# 804 同步模型下载 OpenAPI 契约

## 修改的信息

- 核对现有 OpenAPI 定义已包含模型下载 POST、GET、DELETE 路由、`202 Accepted` 初始任务快照、状态码、任务快照 schema 与错误码。
- 将过时的模型下载 OpenAPI 回归断言改为当前任务快照契约，覆盖三条路由的响应 schema 与错误状态码、六种任务状态和快照字段。

## 修改的文件与文件内位置

- `crates/interfaces/server/src/api/openapi_tests.rs`：`model_download_routes_match_the_task_snapshot_contract`。
- `crates/interfaces/server/src/api/openapi.rs`：核对 `generate_paths` 的模型下载路由及 `generate_schemas` 中 `DownloadTaskSnapshot`、`DownloadTaskState` 和错误 schema；现有定义已符合契约，无需改动。

## 检查结果

- 验收：POST 202、GET 查询、DELETE 幂等取消、响应信封、错误码与任务快照状态均由回归断言覆盖。静态核对通过。
- `cargo fmt --all`：通过。
- `cargo check --tests -p burncloud-server`：通过，测试目标已编译；未运行测试。
- 关键日志检查：本任务仅更新 OpenAPI 回归断言，不涉及运行时日志或敏感信息。
