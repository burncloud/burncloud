# 802 实现 EDL 运行时解析与启动

## 修改的信息

- 移除运行时读取用户环境变量 `BURNCLOUD_EDL_PATH` 的逻辑，改用 `env!` 编译进下载 crate 的 EDL 文件路径。
- 按编译期文件、`current_exe` 同目录、`PATH` 顺序检查候选；所有来源失败时汇总路径与失败原因。
- 校验候选是普通文件、文件名符合当前平台约定，并在 Unix 上具有执行权限。
- 构建脚本不再导出旧 debug/release 目录变量。
- 更新路径解析回归用例，覆盖候选优先级、无 `PATH` 启动路径、失败诊断与平台文件名规则。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/executor.rs`：`COMPILED_EDL_PATH`、`find_edl_executable`、`resolve_edl_executable`、`resolve_edl_executable_with`、`validate_edl_candidate`。
- `crates/platform/storage/download/tests/support/executor_paths.rs`：路径来源与候选校验回归用例。
- `crates/platform/storage/download/build.rs`：移除旧的 debug/release 路径编译期变量。

## 检查结果

- 验收：运行时不读取 `BURNCLOUD_EDL_PATH`；候选顺序、失败继续搜索、完整诊断、Windows/Unix 文件名和 Unix 执行权限均已实现。通过静态检查。
- `cargo fmt --all`：通过。
- `cargo check --tests -p burncloud-download`：通过，测试目标已编译；未运行测试。
- 关键日志检查：解析错误保留在 `DownloadError::Executor` 错误链中，调用边界可输出完整错误；未记录敏感信息。
