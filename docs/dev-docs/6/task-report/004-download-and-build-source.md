# 004 下载并构建 aria2 源码

## 修改的信息

- 增加固定 aria2 1.37.0 源码归档地址及 `download_aria2_source`，在数据目录写入归档并返回其路径。
- 增加 `build_and_install_aria2`，调用 `tar` 解包，依序执行 `./configure` 和 `make`，复制生成的 `src/aria2c` 至目标路径并检查成品文件。
- 源码请求和写入错误沿用 `DownloadError`；解包、配置、编译、复制或成品检查失败返回 `ProcessError`。

## 修改的文件与文件内位置

- `crates/platform/storage/download-aria2/src/downloader.rs`：文件头部固定归档地址；依赖安装函数之后新增源码下载与构建安装函数。

## 检查结果

- 归档地址与版本为 aria2 1.37.0：通过代码核对。
- 解包、`configure`、`make`、安装复制与成品存在检查依次执行：通过代码核对。
- 各阶段失败映射到开发文档指定错误类别：通过代码核对。
- `cargo fmt --package burncloud-download-aria2`：通过。
- `cargo check -p burncloud-download-aria2`：通过。
- `cargo clippy -p burncloud-download-aria2 --all-targets`：通过；集成入口接入前有未使用代码警告。
- `cargo test -p burncloud-download-aria2`：通过，26 个单元测试、5 个集成测试与 1 个文档测试通过。
- 当前 Windows 主机未执行 macOS/Linux 的外部构建命令。
