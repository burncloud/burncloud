# 801 任务报告：构建并发布匹配目标的 EDL

## 修改的信息

- 新增 `burncloud-download` 构建脚本，按 Cargo target 映射受支持平台的 EDL 文件名，并调用固定版本 `exquisite-download` 安装流程。
- 将嵌套 `cargo install` 的 `CARGO_TARGET_DIR` 放入构建脚本专属安装目录，避免与外层 Cargo 共用构建锁。
- 从 Cargo `OUT_DIR` 的祖先中定位 `build` 目录，再由其父级识别 Cargo profile；crate 名与 fingerprint 层数不影响 target/profile 输出目录推导。将当前 profile 的 EDL 发布到主程序并列目录，并输出编译期 debug/release 路径。
- 安装、输出目录解析、复制及 Unix 执行权限设置失败时，以包含操作原因的构建错误终止。

## 修改的文件与文件内位置

- `crates/platform/storage/download/build.rs`
  - `main`：第 45–78 行，协调构建期环境读取、目标路径解析、EDL 安装/发布及编译期路径输出。
  - `target_edl_filename`：第 80–94 行，支持 Linux x86_64/ARM64、Windows x86_64、macOS x86_64/ARM64。
  - `profile_output_dir`：第 96–125 行，从 `OUT_DIR` 祖先定位 `build`，并保留 Cargo 选定的 target 输出目录。
  - `install_edl`：第 127–175 行，隔离安装固定版本 EDL 并校验预期文件。
  - `publish_edl`：第 177–208 行，发布平台命名的 EDL，并在 Unix 上设置执行权限。
- `crates/platform/storage/download/tests/build_artifact.rs`
  - `edl_is_published_to_the_active_cargo_profile_directory`：独立集成回归用例，检查当前 Cargo profile 下的 EDL 文件及 Unix 执行权限。

## 检查结果

- 验收：支持目标映射包含文档指定的五种系统/架构组合；本机 Windows x86_64 构建通过。Linux 与 macOS 目标需由后续跨平台 CI 任务验证，本机未执行这些平台构建。
- 验收：`cargo check -p burncloud-download` 通过，生成 `target/debug/edl.exe`。
- 验收：`cargo check -p burncloud-download --release` 通过，生成 `target/release/edl.exe`。
- 验收：构建脚本输出的编译期目录分别为 `target/debug` 和 `target/release`；`cargo check -p burncloud` 通过，且依赖树确认主程序会传递构建 `burncloud-download`。
- 验收：目标名与构建错误处理已静态核对；未模拟安装失败、复制失败或 Unix 权限失败。
- 检查：`cargo fmt --manifest-path crates/platform/storage/download/Cargo.toml -- --check` 通过。
- 检查：`cargo clippy -p burncloud-download` 通过。
- 检查：`git diff --check` 通过。
- 回归修复：CI 原生 runner 的 `OUT_DIR` 为 `target/release/build/burncloud-download/<fingerprint>/out`；旧实现因固定父级数量无法识别 profile 并终止构建。现改为沿祖先查找最近的 `build` 目录。
- 回归测试：Windows x86_64 设置 `RUST_LOG=info` 后执行 `cargo test -p burncloud-download --test build_artifact`，1 passed；验证 EDL 已发布到当前 debug profile 目录。
- 检查：`cargo fmt --all` 与 `cargo clippy -p burncloud-download --all-targets` 通过。
- 日志检查：本任务是 Cargo 编译期构建脚本，不处理服务生命周期、业务状态或运行时请求。构建失败通过带上下文的 `BuildError` 和 Cargo 构建错误输出；未记录运行时数据或敏感信息。

## 后续回归修复（2026-12-09）

### 修改的信息

- 修正构建产物集成测试定位 Cargo profile 的方式。测试从 `current_exe()` 路径由近到远遍历祖先目录，选择第一个名称为 `debug` 或 `release` 的目录，不再依赖固定父目录层数。
- 保留 Windows `edl.exe`、Unix `edl` 和 Unix 执行权限检查。

### 修改的文件与文件内位置

- `crates/platform/storage/download/tests/build_artifact.rs`
  - `edl_is_published_to_the_active_cargo_profile_directory`：从测试可执行文件祖先中定位 profile，并在无法定位时输出可执行文件路径。

### 检查结果

- `cargo fmt --all`：通过。
- `cargo clippy -p burncloud-download --all-targets`：通过。
- 回归测试未在编码阶段运行，按阶段流程留待测试阶段执行。
- 日志检查：本次仅调整测试路径解析，不涉及运行时服务、业务状态或敏感信息。
