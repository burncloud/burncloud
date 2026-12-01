# 005 集成 aria2 准备流程

## 修改的信息

- `download_aria2` 保持 `Aria2Result<PathBuf>` 公有签名，调用 `resolve_aria2_target` 解析当前平台目标，再委派给 `prepare_aria2`。
- `prepare_aria2` 创建目标数据目录后检查目标文件；目标已存在时立即返回，不创建下载客户端。
- Windows 缺少目标文件时走 ZIP 下载与解压；macOS/Linux 缺少目标文件时依次安装构建依赖、下载源码并构建安装。
- `download_aria2` 的中文公开文档补充用途、示例和首次准备所需的网络/系统依赖说明。
- 新增独立集成测试，使用临时 home 下的缓存文件验证公开入口复用现有 aria2 文件。

## 修改的文件与文件内位置

- `crates/platform/storage/download-aria2/src/downloader.rs`：`download_aria2`、新增私有 `prepare_aria2`、`Aria2Target` 与跨平台 `BuildRoute`。
- `crates/platform/storage/download-aria2/tests/download_aria2_contract.rs`：新增缓存复用集成测试。
- `docs/dev-docs/6/task-report/005-integrate-aria2-preparation.md`：本任务报告。

## 检查结果

- 保留 `download_aria2() -> Aria2Result<PathBuf>` 签名及 `Aria2Manager::download_and_setup` 调用关系：通过。
- 目标解析失败沿用 `CONFIG_ERROR`；目录、下载或解压错误沿用 `DOWNLOAD_ERROR`；依赖安装、源码解包、构建或安装错误沿用 `PROCESS_ERROR`：通过代码路径检查。
- 缓存文件存在时直接返回且不进入下载或安装路线：通过代码路径检查与集成测试。
- Windows 使用 ZIP 路线；macOS/Linux 按依赖安装、源码下载、构建安装顺序处理：通过代码路径检查。
- `cargo fmt --package burncloud-download-aria2`：通过。
- `cargo clippy -p burncloud-download-aria2 --all-targets`：通过。
- `cargo test -p burncloud-download-aria2`：通过；26 个单元测试、6 个集成测试、2 个文档测试均通过。
