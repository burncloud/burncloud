# 806 在正式发布资产中打包 EDL

## 修改的信息

- 发布构建覆盖 Linux x86_64、Linux ARM64、Windows x86_64、macOS x86_64 和 macOS ARM64，并在对应平台 runner 上构建主程序及其依赖的 EDL。
- 发布前校验 Rust host target 与矩阵 target 一致，并检查对应平台的主程序和 EDL 产物；Unix runner 还检查 EDL 执行权限。
- Linux ZIP 归档同时包含 `burncloud` 与 `edl` 并保留 Unix 执行位；Windows target 归档和安装包目录同时包含 `burncloud.exe` 与 `edl.exe`，安装脚本会复制两者。
- macOS 将主程序和 `edl` 一起复制到 `.app/Contents/MacOS/`，使用 GitHub Secrets 中的 Developer ID 证书和密码分别签名两个二进制及 `.app`，验证签名成功后再生成归档。凭据缺失、证书无效或签名验证失败都会使发布构建失败。

## 修改的文件与文件内位置

- `.github/workflows/cd-release.yml`
  - 第 78 行：五平台发布矩阵。
  - 第 136 行：构建主程序和 EDL；第 139、148 行：校验 target、文件名及 Unix 执行权限。
  - 第 202 行：导入受保护的 Developer ID 凭据并签署 macOS 二进制与 bundle。
  - 第 236、242、248 行：生成 macOS、Linux 和 Windows 发布归档及安装包。
  - 第 277、294 行：上传并汇总各平台发布资产。
- `docs/dev-docs/8/task-report/806-package-edl-in-releases.md`
  - 本任务报告。

## 检查结果

- 发布 target 覆盖五种已确认平台；各 runner 在构建后验证实际 Rust host target 与矩阵 target 匹配。通过静态检查。
- Linux EDL 以可执行文件复制并放入 ZIP；Windows 主程序与 `edl.exe` 均进入 target 归档和安装目录。ZIP 由 Unix `zip` 工具从可执行源文件生成以保留权限。通过静态检查。
- macOS `.app/Contents/MacOS/` 包含两个二进制；签名步骤在复制后执行，使用受保护的 Developer ID Secrets，并在归档前验证两个二进制及 bundle 签名。通过静态检查。
- `go run github.com/rhysd/actionlint/cmd/actionlint@latest -ignore 'label "macos-15-intel" is unknown' .github/workflows/cd-release.yml`：通过。忽略项仅是 actionlint 的 runner 标签目录未识别该 Intel 标签；工作流其余 YAML、表达式和 action 配置均通过检查。
- `git diff --check -- .github/workflows/cd-release.yml`：通过。
- 日志检查：本任务不编写 Rust 代码，不属于关键 Rust 任务；日志规范不适用。签名脚本不输出证书内容或密码。
- 未运行构建或发布任务；Developer ID Secrets 只能在 GitHub Actions 环境中验证。
