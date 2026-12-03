# 002 准备 Windows 下载流程

## 修改的信息

- 增加同步 `create_download_client`，创建 30 秒超时的 HTTP 客户端。
- 增加异步 `download_windows_aria2`，依次尝试既有主 / 备用下载源，调用既有下载与 ZIP 解压函数，并检查目标 `aria2c.exe` 为文件后返回目标路径。
- 保留现有 `download_file` 的请求、HTTP 状态、响应读取和文件写入错误映射；主备源均失败时返回包含两侧错误的 `DownloadError`。

## 修改的文件与文件内位置

- `crates/platform/storage/download-aria2/src/downloader.rs`：`download_aria2` 之后新增客户端构造和 Windows 准备函数；原有下载与解压函数保持原位。

## 检查结果

- 客户端设置 30 秒超时：通过代码核对。
- 主源失败时尝试备用源，随后解压并检查 `aria2c.exe`：通过代码核对。
- 请求、响应、写入、解压与成品校验错误均返回 `DownloadError`：通过代码核对。
- `cargo fmt --package burncloud-download-aria2`：通过。
- `cargo check -p burncloud-download-aria2`：通过。
- `cargo clippy -p burncloud-download-aria2 --all-targets`：通过；平台流程接入前有未使用代码警告。
- `cargo test -p burncloud-download-aria2`：通过，26 个单元测试、5 个集成测试与 1 个文档测试通过。
