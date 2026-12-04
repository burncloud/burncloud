param(
    [ValidateSet('server', 'router', 'client')]
    [string]$Mode
)

$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    throw '此脚本仅用于 Windows；Linux 和 macOS 请直接运行 cargo run。'
}

$programFilesX86 = ${env:ProgramFiles(x86)}
$vswhere = Join-Path $programFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'

function Find-MsvcInstallation {
    if (-not (Test-Path -LiteralPath $vswhere)) {
        return $null
    }

    $installPaths = @(
        & $vswhere -latest -products '*' -requires 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' -property installationPath 2>$null
    )

    foreach ($installPath in $installPaths) {
        $linkerPattern = Join-Path $installPath 'VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe'
        $linker = Get-ChildItem -Path $linkerPattern -File -ErrorAction SilentlyContinue | Select-Object -First 1
        $devCmd = Join-Path $installPath 'Common7\Tools\VsDevCmd.bat'

        if ($linker -and (Test-Path -LiteralPath $devCmd)) {
            return $installPath
        }
    }

    return $null
}

function Find-WindowsSdkResourceCompiler {
    $sdkBin = Join-Path $programFilesX86 'Windows Kits\10\bin'
    if (-not (Test-Path -LiteralPath $sdkBin)) {
        return $null
    }

    $sdkVersions = Get-ChildItem -LiteralPath $sdkBin -Directory -ErrorAction SilentlyContinue |
        Sort-Object -Property Name -Descending

    foreach ($sdkVersion in $sdkVersions) {
        $resourceCompiler = Join-Path $sdkVersion.FullName 'x64\rc.exe'
        if (Test-Path -LiteralPath $resourceCompiler) {
            return $resourceCompiler
        }
    }

    return $null
}

$installationPath = Find-MsvcInstallation
$resourceCompiler = Find-WindowsSdkResourceCompiler

if (-not $installationPath -or -not $resourceCompiler) {
    $winget = Get-Command winget.exe -CommandType Application -ErrorAction SilentlyContinue
    if (-not $winget) {
        throw '未检测到 MSVC/Windows SDK，且找不到 winget。请安装 Windows Package Manager 后重试。'
    }

    Write-Host '正在安装 Visual Studio C++ Build Tools 和推荐组件；安装器可能请求管理员权限。'
    & $winget.Source install --exact --id Microsoft.VisualStudio.BuildTools --source winget `
        --override '--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --passive --wait --norestart' `
        --accept-source-agreements --accept-package-agreements

    if ($LASTEXITCODE -ne 0) {
        throw "Build Tools 安装失败，winget 退出码：$LASTEXITCODE"
    }

    $installationPath = Find-MsvcInstallation
    $resourceCompiler = Find-WindowsSdkResourceCompiler
}

if (-not $installationPath) {
    throw '安装后仍未检测到 x64 MSVC link.exe。请在 Visual Studio Installer 中确认已安装 C++ x64/x86 Build Tools。'
}

if (-not $resourceCompiler) {
    throw '未检测到 Windows SDK 的 x64 rc.exe。请在 Visual Studio Installer 中添加 Windows SDK 后重试。'
}

$cargo = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue
if (-not $cargo) {
    throw '找不到 cargo.exe。请先安装 Rustup 和 Rust 工具链。'
}

$devCmd = Join-Path $installationPath 'Common7\Tools\VsDevCmd.bat'
$runCommand = '"{0}" run' -f $cargo.Source
if ($Mode) {
    $runCommand += ' -- {0}' -f $Mode
}

# 保证 Cargo 与 VsDevCmd 设置的编译器和 SDK 环境变量在同一进程中运行。
$batchPath = Join-Path ([System.IO.Path]::GetTempPath()) ("burncloud-run-{0}-{1}.cmd" -f $PID, [guid]::NewGuid().ToString('N'))
$batchLines = @(
    '@echo off'
    ('call "{0}" -arch=x64 -host_arch=x64 >nul' -f $devCmd)
    'if errorlevel 1 exit /b %errorlevel%'
    $runCommand
    'exit /b %errorlevel%'
)
[System.IO.File]::WriteAllLines($batchPath, $batchLines, [System.Text.Encoding]::ASCII)

try {
    & $env:ComSpec /d /c $batchPath
    $runExitCode = $LASTEXITCODE
}
finally {
    if (Test-Path -LiteralPath $batchPath) {
        Remove-Item -LiteralPath $batchPath -Force
    }
}

exit $runExitCode
