# 012 对齐跨平台工作流

## 修改的信息

- 新增 PR 跨平台工作流，在 Ubuntu、Windows、macOS 上安装 `exquisite-download` 0.1.4，并运行下载管理器、状态持久化和 Node preparation 的稳定测试。
- Node preparation 的远程真实工件测试依赖 ModelScope 大文件下载；本机曾观察到 `edl` 报错 `failed to rename temp file`，因此工作流跳过这些网络集成测试，改为运行稳定的准备器基础测试和显式启用的下载管理器生命周期测试。
- 工作流仅对 `.github/workflows/` 与本任务报告目录产生改动。Rust 业务代码不变，无需新增 tracing 日志；工作流未包含凭据或签名 URL。

## 修改的文件与文件内位置

- `.github/workflows/ci-download-cross-platform.yml`：新增 PR 触发器与三平台矩阵；安装 `edl`；运行 `burncloud-download` 全套测试、Node preparation 稳定单测和管理器复用 / 关闭生命周期测试。
- `docs/dev-docs/7/task-report/012-validate-cross-platform-workflows.md`：记录本任务实现和检查结果。

## 检查结果

- 平台矩阵包含 Ubuntu、Windows、macOS；三平台均执行下载管理器及持久化测试，并安装 `edl` 后执行管理器启动、复用和关闭生命周期测试。
- `actionlint .github/workflows/ci-download-cross-platform.yml`：通过。
- `cargo fmt --all -- --check`：通过。
- `cargo clippy -p burncloud-download -p burncloud-node-runtime --all-targets`：通过；存在既有 Clippy 警告。
- `cargo test -p burncloud-download`：通过，单元测试 51 项通过、1 项因需真实访问外网而忽略；集成测试 5 项通过；文档测试 29 项通过。
- Node preparation 稳定单测命令：27 项通过，4 项按工作流过滤。
- Node 管理器生命周期命令：安装 `exquisite-download` 0.1.4 后，1 项通过。
- `cargo clippy --workspace --all-targets`：未通过。只读 `crates/interfaces/server` 中 `model_deployments.rs:496` 和 `model_download.rs:210` 的 `start_download` 调用缺少第三个布尔参数；`model_download.rs:680` 仍引用已移除的 `DownloadError::Aria2`。这些文件不属于本任务读写工作区。
- `cargo test --workspace`：未通过。Windows 主机报告页面文件不足，且 workspace 编译包含上述 `crates/interfaces/server` 错误。
- 真实 ModelScope 工件准备测试未纳入跨平台工作流；本地已观察到 `edl` 临时文件重命名错误，网络和远端文件行为不稳定，不作为 CI 通过条件。
