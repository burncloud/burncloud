# 806 在正式发布资产中打包 EDL

## 修改的信息

- 为发布构建显式设置 `CARGO_TARGET_DIR`，清理旧的 `burncloud-download` 构建输出后再构建，避免从过期 fingerprint 收集 EDL。
- 从对应 release 构建目录中唯一的 `burncloud-download` `OUT_DIR` 收集目标 EDL，与主程序一起组装平台资产。
- 保持 Linux 执行权限检查及 Windows ZIP/安装目录中的 `edl.exe`。
- 将 macOS `.app/Contents/MacOS/` 内主程序与 EDL 均改为 ad-hoc 签名，并验证两份二进制和 bundle 的签名。
- 移除 Developer ID 证书与凭据依赖。

## 修改的文件与文件内位置

- `.github/workflows/cd-release.yml`：全局构建环境、release 构建前清理、Unix/Windows EDL 收集与打包、macOS 签名步骤。

## 检查结果

- 验收：发布矩阵覆盖五个支持目标；Unix 和 Windows 仅接收匹配 target 构建产物中的唯一 EDL；macOS 主程序与 EDL 同处 bundle 并使用 ad-hoc 签名命令。静态核对通过。
- `git diff --check`：通过。
- 本地环境没有 `actionlint`；工作流尚未在对应 GitHub runner 执行。未运行测试。
- 关键日志检查：本任务只修改 CI/CD 配置，不处理运行时敏感信息。
