# 805 增加跨平台下载构建 CI

## 修改的信息

- 为五个支持的系统/架构目标登记平台 EDL 文件名，并显式设置 `CARGO_TARGET_DIR`。
- 清理旧的下载 crate 构建产物后构建主程序；从唯一的 release `OUT_DIR` 验证匹配目标的 EDL，Unix 检查执行权限。
- 保留 Windows、Linux、macOS 共用的 `cargo test -p burncloud-download` 与 Node 下载相关测试命令；构建产物回归测试通过编译期 `BURNCLOUD_EDL_PATH` 使用相同逻辑。
- 未增加 `build.rs` 失败分支测试。

## 修改的文件与文件内位置

- `.github/workflows/ci-download-cross-platform.yml`：矩阵 EDL 文件名、Cargo target 目录、release EDL 产物验证及原有跨平台测试步骤。

## 检查结果

- 验收：矩阵覆盖 Linux x86_64/ARM64、Windows x86_64、macOS x86_64/ARM64；测试命令在各系统一致，平台差异限于文件名和 Unix 执行权限。静态核对通过。
- `git diff --check`：通过。
- 本地未安装 `actionlint` 或 YAML 解析器，GitHub Actions 工作流语法尚未由 CI runner 验证；测试未在编码阶段运行。
- 关键日志检查：本任务仅修改 CI 工作流，不处理运行时敏感信息。
