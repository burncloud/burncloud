# 开发 8 Windows 测试报告

## 1. 测试基本信息

| 项 | 内容 |
| --- | --- |
| 测试流程序号 | 8 |
| 流程文档 | `1-unit-whitebox-test-process.md`、`2-integration-whitebox-test-process.md`、`3-real-deployment-blackbox-test-process.md` |
| 执行时间 | 原测试 2026-12-08 14:00 ~ 19:23；Cargo `OUT_DIR` 修复后的增量复测完成于 2026-12-08 21:20；最终服务复核与进程回收于 2026-12-09 10:43 ~ 11:01（Asia/Shanghai） |
| 执行环境 | Windows NT 10.0.26200.0，x86_64-pc-windows-msvc；rustc 1.98.1；cargo 1.98.1 |
| 测试日志等级 | `RUST_LOG=info` |
| 真实部署黑盒人类审核结论 | 已确认 |
| 本轮平台范围 | Windows x86_64；Linux 与 macOS 未执行，不计为通过 |

Cargo 命令均在 PowerShell 中执行，先设置 `$env:CARGO_TARGET_DIR='C:\Users\34082\AppData\Local\Temp\burncloud-dev8-test-resources\cargo-target-windows'` 和 `$env:RUST_LOG='info'`。server 与 node-runtime 测试另外设置 `$env:CARGO_BUILD_JOBS='1'`。

## 2. 执行结果汇总

| 测试类型 | 场景总数 | 通过 | 失败 | 未执行 |
| --- | ---: | ---: | ---: | ---: |
| 单元白盒 | 6 | 6 | 0 | 0 |
| 集成白盒 | 5 | 5 | 0 | 0 |
| 真实部署黑盒 | 4 | 4 | 0 | 0 |
| 合计 | 15 | 15 | 0 | 0 |

Windows x86_64 范围内 15 个场景均已执行并通过。此前首次执行失败的 `I-003`、`D-002`、`D-003` 在测试流程修订后复测通过；历史失败及关闭记录见 `failure-report/1-test-failure-report.md`。`U-005` 按流程文档指定的测试过滤器通过。Linux 与 macOS 未执行，不计为通过。

## 3. 场景执行记录

| 场景编号 | 场景名称 | 执行命令 / 操作 | 实际结果 | 结论 |
| --- | --- | --- | --- | --- |
| `U-001` | 构建期生成 EDL | `cargo build --bin burncloud`、`cargo build --release --bin burncloud`；分别运行两个 profile 的 `edl.exe --help` | debug 构建 10m04s、release 构建 16m19s 均成功。两个目录均有 `burncloud.exe` 与 `edl.exe`；EDL 大小均为 7,552,000 bytes，帮助命令退出码均为 0。debug 主程序 72,414,720 bytes，release 主程序 44,795,392 bytes。构建输出含 linker 提示；release 另有 `composer_key` 未使用警告，均未影响构建。 | 通过 |
| `U-002` | EDL 路径解析 | `cargo test -p burncloud-download executor_path_tests` | 5 passed，0 failed。 | 通过 |
| `U-003` | EDL 子进程与 RPC 生命周期 | `cargo test -p burncloud-download executor_runtime_tests` | 4 passed，0 failed；含 RPC 就绪、幂等关闭及子进程回收。 | 通过 |
| `U-004` | 下载管理器 | `cargo test -p burncloud-download` | 单元测试 57 passed、1 ignored；集成测试 2 + 3 passed；doc-tests 29 passed。ignored 项标记为需要访问 Gitee Release。 | 通过 |
| `U-005` | 模型下载 API 请求校验与任务决策 | 设置 `$env:CARGO_TARGET_DIR='C:\Users\34082\AppData\Local\Temp\burncloud-dev8-test-resources\cargo-target-windows'`、`$env:CARGO_BUILD_JOBS='1'`、`$env:RUST_LOG='info'` 后执行 `cargo test -p burncloud-server api::model_download::tests::` | 11 passed、0 failed、171 filtered；请求校验、任务 ID、取消决策和响应契约测试均通过。 | 通过 |
| `U-006` | `ArtifactPreparer` 与 `PreparedArtifact` | 设置 `$env:CARGO_BUILD_JOBS='1'`；执行 `cargo test -p burncloud-node-runtime --lib preparation::artifact_preparer`、`cargo test -p burncloud-node-runtime --test prepared_artifact`、`cargo test -p burncloud-node-runtime --test artifact_preparer_contracts_001` 和 `cargo test -p burncloud-node-runtime --lib -- --include-ignored --exact preparation::artifact_preparer::lifecycle_tests::manager_references_are_reused_and_released_in_order` | 分别 14、4、2、1 项通过，均 0 failed。 | 通过 |
| `I-001` | debug/release 直接启动与 EDL RPC | PowerShell `ProcessStartInfo` 分别直接运行两个 profile 的 `burncloud.exe server`；子进程移除 `PATH`、所有 `CARGO_*` 与 `BURNCLOUD_EDL_PATH`，设置隔离 SQLite、loopback 端口和 `RUST_LOG=info`；GET `/api/node/models/download/9223372036854775807`；对 EDL `/jsonrpc` 调用 `getGlobalStat` | debug 与 release 均返回 HTTP 404、`download_task_not_found`；EDL JSON-RPC 均返回 HTTP 200、`active: 0`，日志含 `edl JSON-RPC 服务已就绪`。结束服务进程树后，EDL 子进程均已退出。 | 通过 |
| `I-002` | 下载管理器集成 | 由 `U-004` 的 `RUST_LOG=info cargo test -p burncloud-download` 覆盖 | 同 `U-004`，测试套件通过，1 项按仓库标记 ignored。 | 通过 |
| `I-003` | 模型下载 HTTP 契约与 OpenAPI | `RUST_LOG=info` 下启动隔离服务；注册测试用户取得 JWT；请求 `/api-docs/openapi.json`，并带 JWT 发送非法 POST、GET、DELETE 请求 | 匿名 OpenAPI 请求返回 401，带 JWT 后返回 200。OpenAPI 集合路由只有 POST，`/{task_id}` 路由包含 GET/DELETE；响应 schema 与六个任务状态符合接口契约。非法 POST 返回 400 `invalid_download_request`；非法 GET/DELETE 均返回 400 `invalid_download_task_id`。修订后的路由断言全部通过。 | 通过 |
| `I-004` | `ArtifactPreparer` 集成 | 设置 `CARGO_BUILD_JOBS=1`、`RUST_LOG=info`；执行 `cargo test -p burncloud-node-runtime --lib`、`--test prepared_artifact`、`--test artifact_preparer_contracts_001` 及指定生命周期用例 | 分别 34、4、2、1 项通过，均 0 failed。 | 通过 |
| `I-005` | CI 矩阵与 Windows 发布 staging | PowerShell 按 `cd-release.yml` 复制 release 二进制、生成 ZIP 与 `install.bat`；检查 `ci-download-cross-platform.yml` 和 `cd-release.yml` | CI 与 release 矩阵均含 5 个目标平台。release ZIP 含 `burncloud.exe`、`edl.exe`；installer ZIP 含两者及 `install.bat`；脚本含复制两份可执行文件的命令。 | 通过 |
| `D-001` | debug/release 直接启动并自动提供 EDL | 同 `I-001`，分别使用独立 staging 和 SQLite 数据库，直接启动 debug/release 产物；请求不存在的下载任务并调用 EDL `getGlobalStat` | 两个 profile 均返回 HTTP 404 `download_task_not_found`；debug 与 release 的 EDL JSON-RPC 均返回 HTTP 200、`active: 0`，日志含 EDL 就绪记录。服务停止后 EDL 子进程退出。 | 通过 |
| `D-002` | ModelScope 下载及摘要校验 | `RUST_LOG=info` 下从 debug staging 启动隔离服务；注册测试用户取得 JWT；向 `http://127.0.0.1:58243/api/node/models/download` 发送流程文档中的完整 JSON，并每 3 秒轮询任务 | POST 返回 HTTP 202、`task_id=1`；状态到达 `downloading`、`verifying`、`succeeded`。响应和 SQLite 记录均为 338607424 bytes，`actual_sha256` 为 `0183050b0aa6a58c451fb558d3fdfa550c3dd6ba835561805778d30bdd79e44a`；`Get-FileHash -Algorithm SHA256` 对本地文件得到相同摘要。日志记录 EDL RPC 就绪、下载完成及校验成功。 | 通过 |
| `D-003` | 运行期路径变量不覆盖编译期 EDL 路径 | 在 `http://127.0.0.1:53400` 启动独立服务；`BURNCLOUD_EDL_PATH` 指向不存在的运行期路径；请求 `GET /api/node/models/download/9223372036854775807`，并调用该进程 EDL 的 `/jsonrpc` `getGlobalStat` | 服务启动并持有 EDL 子进程；最终复核得到 EDL JSON-RPC HTTP 200、`active: 0`，任务查询 HTTP 404。运行期变量没有阻止编译期 EDL 路径启动。 | 通过 |
| `D-004` | Windows ZIP 与 installer staging | PowerShell 按 `.github/workflows/cd-release.yml` 复制 release 二进制并创建 ZIP，读取归档条目并检查 `install.bat` | release ZIP 含 `burncloud.exe, edl.exe`；installer ZIP 含 `burncloud.exe, edl.exe, install.bat`；两条复制命令检查均为 `True`，修正本地数组比较表达式后所有断言通过。 | 通过 |

## 4. Cargo OUT_DIR 修复后的 Windows 增量复测

本轮修复 `build.rs` 对 Cargo `OUT_DIR` 父级数量的固定假设。此前记录的 15 个 Windows 场景仍以第 3 节结果为准；本次定向复测覆盖 debug/release 主程序构建、EDL 产物和下载管理器/API 测试。没有重跑真实 ModelScope 下载或 Node 生命周期黑盒场景。

增量复测环境为 Windows 11 10.0.26200.0、`x86_64-pc-windows-msvc`、rustc/cargo 1.98.1，完成时间为 2026-12-08 21:20（Asia/Shanghai）。

命令均在 PowerShell 中执行，并设置 `$env:CARGO_TARGET_DIR='C:\Users\34082\AppData\Local\Temp\burncloud-dev8-test-resources\cargo-target-windows'` 与 `$env:RUST_LOG='info'`；API 测试另设 `$env:CARGO_BUILD_JOBS='1'`。

| 场景 | 执行命令 / 操作 | 实际结果 | 结论 |
| --- | --- | --- | --- |
| 构建回归 | `cargo test -p burncloud-download --test build_artifact` | 1 passed；测试构建成功，当前 debug profile 下存在 `edl.exe`。 | 通过 |
| debug 构建 | `cargo build --bin burncloud`；检查 `$CARGO_TARGET_DIR\debug\burncloud.exe`、`$CARGO_TARGET_DIR\debug\edl.exe`；执行 `$CARGO_TARGET_DIR\debug\edl.exe --help` | 构建成功，主程序和 EDL 均存在；EDL 帮助命令退出码为 0。 | 通过 |
| release 构建 | `cargo build --release --bin burncloud`；检查 `$CARGO_TARGET_DIR\release\burncloud.exe`、`$CARGO_TARGET_DIR\release\edl.exe`；执行 `$CARGO_TARGET_DIR\release\edl.exe --help` | 构建成功，主程序和 EDL 均存在；EDL 帮助命令退出码为 0。构建输出含既有 `composer_key` 未使用和 linker stdout 警告。 | 通过 |
| 下载管理器全量测试 | `cargo test -p burncloud-download` | 单测 57 passed、1 ignored；新增构建产物集成测试 1 passed；错误来源集成测试 2 passed；公开接口集成测试 3 passed；doc-tests 29 passed。ignored 项需真实访问 Gitee Release。 | 通过 |
| 模型下载 API | `cargo test -p burncloud-server api::model_download::tests::` | 11 passed、0 failed、171 filtered。 | 通过 |
| 提交后静态检查 | `cargo fmt --all -- --check`；`cargo clippy -p burncloud-download --all-targets`；`git diff --check` | 三项均通过。 | 通过 |

本轮未测试 `build.rs` 的失败分支，也未在 Linux/macOS 执行；跨平台构建结果等待 PR CI。

## 5. 修复与环境处理

- `burncloud-server` 首次并行编译测试目标时，Windows 页面文件不足，rustc 报 LLVM out of memory，后续出现无效元数据错误。设置 `CARGO_BUILD_JOBS=1` 后重跑，编译完成并进入测试；这是已恢复的本机资源问题。
- 首次真实启动 harness 将 `BURNCLOUD_EDL_PATH` 作为空字符串传给子进程，得到 HTTP 500。改用显式移除该变量的 `ProcessStartInfo` 后，debug/release 均复测通过。
- 初次生成隔离 SQLite URL 时，PowerShell 变量插值未定界，debug/release 捕获尝试均导致服务提前退出。修正变量插值后，两个 profile 的场景均复测通过。
- 本次 D-002 初次启动时，隔离 SQLite URL 的 PowerShell 插值格式有误，服务未启动；修正为绝对正斜杠路径并界定查询参数变量后启动成功。此为本地测试环境配置问题，未修改业务代码。
- D-004 首次校验命令使用了不适合比较两个数组的 PowerShell 运算符，导致本地断言返回 false；改为排序后比较归档条目序列并复核同一 ZIP 后通过。归档文件本身与安装脚本均符合预期。
- `verify_artifacts.py` 首次运行因 Windows 控制台 GBK 编码无法输出 `✓` 而报 `UnicodeEncodeError`；设置 `PYTHONIOENCODING=utf-8` 后重跑，产物校验通过。
- 第 3 节原场景的环境修复未修改业务代码或测试代码；Cargo `OUT_DIR` 缺陷修复及新增回归测试见第 4 节。
- 用户要求保留临时产物；本轮未删除测试目录、日志、数据库、下载文件、staging 或归档。所有 BurnCloud 与 EDL 测试进程均已停止，进程检查为 0。

## 6. 测试资源与清理

| 资源 | 版本 / 地址 | 准备状态 |
| --- | --- | --- |
| Rust / Cargo | 1.98.1 | 已就绪 |
| EDL | `exquisite-download` 0.1.4 | debug/release 产物均成功生成 |
| SQLite | 每个 profile / HTTP 场景独立的临时数据库 | 已使用；D-002、D-003 数据库保留 |
| Windows 发布 staging | `C:\Users\34082\AppData\Local\Temp\burncloud-dev8-test-resources\retest-20261208-a\d004-windows-release-staging` | ZIP、installer 检查完成；临时产物按用户指示保留 |

- 所有本轮服务与 EDL 子进程均已结束；`burncloud` 和 `edl` 测试进程检查无残留。D-002、D-003、D-004 的临时目录、日志、数据库、下载文件及归档未删除，符合用户保留要求。
- 共享 Cargo 构建缓存与既有测试资源保留。
- macOS `.app` ad-hoc 签名步骤已记录在测试流程文档；本轮未执行。Linux/macOS 原生构建、下载及签名场景未执行。

### 2026-12-09 最终服务复核

对仍在运行的 debug、release 与无效运行期路径服务分别执行 JSON-RPC `getGlobalStat` 和任务查询：

| 服务 | 操作 | 实际结果 |
| --- | --- | --- |
| debug，`127.0.0.1:62824` | POST `http://127.0.0.1:64500/jsonrpc`，方法 `getGlobalStat`；GET `/api/node/models/download/9223372036854775807` | RPC `active: 0`；HTTP 404 |
| 无效运行期路径，`127.0.0.1:53400` | POST `http://127.0.0.1:59540/jsonrpc`，方法 `getGlobalStat`；GET `/api/node/models/download/9223372036854775807` | RPC `active: 0`；HTTP 404 |
| release，`127.0.0.1:54073` | POST `http://127.0.0.1:54086/jsonrpc`，方法 `getGlobalStat`；GET `/api/node/models/download/9223372036854775807` | RPC `active: 0`；HTTP 404 |

复核后停止 BurnCloud 进程 `14484`、`400`、`1688` 及其 EDL 子进程 `5948`、`6068`、`12104`；进程查询确认这六个 PID 均已退出。服务日志、数据库、下载文件、staging 和共享 Cargo 缓存均保留。
