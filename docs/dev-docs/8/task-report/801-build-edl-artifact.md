# 801 构建并发布匹配目标的 EDL

## 修改的信息

- 移除从 `OUT_DIR` 反推 Cargo target/profile 目录的逻辑；构建脚本将目标 EDL 复制到 `OUT_DIR`，并将文件路径写入编译期 `BURNCLOUD_EDL_PATH`。
- 在版本和 target 隔离的安装根目录检查 `bin/<filename>`；缓存文件存在时跳过 `cargo install`，缓存未命中时沿用固定版本安装流程。
- 将产物回归测试改为直接读取编译期 EDL 文件路径，并验证平台文件名、文件存在性及 Unix 执行权限。
- 为保持本任务提交可编译，暂时保留旧解析器所需的 debug/release 常量并令其指向 `OUT_DIR`；任务 802 会切换到编译期文件路径优先解析并移除这两个过渡常量。

## 修改的文件与文件内位置

- `crates/platform/storage/download/build.rs`：`main`、`install_edl` 和旧 profile 路径推导逻辑。
- `crates/platform/storage/download/tests/build_artifact.rs`：`compiled_edl_path_points_to_the_target_executable`。

## 检查结果

- 验收：支持目标映射与安装参数未变；安装缓存命中时可提前返回；EDL 发布至 `OUT_DIR` 并将文件路径烘焙到编译期；测试读取同一编译期路径。通过。
- `cargo fmt --all`：通过。
- `cargo check --tests -p burncloud-download`：通过，包含构建脚本、库和测试目标编译；未运行测试。
- 关键日志检查：本任务为一次性构建脚本和路径选择逻辑，不属于需补充 `tracing` 的服务生命周期日志场景；未记录敏感信息。
