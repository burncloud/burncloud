# 开发 8 Windows 测试流程缺陷报告

> 状态：已关闭。本文记录首次执行发现的流程缺陷；修订测试流程后，`I-003`、`D-002`、`D-003` 于 2026-12-08 复测通过。当前结论以 `../test-report.md` 为准。

## 1. 报告基本信息

| 项 | 内容 |
| --- | --- |
| 测试流程序号 | 8 |
| 报告序号 | 1 |
| 所属流程文档 | `2-integration-whitebox-test-process.md`、`3-real-deployment-blackbox-test-process.md` |
| 执行时间 | 2026-12-08（Asia/Shanghai） |
| 执行环境 | Windows NT 10.0.26200.0，x86_64-pc-windows-msvc；rustc 1.98.1；cargo 1.98.1 |
| 测试日志等级 | `RUST_LOG=info` |

## 2. 失败场景与分类

| 场景 | 类型 | 回流目标 |
| --- | --- | --- |
| `I-003` | F：OpenAPI 流程断言使用了错误路径，且缺少认证前置条件 | `test-planner` |
| `D-002` | F：固定 SHA-256 格式错误，下载请求在启动下载前被拒绝 | `test-planner` |
| `D-003` | F：复用的请求摘要无效，未到达显式 EDL 路径检查 | `test-planner` |

未修改业务实现或测试代码。

## 3. 实际执行的命令与结果

| 场景 | 执行命令 / 操作 | 实际结果 |
| --- | --- | --- |
| `I-003` | `RUST_LOG=info` 下启动 `burncloud.exe server`；使用测试用户 JWT 请求 `GET /api-docs/openapi.json`；按流程文档示例检查路由；向模型下载 POST 发送 `{}`，向 GET/DELETE 发送 `not-an-id` | 未带 JWT 的 OpenAPI 请求返回 401；带 JWT 返回 200。`/api/node/models/download` 只有 POST，GET/DELETE 在 `/api/node/models/download/{task_id}`。流程文档示例对集合路径读取 `get` 和 `delete` 的结果均为 false。非法 POST 返回 HTTP 400 `invalid_download_request`；非法 GET/DELETE 均返回 HTTP 400 `invalid_download_task_id`。 |
| `D-002` | 将流程文档中的完整 JSON 原样 POST 至 `http://127.0.0.1:55771/api/node/models/download` | 返回 HTTP 400：`{"success":false,"error":{"code":"invalid_download_request","message":"模型摘要格式无效"}}`；未创建下载任务。请求中的摘要为 58 位。 |
| `D-003` | 启动隔离服务于 `http://127.0.0.1:55772`；`PATH` 含有效 `edl.exe`，设置 `BURNCLOUD_EDL_PATH=C:\Users\34082\AppData\Local\Temp\burncloud-dev8-test-resources\d003-windows\missing\edl.exe`；将同一 JSON 原样 POST 至 `/api/node/models/download` | 返回 HTTP 400：`{"success":false,"error":{"code":"invalid_download_request","message":"模型摘要格式无效"}}`；提交前后均无 EDL 进程，未创建任务，未触发 EDL 路径诊断。 |

## 4. 期望结果与实际结果

| 场景 | 期望结果 | 实际结果 |
| --- | --- | --- |
| `I-003` | OpenAPI 描述模型下载 POST、任务查询 GET 和取消 DELETE；非法请求按流程文档断言返回对应 400 错误码 | 服务要求 JWT 才能读取 OpenAPI。实际契约将 GET/DELETE 放在 `/{task_id}` 路径，流程文档示例却从集合路径读取两个方法；三个 HTTP 非法请求本身均符合预期。 |
| `D-002` | HTTP 202，任务状态最终为 `succeeded`，文件大小与 SHA-256 匹配 | HTTP 400 `invalid_download_request`，消息 `模型摘要格式无效`；流程文档固定摘要长度为 58 位。 |
| `D-003` | HTTP 503 `download_service_unavailable`，日志指出配置路径及文件不存在，且不回退 | HTTP 400 `invalid_download_request`，消息 `模型摘要格式无效`；请求在路径解析前被拒绝。 |

## 5. 缺陷原因与分类依据

- `I-003` 流程文档的 OpenAPI 示例在 `paths["/api/node/models/download"]` 上断言 `get`、`delete`；真实接口把这两个方法定义在 `paths["/api/node/models/download/{task_id}"]`。流程文档也没有注明 OpenAPI 路由需要 JWT，因此匿名读取会先得到 401。接口实现与资源路径一致，失败来自测试流程断言和前置条件，分类为 F。
- `D-002` / `D-003` 共用请求体的 `checksum` 为 `sha256:0183050b0aa6a58c451fb558d3fdfa550c3dd6ba835778d30bdd79e44a`，摘要部分只有 58 位；服务请求校验要求 64 位十六进制 SHA-256，因此在 `DownloadManager` 初始化及 EDL 路径处理前返回 `invalid_download_request`。流程文档中固定 ModelScope 文件的 SHA-256 为 `0183050b0aa6a58c451fb558d3fdfa550c3dd6ba835561805778d30bdd79e44a`，可作为 test-planner 复核同一资源摘要的依据。
- 因请求体无效，当前执行不能判定 D-002 的下载、文件大小和摘要验收，也不能判定 D-003 的无效显式路径错误与不回退行为；两者均不得计为通过。

## 6. 影响范围与处理建议

- `I-003` 的路由断言需分别读取集合路径和任务路径，并补充有效 JWT 前置步骤。
- 修正 D-002 / D-003 共用请求体的 SHA-256 后，保持现有 ModelScope URL、模型、revision 和文件不变，再重跑两个场景。
- 失败项回流 `test-planner`；本报告不建议为通过当前错误断言修改业务实现。

## 7. 首次执行回流命令

首次执行失败时的回流命令：`-reStage=test-plan`（已完成流程修订及下方复测）

## 8. 修订后复测结论

| 场景 | 修订内容 | 复测结果 |
| --- | --- | --- |
| `I-003` | 增加 JWT 前置条件，并分别检查集合路由和 `{task_id}` 路由 | 通过；匿名 OpenAPI 返回 401，认证请求返回 200，路由、schema、状态枚举及三个非法请求的 HTTP 400 错误码均符合预期。 |
| `D-002` | 修正共用请求体的 SHA-256，保持 ModelScope URL、模型、revision 与文件不变 | 通过；任务达到 `succeeded`，下载大小为 338607424 bytes，本地 SHA-256 与固定摘要一致。 |
| `D-003` | 复用修正后的有效请求体 | 通过；返回 HTTP 503 `download_service_unavailable`，日志包含显式路径与文件不存在原因；无任务记录且未启动 EDL，未回退到有效 `PATH` 候选。 |

上述复测未修改业务实现或测试代码；历史首次执行结论保留，仅用于追溯。
