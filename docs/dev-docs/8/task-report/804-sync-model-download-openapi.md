# 804 同步模型下载 OpenAPI 契约

## 修改的信息

- POST `/api/node/models/download` 描述为创建或复用异步下载任务，并以 `202 Accepted` 返回当前任务快照；记录请求无效、存储失败、执行器提交失败和服务初始化失败对应的状态码及错误信封。
- 新增 `/api/node/models/download/{task_id}` 的 GET 与 DELETE 描述，共用十进制任务 ID 路径参数。GET 描述查询快照；DELETE 描述取消和重复取消返回快照，以及不可取消时的冲突响应。
- 将成功响应数据 schema 更新为任务快照，补齐 `queued`、`downloading`、`verifying`、`succeeded`、`failed`、`cancelled` 状态、失败详情、进度与可空字段。
- 错误响应 schema 覆盖三个路由实际返回的稳定错误码。下载或摘要校验失败作为任务状态和快照错误返回，不再错误描述为同步 HTTP 422。

## 修改的文件与文件内位置

- `crates/interfaces/server/src/api/openapi.rs`
  - 第 798 行：模型下载 POST 路由及 `202`、`400`、`500`、`502`、`503` 响应。
  - 第 887 行：任务 ID 路径参数、GET 查询路由和 DELETE 取消路由；包含 `400`、`404`、`409`、`500` 错误响应。
  - 第 1445 行：成功响应、任务状态、任务错误、任务快照和 API 错误响应 schema。
- `docs/dev-docs/8/task-report/804-sync-model-download-openapi.md`
  - 本任务报告。

## 检查结果

- POST 初始成功响应为 `202` 任务快照；GET 和 DELETE 均使用同一快照信封，并描述了实际处理器对应的状态码与错误码。通过代码对照检查。
- 任务快照 schema 覆盖处理器序列化的全部字段；状态值、失败错误、可空字段和稳定 API 错误码与接口契约及实现一致。通过代码对照检查。
- `cargo fmt --all -- --check`：通过。
- `cargo check -p burncloud-server`：通过。
- 未运行测试，遵循 implementer 阶段约束。
- 日志检查：本任务只更新 OpenAPI 描述，不改变 Rust 接口实现或日志路径；关键任务日志检查不适用。
