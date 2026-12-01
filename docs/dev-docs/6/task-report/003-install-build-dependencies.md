# 003 安装平台构建依赖

## 修改的信息

- 增加 `install_build_dependencies`，按 Homebrew、apt、dnf 路线传入开发文档登记的固定依赖包名。
- 增加 `execute_package_install`，以参数数组调用包管理器；Homebrew 直接以当前用户运行，apt/dnf 通过 `pkexec` 请求图形授权。
- 包管理器启动失败或返回非成功退出码时，返回 `ProcessError`；Windows ZIP 路线不会调用包管理器。

## 修改的文件与文件内位置

- `crates/platform/storage/download-aria2/src/downloader.rs`：Windows 下载流程之后新增依赖选择和命令执行函数。

## 检查结果

- Homebrew、apt、dnf 依赖列表与开发文档逐项一致：通过代码核对。
- Linux 提权仅使用 `pkexec`，Homebrew 命令未使用 `sudo`：通过代码核对。
- 命令启动错误和非成功退出状态返回 `ProcessError`：通过代码核对。
- `cargo fmt --package burncloud-download-aria2`：通过。
- `cargo check -p burncloud-download-aria2`：通过。
- `cargo clippy -p burncloud-download-aria2 --all-targets`：通过；平台流程接入前有未使用代码警告。
- `cargo test -p burncloud-download-aria2`：通过，26 个单元测试、5 个集成测试与 1 个文档测试通过。
