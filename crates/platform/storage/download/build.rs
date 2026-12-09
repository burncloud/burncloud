use std::env;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const EDL_VERSION: &str = "0.1.4";

#[derive(Debug)]
enum BuildError {
    UnsupportedTarget(String),
    InvalidOutDir(PathBuf),
    InstallFailed(String),
    PublishFailed { path: PathBuf, reason: String },
}

impl Display for BuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedTarget(target) => {
                write!(formatter, "不支持构建 EDL 的 Cargo target：{target}")
            }
            Self::InvalidOutDir(path) => {
                write!(
                    formatter,
                    "无法读取有效的 Cargo OUT_DIR：{}",
                    path.display()
                )
            }
            Self::InstallFailed(reason) => {
                write!(
                    formatter,
                    "安装 exquisite-download v{EDL_VERSION} 失败：{reason}"
                )
            }
            Self::PublishFailed { path, reason } => {
                write!(formatter, "发布 EDL 到 {} 失败：{reason}", path.display())
            }
        }
    }
}

impl Error for BuildError {}

fn main() {
    let result = (|| -> Result<(), BuildError> {
        let target = env::var("TARGET")
            .map_err(|_| BuildError::UnsupportedTarget("Cargo TARGET 未设置".to_owned()))?;
        let filename = target_edl_filename(&target)?;
        let out_dir = env::var_os("OUT_DIR")
            .map(PathBuf::from)
            .ok_or_else(|| BuildError::InvalidOutDir(PathBuf::from("Cargo OUT_DIR 未设置")))?;

        let install_root = out_dir
            .join(format!("edl-install-{EDL_VERSION}"))
            .join(&target);
        let source = install_edl(&target, filename, &install_root)?;
        let published_path = publish_edl(&source, &out_dir, filename)?;
        println!(
            "cargo:rustc-env=BURNCLOUD_EDL_PATH={}",
            published_path.display()
        );
        println!(
            "cargo:rustc-env=BURNCLOUD_EDL_DEBUG_DIR={}",
            out_dir.display()
        );
        println!(
            "cargo:rustc-env=BURNCLOUD_EDL_RELEASE_DIR={}",
            out_dir.display()
        );

        Ok(())
    })();

    if let Err(error) = result {
        panic!("{error}");
    }
}

fn target_edl_filename(target: &str) -> Result<&'static str, BuildError> {
    let architecture = target.split('-').next().unwrap_or_default();
    let supports_unix_architecture = matches!(architecture, "x86_64" | "aarch64");
    let is_linux = target.split('-').any(|component| component == "linux");
    let is_macos = target.ends_with("-apple-darwin");
    let is_windows = target.split('-').any(|component| component == "windows");

    if supports_unix_architecture && (is_linux || is_macos) {
        Ok("edl")
    } else if architecture == "x86_64" && is_windows {
        Ok("edl.exe")
    } else {
        Err(BuildError::UnsupportedTarget(target.to_owned()))
    }
}

fn install_edl(target: &str, filename: &str, install_root: &Path) -> Result<PathBuf, BuildError> {
    let expected_filename = target_edl_filename(target)?;
    if filename != expected_filename {
        return Err(BuildError::InstallFailed(format!(
            "target {target} 对应文件名 {expected_filename}，收到 {filename}"
        )));
    }

    fs::create_dir_all(install_root)
        .map_err(|error| BuildError::InstallFailed(format!("创建安装目录失败：{error}")))?;

    let executable = install_root.join("bin").join(filename);
    if executable.is_file() {
        return Ok(executable);
    }

    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let isolated_target_dir = install_root.join("target");
    // 独立 target 目录可避免嵌套 cargo install 与外层 Cargo 共用构建锁。
    let output = Command::new(cargo)
        .args([
            "install",
            "exquisite-download",
            "--version",
            EDL_VERSION,
            "--locked",
            "--target",
            target,
            "--root",
        ])
        .arg(install_root)
        .env("CARGO_TARGET_DIR", isolated_target_dir)
        .output()
        .map_err(|error| BuildError::InstallFailed(format!("启动 cargo install 失败：{error}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(BuildError::InstallFailed(format!(
            "cargo install 退出状态为 {}：{}",
            output.status,
            stderr.trim()
        )));
    }

    if !executable.is_file() {
        return Err(BuildError::InstallFailed(format!(
            "安装成功但未找到预期文件 {}",
            executable.display()
        )));
    }

    Ok(executable)
}

fn publish_edl(source: &Path, output_dir: &Path, filename: &str) -> Result<PathBuf, BuildError> {
    fs::create_dir_all(output_dir).map_err(|error| BuildError::PublishFailed {
        path: output_dir.to_path_buf(),
        reason: error.to_string(),
    })?;

    let destination = output_dir.join(filename);
    fs::copy(source, &destination).map_err(|error| BuildError::PublishFailed {
        path: destination.clone(),
        reason: error.to_string(),
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let metadata = fs::metadata(&destination).map_err(|error| BuildError::PublishFailed {
            path: destination.clone(),
            reason: error.to_string(),
        })?;
        let mut permissions = metadata.permissions();
        permissions.set_mode(permissions.mode() | 0o111);
        fs::set_permissions(&destination, permissions).map_err(|error| {
            BuildError::PublishFailed {
                path: destination.clone(),
                reason: error.to_string(),
            }
        })?;
    }

    Ok(destination)
}
