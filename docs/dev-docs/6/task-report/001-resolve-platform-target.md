# 001 解析平台目标

## 修改的信息

- 在 `downloader.rs` 增加私有 `BuildRoute`、`Architecture` 与 `Aria2Target`，对应任务设计中的平台路线、架构和路径值。
- 增加 `resolve_aria2_target`，按 Windows、macOS、Linux 的目录约定构造目标；拒绝不支持的 CPU 架构、平台和发行版，或无法读取所需平台信息 / 用户主目录的情况。
- Linux 发行版信息从 `/etc/os-release` 的 `ID` 与 `ID_LIKE` 读取，支持 Ubuntu/Debian 系及 Fedora 系路线。

## 修改的文件与文件内位置

- `crates/platform/storage/download-aria2/src/downloader.rs`：文件头部，平台类型与目标解析函数。

## 检查结果

- 平台路线和目标路径按已定稿开发文档逐项核对：通过。
- 不支持的架构、发行版以及缺少平台信息或主目录会返回 `ConfigError`：通过代码路径核对。
- 结构体仅持有路径值，不实现删除路径目标的析构行为：通过代码核对。
- `cargo fmt --package burncloud-download-aria2`：通过。
- `cargo check -p burncloud-download-aria2`：通过（当前 Windows x86_64 目标）。
- `cargo clippy -p burncloud-download-aria2 --all-targets`：通过；报告新平台类型在后续集成任务接入前暂未使用的警告。
- `cargo test -p burncloud-download-aria2`：通过，26 个单元测试、5 个集成测试与 1 个文档测试通过。
- macOS 与 Linux 目标未在本机执行交叉编译。
