# 010 实现 Node 工件准备与摘要校验

## 修改的信息

- 为 `ArtifactPreparerLifecycle` 增加 `closing` 状态和关闭完成通知。准备请求共享一个下载管理器；最后一个请求取出管理器后执行关闭，首次失败记录日志并重试一次。重试仍失败时查询子进程状态；确认子进程已退出且生命周期状态一致时忽略关闭错误，否则返回 `PrepareFailed`。
- 关闭期间到达的新请求等待通知后再获取管理器。准备操作和关闭同时失败时保留准备错误；准备成功但关闭失败时返回关闭错误。
- 工件下载改用 `start_download(url, "models", true)`，按稳定 `task_id` 调用 `wait_for_task` 获取最终路径。
- 文件按块读取，在同一次读取中计算请求算法摘要和 SHA-256。对 `Verifying` 任务持久化校验成功或失败及实际 SHA-256；历史 `Succeeded` 任务只复验，不改写旧终态。
- 摘要不匹配时持久化失败、删除失配文件并进行一次全新下载。再次不匹配时删除新文件并返回空路径的 `Failed` 回执。
- 生命周期、下载状态和关闭重试均记录 `tracing` 日志；来源与下载错误日志仅保留错误类别和稳定任务 ID，不记录完整 URL 或查询参数。

## 修改的文件与文件内位置

- `crates/platform/node/src/preparation/artifact_preparer.rs`：`ArtifactPreparerLifecycle`、`acquire_manager`、`release_manager`、`shutdown_manager` 与关闭重试辅助函数、`download_artifact`、`verify_file_digest`、`prepare_with_manager` 及校验状态持久化方法。
- `crates/platform/node/tests/support/artifact_preparer_digest.rs`：校验五种算法的流式摘要结果，并断言同次读取得到的 SHA-256。
- `crates/platform/node/tests/support/artifact_preparer_lifecycle.rs`：覆盖初始关闭状态、关闭期间等待，以及最后一个引用释放后生命周期状态复位。
- `crates/platform/node/tests/support/artifact_preparer_prepare.rs`：适配稳定下载句柄与异步管理器关闭。

## 检查结果

- 验收：仅接受 `ArtifactSource` 支持的来源；失败回执清空路径；摘要读取流式计算两类摘要；摘要不匹配只重试一次，删除失败文件后不返回其路径。
- 验收：并发请求共享管理器；关闭期间的新请求等待；最后一个引用释放时关闭管理器，失败时最多重试一次并检查子进程状态；准备错误优先于关闭错误。
- `cargo fmt --all`：通过。
- `cargo clippy -p burncloud-node-runtime --all-targets`：通过。依赖的 `burncloud-download` 仍报告已有 lint 警告。
- `cargo test -p burncloud-node-runtime`：27 项通过，4 项真实执行器测试失败。当前 Windows 环境没有 `edl` 可执行文件，失败均在子进程启动时报 `program not found`；新加的关闭等待测试、双摘要测试均通过。
- 定向测试 `cargo test -p burncloud-node-runtime --lib verifies_all_algorithms_over_multiple_read_chunks`：通过。
- `cargo clippy --workspace --all-targets -j 2` 与 `cargo test --workspace -j 2`：均被只读工作区 `crates/interfaces/server` 中的既有 API 调用阻塞，包括两个 `start_download` 调用缺少第三个参数，以及旧测试引用已删除的 `DownloadError::Aria2`。未修改该只读目录。
- 日志检查：生命周期启动、关闭和失败重试均有结构化日志；来源和下载任务错误只记录类别，未记录 URL、摘要或凭据。

## 追加符合性修复

- `ArtifactSource::parse` 收窄为契约要求的 `&str` 参数；摘要计算得到的 SHA-256 按持久化约定写入 `sha256:<hex>`。
- 按 ArtifactPreparer 公开契约，摘要校验不匹配及无法确认的已下载工件均清理文件并返回空路径 `Failed` 回执；来源、下载或文件读写 / 删除错误仍返回 `PrepareFailed`。
- 更新 Node README、`artifact_source` 调用测试（覆盖全部四个允许主机及拒绝子域名）及根级公开导出 / 来源解析签名断言。
- 验证：来源解析与公开契约集成测试 7 项通过；Node 稳定单测 27 项通过；管理器生命周期测试 1 项通过；`cargo clippy -p burncloud-node-runtime --all-targets` 与格式化通过。
- 平台核对：当前 Windows 本机的定向测试通过；Linux 与 macOS 由跨平台 workflow 矩阵覆盖，尚无本轮远端矩阵运行结果。

## 追加符合性修复

- 摘要结果无法持久化时，删除工件并返回空路径 `Failed` 回执；摘要不匹配即使失败状态写入失败，也会清理首个文件并按契约尝试一次全新下载。
- `prepare` 在准备已得到回执但管理器关闭失败时记录关闭错误并保留回执；准备与关闭同时失败时仍保留准备错误。同步更新 `ArtifactPreparation::prepare`、`ArtifactPreparer::prepare` 的 rustdoc 和 Node README，以符合公开错误边界。
- `crates/platform/node/tests/support/artifact_preparer_error_handling.rs` 覆盖摘要持久化失败清理文件并返回失败回执、关闭错误不覆盖准备回执，以及准备错误优先级。
- 修复 `crates/interfaces/server/src/api/model_deployments.rs` 与 `model_download.rs` 对新版 `start_download` 的调用；两处均启用校验流程，并在 `model_download.rs` 映射当前的 `DownloadError::Executor`。扩展其独立测试。
- 以上服务层调用属于此前因接口升级而遗留的编译错误；本轮按用户要求补齐，先前报告的“未修改只读目录”状态已解除。
- 回归测试：`cargo test -p burncloud-download -j 2` 通过（51 项单测、1 项真实外网用例忽略，集成测试与 doc-tests 通过）；Node 稳定用例 30 项通过，管理器生命周期专项 1 项通过；`cargo test -p burncloud-server` 通过。
- `cargo fmt --all`、`cargo clippy --workspace --all-targets -j 2`：通过；Clippy 保留下载模块与 `prepare_with_manager` 的既有复杂度警告。
- `cargo test --workspace -j 2`：失败于 3 个 Node 真实 `edl` 下载用例。两个用例复用了 `edl` 默认下载目录中指向先前构建目录的状态文件，导致最终路径不一致；摘要重试用例报告临时文件重命名失败，并且测试数据库清理由于连接仍占用而失败。其余 Node 单测 31 项通过。
- 平台核对：本机 Windows 稳定用例与管理器生命周期通过；工作流包含 Ubuntu、Windows、macOS 矩阵。远程真实下载用例被工作流过滤，Linux / macOS 实机结果尚未取得，因此不据此宣称三平台真实下载已验证。
- 复审修复：摘要文件打开或读取失败时，先尽力持久化失败状态，再删除未验证文件并返回原始准备错误；删除失败时把清理错误附加到返回错误。新增独立回归用例覆盖验证错误后的文件清理。
- 本轮检查：`cargo fmt --all` 与 `cargo clippy --workspace --all-targets -j 2` 通过；`cargo test -p burncloud-node-runtime --lib -j 2` 为 32 项通过、3 项真实 `edl` 下载失败。失败分别为默认下载目录中的旧任务路径、`failed to rename temp file`，并伴随测试数据库文件仍被占用；新增读取失败清理回归用例通过。Linux / macOS 仍待远端矩阵实际运行确认。
- 公开契约对齐：摘要结果无法持久化时清理工件并返回空路径 `Failed` 回执；摘要不匹配仍执行一次全新下载。管理器关闭失败经一次重试和状态核查后记录日志，并保留工件准备回执，避免向调用方暴露契约未列出的错误类型。
- 回归覆盖：持久化失败清理后返回空路径失败回执；关闭错误不覆盖 `Verified` 或 `Failed` 回执；准备错误仍优先于关闭错误。

## 本轮修复与复审

- 重新对照公开 ArtifactPreparer 契约，修正公开错误边界：摘要结果持久化失败时删除工件并返回空路径 `Failed`；摘要不匹配仍执行一次全新下载；管理器关闭失败经重试和子进程检查后记录日志，不覆盖准备回执。
- `cargo fmt --all -- --check`、`cargo clippy -p burncloud-node-runtime --all-targets -j 2` 通过；Clippy 仅报告已有复杂度和未使用方法警告。
- Node 稳定单测 32 项、公开接口集成测试 2 项、doc-tests 50 项通过。全量 Node 测试另有 3 个单测与 5 个集成测试失败，均触发 Windows `edl` 的 `failed to rename temp file` 或复用旧任务路径，之后 SQLite 测试文件仍被占用；这些真实远程工件用例未纳入跨平台 workflow。
- 平台审查：Node preparation 使用跨平台 Tokio 文件 API；跨平台 workflow 配置 Ubuntu、Windows、macOS 矩阵，并分别安装 `edl`。本机仅有 Windows target，未取得 Linux / macOS 实际运行结果；因此确认有三平台执行配置，不把它表述为三平台真实工件下载已通过。
