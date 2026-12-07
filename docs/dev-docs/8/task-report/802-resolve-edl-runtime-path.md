# 802 任务报告：EDL 运行时路径解析与启动接入

## 修改的信息

- `find_edl_executable` 优先验证 `BURNCLOUD_EDL_PATH`；配置路径无效或为空时返回包含路径和原因的执行器错误，不触发自动搜索。
- 未设置显式路径时，按进程可执行文件目录、构建期烘焙的 workspace `debug`、workspace `release`、`PATH` 的顺序搜索。Cargo 输出目录使用 `env!` 编译期常量读取，不依赖 Cargo 运行期变量。
- 新增候选失败记录并汇总所有已检查路径及失败原因；未设置或没有可搜索目录的 `PATH` 也会出现在诊断中。
- 候选必须是普通文件；Windows 仅接受 `.exe` 后缀，Unix 文件必须有执行位。自动候选采用当前平台文件名，显式路径可使用自定义文件名。
- `EdlProcessConfig::new` 已将解析结果传入现有配置对象，`ExecutorRuntime::start` 继续用该路径启动 EDL 并等待 JSON-RPC 就绪；未改变现有启动失败清理流程。

## 修改的文件与文件内位置

- `crates/platform/storage/download/src/executor.rs`
  - 平台文件名与 workspace 编译期路径常量：第 31 行起。
  - `find_edl_executable`、显式路径验证及自动搜索：第 113 行起。
  - `resolve_edl_executable_with`：第 150 行起，按优先级验证候选并聚合诊断。
  - `validate_edl_candidate`：第 220 行起，验证普通文件、Windows 后缀及 Unix 执行权限。
  - `ExecutorRuntime::start`：第 274 行起，继续启动 `EdlProcessConfig` 选中的路径。
  - 测试模块声明：第 457 行起。
- `crates/platform/storage/download/tests/support/executor_paths.rs`
  - 显式路径无回退、搜索优先级、PATH 诊断及平台文件校验用例：第 37 行起。

## 检查结果

- 验收：显式路径、自动来源优先级、无效候选继续搜索、完整失败诊断、PATH 未设置诊断及平台可执行校验均已实现。
- 验收：EDL 选定路径仍进入原有子进程启动和 JSON-RPC 就绪流程；启动或就绪失败的清理逻辑未改变。
- 检查：`cargo fmt --manifest-path crates/platform/storage/download/Cargo.toml -- --check` 通过。
- 检查：`cargo check -p burncloud-download` 通过。
- 检查：`cargo clippy -p burncloud-download --all-targets` 通过，包含新增测试代码的静态编译。
- 检查：`git diff --check` 通过。
- 测试：未运行测试或 `cargo run`；implementer 阶段只执行编译和静态检查。
- 平台覆盖：本机 Windows x86_64 分支已静态编译；Unix 执行权限分支留待后续跨平台 CI 任务验证。
- 日志检查：解析失败通过现有 `DownloadError::Executor` 保留路径与原因，由现有服务边界记录；诊断不包含令牌或凭据。
