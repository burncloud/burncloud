# 测试报告（Windows 范围）

## 1. 测试基本信息

| 项 | 内容 |
| --- | --- |
| 测试流程序号 | 7 |
| 流程文档 | `1-unit-whitebox-test-process.md`、`2-integration-whitebox-test-process.md`、`3-real-deployment-blackbox-test-process.md` |
| 执行时间 | 2026-12-06 13:45 ~ 16:51 +08:00（含本次续跑） |
| 执行环境 | Windows 11 家庭版 10.0.26200；Rust 1.98.1；Cargo 1.98.1；`exquisite-download` 0.1.4；PostgreSQL 19 临时集群 |
| 真实部署黑盒人类审核结论 | 已确认；本轮仅执行 Windows 范围 |

本报告按当前测试计划汇总此前实际执行记录。本次按用户要求未重跑已通过场景。I-008、I-009 已由用户确认因缺少可用 fixture 条件从当前计划移除；历史失败报告 4 保留作为旧计划记录，不计入当前场景统计。

## 2. 执行结果汇总

| 测试类型 | 场景总数 | 通过 | 失败 | 未执行 |
| --- | ---: | ---: | ---: | ---: |
| 单元白盒 | 16 | 16 | 0 | 0 |
| 集成白盒 | 9 | 9 | 0 | 0 |
| 真实部署黑盒 | 4 | 4 | 0 | 0 |
| 合计 | 29 | 29 | 0 | 0 |

结论：当前计划中的 Windows 场景均有实际通过记录。U-005 空文件与非法路径补充用例已通过；U-006 仅覆盖计划保留的正常复用、引用释放、正常关闭及关闭等待。用户已确认移除原并发 preparation 与关闭失败恢复场景；现行 I-010 是三平台 CI 矩阵检查，既有静态断言已通过。D-001 至 D-004 已完成真实下载、SHA-256 校验和重启持久性检查。Linux 与 macOS 未执行，不计入本轮 Windows 结果。

## 3. 场景执行记录

统一白盒命令：`cargo test -p burncloud-database -p burncloud-database-sys -p burncloud-download -p burncloud-node-runtime -j 2`

| 场景编号 | 场景名称 | 执行命令 | 实际结果 | 结论 |
| --- | --- | --- | --- | --- |
| U-001 | ArtifactSource 解析与主机校验 | 统一白盒命令 | `artifact_source` 集成测试 5 项通过 | 通过 |
| U-002 | Digest 与算法解析 | 统一白盒命令 | `digest` 测试 5 项通过；Node doctest 通过 | 通过 |
| U-003 | PreparedArtifact 与验证状态 | 统一白盒命令 | `prepared_artifact` 测试 4 项及回执测试通过 | 通过 |
| U-004 | ArtifactRequest 与输入前置校验 | 统一白盒命令 | 合法请求保存、无效来源在下载管理器启动前拒绝的测试通过 | 通过 |
| U-005 | 文件摘要计算与回执 | 既有统一白盒命令；`cargo test -p burncloud-node-runtime preparation::artifact_preparer::digest_tests::verifies_empty_file_and_rejects_an_invalid_path -- --exact --nocapture` | 既有多算法、跨读取块、匹配 / 不匹配及缺失文件用例通过；本次补充用例验证空文件 SHA-256 为 `sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`，含 NUL 路径返回 `PrepareFailed`；1 项通过、0 失败、33 项过滤 | 通过 |
| U-006 | ArtifactPreparer 管理器生命周期 | 既有统一白盒命令 | 既有 Windows 生命周期执行记录覆盖正常管理器复用、引用释放、正常关闭及关闭期间等待；关闭失败重试与执行器状态兜底已按用户确认从现行计划排除，本次未重跑 | 通过 |
| U-007 | 下载任务键与请求合并 | 统一白盒命令 | 同键合并、键差异和摘要校验要求提升测试通过 | 通过 |
| U-008 | 状态、进度、等待、取消与结算 | 统一白盒命令 | 状态解析、取消、等待者通知、终态保护及最终文件校验测试通过 | 通过 |
| U-009 | 重试与 checkpoint 校验 | 统一白盒命令 | 来源 / 目标 / 偏移校验、恢复及重试相关测试通过 | 通过 |
| U-010 | `edl` 执行器协议与错误处理 | 统一白盒命令；`cargo test -p burncloud-download -p burncloud-node-runtime -j 2` | 执行器启动、RPC、错误映射和子进程回收测试通过；新增配置回归测试确认 `download_dir`、`user_agent` 和 `timeout_secs` 写入各平台配置位置 | 通过 |
| U-011 | URL、文件名与路径边界 | 统一白盒命令 | 公网地址校验、Windows 路径及下载目录边界测试通过 | 通过 |
| U-012 | 下载目录查询 | 统一白盒命令 | 下载记录查询、过滤、排序与错误传播测试通过 | 通过 |
| U-013 | 原生 HTTP 归档下载回归 | 统一白盒命令 | 本地 fixture 下的摘要、重定向、断点、sidecar 与文件替换测试通过 | 通过 |
| U-014 | DownloadDB 与数据库门面 | 统一白盒命令；另显式运行 PostgreSQL 专项 | SQLite 测试通过；PostgreSQL 状态读写、参数化查询专项各 1 项通过 | 通过 |
| U-015 | 下载数据库迁移 | 统一白盒命令；另显式运行 PostgreSQL 迁移专项 | SQLite 迁移测试通过；PostgreSQL 从 0019 升级专项 1 项通过 | 通过 |
| U-016 | 跨平台工作流配置 | PowerShell 对 `.github/workflows/ci-download-cross-platform.yml` 执行静态断言 | OS 矩阵、stable Rust、`edl` 0.1.4、download 命令、Node 筛选及生命周期命令共 6 项断言通过 | 通过 |
| I-001 | 管理器启动、任务登记及回滚 | 统一白盒命令 | 下载管理器、数据库门面与执行器相关 fixture 测试通过 | 通过 |
| I-002 | 活动任务合并 | 统一白盒命令 | 活动键一致性、并发加入和校验标记 OR 语义测试通过 | 通过 |
| I-003 | 监控进度持久化 | 统一白盒命令 | 进度、状态、无效记录和迟到轮询测试通过 | 通过 |
| I-004 | 等待者与最终文件路径 | 统一白盒命令 | 普通下载、摘要状态和等待者结果相关测试通过 | 通过 |
| I-005 | 重试与断点恢复 | 统一白盒命令 | checkpoint 匹配、失配、重试及稳定任务 ID 测试通过 | 通过 |
| I-006 | 并发取消与终态保护 | 统一白盒命令 | 取消幂等、等待者结束、迟到事件和终态保护测试通过 | 通过 |
| I-007 | 数据库状态、目录查询与迁移 | 统一白盒命令；另显式运行 PostgreSQL 专项 | SQLite 与 PostgreSQL 下载状态、参数绑定、迁移测试通过 | 通过 |
| I-010 | 三平台 CI 矩阵配置 | PowerShell 对 `.github/workflows/ci-download-cross-platform.yml` 执行静态断言（既有记录） | 既有 Windows 静态断言确认 OS 矩阵、工具版本与测试命令一致；本次按用户要求未重复执行 | 通过 |
| I-011 | 原生归档下载回归调用链 | 统一白盒命令（既有记录） | 本地 HTTP fixture 下的完整下载、恢复及摘要失败路径测试通过；本次按用户要求未重复执行 | 通过 |
| D-001 | Qwen2.5 0.5B 下载与校验 | `POST /api/node/models/download`；每 2 秒 `GET /api/node/models/download/{task_id}`；`Get-Item`、`Get-FileHash -Algorithm SHA256` | 首次任务 2 下载 366,230,282 字节后失败：`failed to rename temp file`。将 `edl` 的 `download_dir` 配置到应用 `models` 根目录后，任务 3 返回 `succeeded`；文件 397,807,936 字节，服务与本地 SHA-256 均为 `750f8f144f0504208add7897f01c7d2350a7363d8855eab59e137a1041e90394`，返回绝对路径 | 通过（修复后复测） |
| D-002 | Qwen2.5 1.5B 下载与校验 | `POST /api/node/models/download`；每 2 秒 `GET /api/node/models/download/4`；`Get-Item`、`Get-FileHash -Algorithm SHA256` | HTTP 202；任务 4 返回 `succeeded`；文件 986,048,512 字节，服务与本地 SHA-256 均为 `8ffcf166d3467df1c38991fa6196c8798b7e2bb9101d8fa34f6cd3c186913f14`，返回绝对路径 | 通过 |
| D-003 | Qwen3 8B 下载与校验 | `POST /api/node/models/download`；每 2 秒 `GET /api/node/models/download/5`；`Get-Item`、`Get-FileHash -Algorithm SHA256` | HTTP 202；任务 5 返回 `succeeded`；文件 5,027,783,488 字节，服务与本地 SHA-256 均为 `d98cdcbd03e17ce47681435b5150e34c1417f50b5c0019dd560e4882c5745785`，返回绝对路径 | 通过 |
| D-004 | PostgreSQL 重启持久性 | 停止并重启 `burncloud server`；依次调用三个 `GET /api/models/status` 查询 | 三个模型重启后均为 `downloaded=true`；路径、文件大小及 `actual_sha256` 保持，摘要与各自 `expected_sha256` 一致 | 通过 |

显式 PostgreSQL 命令（执行时仅在当前测试进程设置 `BURNCLOUD_TEST_POSTGRES_URL`，报告不保存连接字符串）：

```text
cargo test -p burncloud-database-sys --test postgres_download_state -- --ignored
cargo test -p burncloud-database --test parameterized_queries postgres_parameterized_query_methods_bind_values -- --ignored
cargo test -p burncloud-database --lib postgres_upgrades_from_0019_with_constraints_and_preserved_downloads -- --ignored
```

结果：3 项均通过；测试创建的独立数据库均由 fixture 清理。

接口行为核验命令：

```text
cargo test -p burncloud-server --lib api::model_download::tests
```

结果：10 项通过。该命令只验证本地接口逻辑，不执行 ModelScope 下载。

## 4. 修复记录

| D-001 | 下载到 366,230,282 字节后，`exquisite-download` 返回 `failed to rename temp file` | Windows 默认 `edl` 临时目录位于 C 盘，而应用模型输出位于 E 盘；为 `edl` 配置与输出同盘的应用 `models` 根目录，并保留 `user_agent = "ExquisiteDownload/0.1.0"` 和 `timeout_secs = 36000` | `cargo test -p burncloud-download -p burncloud-node-runtime -j 2` 通过；D-001 重新下载至 397,807,936 字节并完成 SHA-256 验证，返回绝对路径 |

## 5. 测试资源与环境

| 资源 | 版本 / 地址 | 准备状态 |
| --- | --- | --- |
| Rust / Cargo | 1.98.1 | 已就绪 |
| `exquisite-download` | 0.1.4 | 已安装；Windows 生命周期测试通过 |
| PostgreSQL | 19；仅监听回环地址的临时集群 | 白盒专项通过；D-004 使用隔离测试库；集群已停止 |
| ModelScope 样本 | 三个 `modelscope.cn` 直链；合计 6,411,639,936 字节 | 三份完整模型均下载并通过 SHA-256 校验；E 盘剩余空间足够完成测试 |
| 黑盒服务 | Windows `burncloud` 本地服务，端口 18080 | `/health` 返回 HTTP 200；D-004 重启验证后已停止 |

## 6. 注意事项

- 当前 29 个 Windows 计划场景均依据本文件所记的实际执行记录统计；本次没有重复运行已通过场景。I-008 与 I-009 已不属于当前计划，旧失败报告 4 保留作历史记录；Linux 与 macOS 未执行。
- 自动审查拒绝了清理本轮模型、残余 `.part` 文件、`edl` 临时目录、测试日志、临时 PostgreSQL 数据目录及启动时生成的 `.env` 的命令；这些测试产物仍留在原位置，用户原有 PostgreSQL 服务未操作。
- 自动化测试生成的临时 fixture 由各测试自身清理；白盒命令中一个无关 Gitee 外网测试保持 ignored，不属于本流程的本地 fixture 场景。
