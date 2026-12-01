use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;

use crate::constants::{get_burncloud_dir, ARIA2_BACKUP_URL, ARIA2_MAIN_URL};
use crate::error::{Aria2Error, Aria2Result};

const ARIA2_SOURCE_URL: &str =
    "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0.tar.xz";

#[derive(Clone, Copy)]
enum BuildRoute {
    WindowsZip,
    Homebrew,
    Apt,
    Dnf,
}

#[derive(Clone, Copy)]
enum Architecture {
    X86_64,
    Aarch64,
}

struct Aria2Target {
    build_route: BuildRoute,
    architecture: Architecture,
    data_dir: PathBuf,
    executable_path: PathBuf,
}

fn resolve_aria2_target() -> Aria2Result<Aria2Target> {
    let architecture = match std::env::consts::ARCH {
        "x86_64" => Architecture::X86_64,
        "aarch64" => Architecture::Aarch64,
        _ => {
            return Err(Aria2Error::ConfigError(format!(
                "不支持的 CPU 架构: {}",
                std::env::consts::ARCH
            )));
        }
    };

    #[cfg(target_os = "windows")]
    let (build_route, home, executable_name) = {
        if !matches!(architecture, Architecture::X86_64) {
            return Err(Aria2Error::ConfigError("Windows 仅支持 x86_64".to_string()));
        }
        (
            BuildRoute::WindowsZip,
            std::env::var_os("USERPROFILE").map(PathBuf::from),
            "aria2c.exe",
        )
    };

    #[cfg(target_os = "macos")]
    let (build_route, home, executable_name) = (
        BuildRoute::Homebrew,
        std::env::var_os("HOME").map(PathBuf::from),
        "aria2c",
    );

    #[cfg(target_os = "linux")]
    let (build_route, home, executable_name) = (
        linux_build_route()?,
        std::env::var_os("HOME").map(PathBuf::from),
        "aria2c",
    );

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    return Err(Aria2Error::ConfigError(format!(
        "不支持的操作系统: {}",
        std::env::consts::OS
    )));

    let home = home.ok_or_else(|| Aria2Error::ConfigError("无法取得用户主目录".to_string()))?;
    let data_dir = match build_route {
        BuildRoute::WindowsZip => home.join("AppData").join("Local").join("BurnCloud"),
        BuildRoute::Homebrew => home
            .join("Library")
            .join("Application Support")
            .join("BurnCloud"),
        BuildRoute::Apt | BuildRoute::Dnf => home.join(".local").join("share").join("BurnCloud"),
    };
    let executable_path = data_dir.join(executable_name);

    Ok(Aria2Target {
        build_route,
        architecture,
        data_dir,
        executable_path,
    })
}

#[cfg(target_os = "linux")]
fn linux_build_route() -> Aria2Result<BuildRoute> {
    let os_release = std::fs::read_to_string("/etc/os-release")
        .map_err(|error| Aria2Error::ConfigError(format!("无法读取 Linux 发行版信息: {error}")))?;
    let mut id = None;
    let mut id_like = None;
    for line in os_release.lines() {
        if let Some(value) = line.strip_prefix("ID=") {
            id = Some(value.trim_matches('"'));
        } else if let Some(value) = line.strip_prefix("ID_LIKE=") {
            id_like = Some(value.trim_matches('"'));
        }
    }

    let distro = id.unwrap_or_default();
    let distro_like = id_like.unwrap_or_default();
    if matches!(distro, "ubuntu" | "debian")
        || distro_like.split_whitespace().any(|id| id == "debian")
    {
        Ok(BuildRoute::Apt)
    } else if distro == "fedora" || distro_like.split_whitespace().any(|id| id == "fedora") {
        Ok(BuildRoute::Dnf)
    } else {
        Err(Aria2Error::ConfigError(format!(
            "不支持的 Linux 发行版: {distro}"
        )))
    }
}

// ============================================================================
// Aria2 下载功能
// ============================================================================

/// 下载 aria2 二进制文件
// 输入：无。
// 功能：下载 aria2 压缩包、解压 aria2c.exe 并返回其路径。
// 错误：客户端创建、文件下载、目录创建或解压失败时返回 DownloadError。
pub async fn download_aria2() -> Aria2Result<PathBuf> {
    // 创建带超时设置的 HTTP 客户端
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

    // 准备本地存储目录和目标文件路径
    let target_dir = get_burncloud_dir();
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| Aria2Error::DownloadError(format!("创建目录失败: {}", e)))?;

    let zip_path = target_dir.join("aria2.zip");
    let exe_path = target_dir.join("aria2c.exe");

    // 如果 exe 已存在，直接返回
    // 验证解压结果并返回二进制路径
    if exe_path.exists() {
        return Ok(exe_path);
    }

    // 尝试主链接下载
    match download_file(&client, ARIA2_MAIN_URL, &zip_path).await {
        Ok(_) => println!("从主链接下载成功"),
        Err(_) => {
            println!("主链接下载失败，尝试备用链接...");
            download_file(&client, ARIA2_BACKUP_URL, &zip_path)
                .await
                .map_err(|e| Aria2Error::DownloadError(format!("所有下载链接均失败: {}", e)))?;
            println!("从备用链接下载成功");
        }
    }

    // 解压 ZIP 文件
    extract_aria2(&zip_path, &target_dir)?;

    // Archive cleanup is best-effort after a successful extraction. Explicitly
    // consume the result so an intentional cleanup failure cannot be confused
    // with an accidentally ignored must-use value.
    drop(std::fs::remove_file(&zip_path));

    if exe_path.exists() {
        Ok(exe_path)
    } else {
        Err(Aria2Error::DownloadError(
            "解压后未找到 aria2c.exe".to_string(),
        ))
    }
}

fn create_download_client() -> Aria2Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| Aria2Error::DownloadError(error.to_string()))
}

async fn download_windows_aria2(target: &Aria2Target) -> Aria2Result<PathBuf> {
    let client = create_download_client()?;
    let zip_path = target.data_dir.join("aria2.zip");

    if let Err(primary_error) = download_file(&client, ARIA2_MAIN_URL, &zip_path).await {
        download_file(&client, ARIA2_BACKUP_URL, &zip_path)
            .await
            .map_err(|backup_error| {
                Aria2Error::DownloadError(format!(
                    "主下载源失败: {primary_error}; 备用下载源失败: {backup_error}"
                ))
            })?;
    }

    extract_aria2(&zip_path, &target.data_dir)?;
    if !target.executable_path.is_file() {
        return Err(Aria2Error::DownloadError(
            "解压后未找到 aria2c.exe".to_string(),
        ));
    }

    // ZIP 仅用于本次解压；清理失败不影响已校验的成品文件。
    drop(std::fs::remove_file(zip_path));
    Ok(target.executable_path.clone())
}

async fn install_build_dependencies(target: &Aria2Target) -> Aria2Result<()> {
    match target.build_route {
        BuildRoute::Homebrew => {
            execute_package_install(
                target,
                "brew",
                &[
                    "install", "c-ares", "libssh2", "sqlite", "gettext", "pkgconf",
                ],
            )
            .await
        }
        BuildRoute::Apt => {
            execute_package_install(
                target,
                "apt-get",
                &[
                    "install",
                    "-y",
                    "build-essential",
                    "libssl-dev",
                    "libssh2-1-dev",
                    "libc-ares-dev",
                    "libxml2-dev",
                    "zlib1g-dev",
                    "libsqlite3-dev",
                    "pkg-config",
                    "gettext",
                    "xz-utils",
                ],
            )
            .await
        }
        BuildRoute::Dnf => {
            execute_package_install(
                target,
                "dnf",
                &[
                    "install",
                    "-y",
                    "gcc",
                    "gcc-c++",
                    "make",
                    "openssl-devel",
                    "libssh2-devel",
                    "c-ares-devel",
                    "libxml2-devel",
                    "zlib-devel",
                    "sqlite-devel",
                    "pkgconf-pkg-config",
                    "gettext-devel",
                    "xz",
                ],
            )
            .await
        }
        BuildRoute::WindowsZip => Err(Aria2Error::ProcessError(
            "Windows ZIP 路线不安装源码构建依赖".to_string(),
        )),
    }
}

async fn execute_package_install(
    target: &Aria2Target,
    program: &str,
    args: &[&str],
) -> Aria2Result<()> {
    let mut command = match target.build_route {
        BuildRoute::Homebrew => {
            let mut command = tokio::process::Command::new(program);
            command.args(args);
            command
        }
        BuildRoute::Apt | BuildRoute::Dnf => {
            let mut command = tokio::process::Command::new("pkexec");
            command.arg(program).args(args);
            command
        }
        BuildRoute::WindowsZip => {
            return Err(Aria2Error::ProcessError(
                "Windows ZIP 路线不运行包管理器".to_string(),
            ));
        }
    };

    let status = command
        .status()
        .await
        .map_err(|error| Aria2Error::ProcessError(format!("启动包管理器失败: {error}")))?;
    if !status.success() {
        return Err(Aria2Error::ProcessError(format!(
            "包管理器命令失败，退出状态: {status}"
        )));
    }

    Ok(())
}

async fn download_aria2_source(target: &Aria2Target) -> Aria2Result<PathBuf> {
    let client = create_download_client()?;
    let source_archive = target.data_dir.join("aria2-1.37.0.tar.xz");
    download_file(&client, ARIA2_SOURCE_URL, &source_archive).await?;
    Ok(source_archive)
}

async fn build_and_install_aria2(
    target: &Aria2Target,
    source_archive: &Path,
) -> Aria2Result<PathBuf> {
    let unpack_status = tokio::process::Command::new("tar")
        .arg("-xf")
        .arg(source_archive)
        .arg("-C")
        .arg(&target.data_dir)
        .status()
        .await
        .map_err(|error| Aria2Error::ProcessError(format!("启动源码解包失败: {error}")))?;
    if !unpack_status.success() {
        return Err(Aria2Error::ProcessError(format!(
            "源码解包失败，退出状态: {unpack_status}"
        )));
    }

    let source_dir = target.data_dir.join("aria2-1.37.0");
    let configure_status = tokio::process::Command::new("./configure")
        .current_dir(&source_dir)
        .status()
        .await
        .map_err(|error| Aria2Error::ProcessError(format!("启动 configure 失败: {error}")))?;
    if !configure_status.success() {
        return Err(Aria2Error::ProcessError(format!(
            "configure 失败，退出状态: {configure_status}"
        )));
    }

    let build_status = tokio::process::Command::new("make")
        .current_dir(&source_dir)
        .status()
        .await
        .map_err(|error| Aria2Error::ProcessError(format!("启动 make 失败: {error}")))?;
    if !build_status.success() {
        return Err(Aria2Error::ProcessError(format!(
            "make 失败，退出状态: {build_status}"
        )));
    }

    let built_executable = source_dir.join("src").join("aria2c");
    std::fs::copy(&built_executable, &target.executable_path).map_err(|error| {
        Aria2Error::ProcessError(format!("安装 aria2c 到目标路径失败: {error}"))
    })?;
    if !target.executable_path.is_file() {
        return Err(Aria2Error::ProcessError(
            "安装后未找到 aria2c 成品文件".to_string(),
        ));
    }

    Ok(target.executable_path.clone())
}

// 输入：HTTP 客户端、下载地址和目标文件路径。
// 功能：请求远程资源并将响应内容写入指定文件。
// 错误：请求、HTTP 状态、读取响应或写文件失败时返回 DownloadError。
async fn download_file(client: &Client, url: &str, path: &Path) -> Aria2Result<()> {
    // 发送下载请求
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

    // 校验 HTTP 响应状态
    if !response.status().is_success() {
        return Err(Aria2Error::DownloadError(format!(
            "HTTP错误: {}",
            response.status()
        )));
    }

    // 读取响应正文并写入目标文件
    let bytes = response
        .bytes()
        .await
        .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

    std::fs::write(path, &bytes).map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

    Ok(())
}

// 输入：ZIP 压缩包路径和 aria2 二进制目标目录。
// 功能：从压缩包中查找 aria2c.exe 并将其解压到目标目录。
// 错误：ZIP 打开、解析、条目读取或文件写入失败时返回 DownloadError。
fn extract_aria2(zip_path: &Path, target_dir: &Path) -> Aria2Result<()> {
    // 输入：ZIP 压缩包路径和 aria2 二进制目标目录。
    // 功能：从压缩包中查找 aria2c.exe 并将其解压到目标目录。
    // 错误：ZIP 打开、解析、条目读取或文件写入失败时返回 DownloadError。
    // 打开 ZIP 压缩包并创建归档读取器
    let file =
        std::fs::File::open(zip_path).map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

    // 遍历归档条目并提取 aria2c.exe
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;

        let name = file
            .name()
            .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;
        if name.ends_with("aria2c.exe") {
            let mut out_file = std::fs::File::create(target_dir.join("aria2c.exe"))
                .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;
            std::io::copy(&mut file, &mut out_file)
                .map_err(|e| Aria2Error::DownloadError(e.to_string()))?;
            return Ok(());
        }
    }

    // 未找到所需的可执行文件
    Err(Aria2Error::DownloadError(
        "ZIP文件中未找到 aria2c.exe".to_string(),
    ))
}
