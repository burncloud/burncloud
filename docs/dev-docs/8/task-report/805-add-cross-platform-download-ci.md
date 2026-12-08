# 805 增加跨平台下载构建 CI

## 修改的信息

- 将 PR 下载构建矩阵扩为五个原生 target：Linux x86_64/ARM64、Windows x86_64、macOS x86_64/ARM64；缓存键按 target 区分，避免不同架构共享构建缓存。
- CI 安装对应 Rust target 后构建 `burncloud` release 主程序，由下载 crate 的构建脚本同时生成配套 EDL，不再提前通过全局 `cargo install` 提供 EDL。
- 构建后校验 Rust host target 与矩阵 target 一致、主程序和 EDL 文件存在；Unix 校验 `edl` 可执行，Windows 校验文件名为 `edl.exe`。
- 保留工作流原有的下载管理器和 Node 生命周期测试步骤，供 PR CI 执行。

## 修改的文件与文件内位置

- `.github/workflows/ci-download-cross-platform.yml`
  - 第 19 行：五 target 原生 runner 矩阵。
  - 第 46 行：按 target 隔离 Cargo 缓存。
  - 第 67 行：构建主程序并触发 EDL 构建；第 70、79 行：验证 host target、产物名称与 Unix 执行权限。
  - 第 94 行起：保留已有下载管理器和 Node 生命周期测试步骤。
- `docs/dev-docs/8/task-report/805-add-cross-platform-download-ci.md`
  - 本任务报告。

## 检查结果

- CI 覆盖 Linux x86_64、Linux ARM64、Windows x86_64、macOS x86_64 和 macOS ARM64。通过矩阵静态检查。
- 每个 runner 构建 `burncloud` release 主程序并校验实际 host target、主程序及配套 EDL；Windows 校验 `edl.exe`，Unix 校验 `edl` 执行权限。通过工作流静态检查。
- `go run github.com/rhysd/actionlint/cmd/actionlint@latest -ignore 'label "macos-15-intel" is unknown' .github/workflows/ci-download-cross-platform.yml .github/workflows/cd-release.yml`：通过。忽略项仅是 actionlint 的 runner 标签目录未识别该 Intel 标签。
- `git diff --check -- .github/workflows/ci-download-cross-platform.yml .github/workflows/cd-release.yml`：通过。
- 未在 implementer 本地执行测试；原有测试步骤保留在 PR 工作流中。
- 日志检查：本任务只修改 CI 配置，不编写 Rust 代码；关键任务日志检查不适用。
