#![allow(
    clippy::expect_used,
    reason = "测试中的临时路径和固定候选文件均由用例创建"
)]

use super::{
    find_edl_executable_with, resolve_edl_executable_with, validate_edl_candidate,
    EDL_EXECUTABLE_NAME,
};
use std::fs;
use std::path::{Path, PathBuf};

fn create_file(directory: &Path, filename: &str, executable: bool) -> PathBuf {
    fs::create_dir_all(directory).expect("测试目录应可创建");
    let path = directory.join(filename);
    fs::write(&path, b"edl fixture").expect("测试文件应可写入");

    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .expect("测试文件应可设置执行权限");
    }

    #[cfg(windows)]
    let _ = executable;

    path
}

fn create_candidate(directory: &Path) -> PathBuf {
    create_file(directory, EDL_EXECUTABLE_NAME, true)
}

#[test]
fn explicit_path_is_validated_without_automatic_fallback() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let explicit = create_file(
        directory.path(),
        if cfg!(windows) {
            "custom-edl.exe"
        } else {
            "custom-edl"
        },
        true,
    );
    let automatic_fallback_called = std::cell::Cell::new(false);

    let result = find_edl_executable_with(Some(explicit.clone()), || {
        automatic_fallback_called.set(true);
        Err(super::executor_message("不应执行自动搜索"))
    });

    assert_eq!(result.expect("有效显式路径应返回"), explicit);
    assert!(!automatic_fallback_called.get());

    let invalid = directory.path().join("missing-edl");
    let error = find_edl_executable_with(Some(invalid.clone()), || {
        automatic_fallback_called.set(true);
        Err(super::executor_message("不应执行自动搜索"))
    })
    .expect_err("无效显式路径应失败");
    let message = error.to_string();
    assert!(message.contains(&invalid.display().to_string()));
    assert!(message.contains("读取候选文件失败"));
    assert!(!automatic_fallback_called.get());

    let error = find_edl_executable_with(Some(PathBuf::new()), || {
        automatic_fallback_called.set(true);
        Err(super::executor_message("不应执行自动搜索"))
    })
    .expect_err("空显式路径应失败");
    assert!(error.to_string().contains("<空路径>"));
    assert!(!automatic_fallback_called.get());
}

#[test]
fn executable_directory_precedes_workspace_and_lower_sources() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let executable_dir = directory.path().join("application");
    let executable_path = executable_dir.join("burncloud");
    let executable_candidate = create_candidate(&executable_dir);
    let debug_candidate = create_candidate(&directory.path().join("debug"));
    let _release_candidate = create_candidate(&directory.path().join("release"));
    let _path_candidate = create_candidate(&directory.path().join("path"));
    let path = std::env::join_paths([directory.path().join("path")]).expect("测试 PATH 应可构造");

    let resolved = resolve_edl_executable_with(
        Ok(executable_path.clone()),
        &directory.path().join("debug"),
        &directory.path().join("release"),
        Some(path.clone()),
    )
    .expect("主程序同目录候选应优先");
    assert_eq!(resolved, executable_candidate);

    let invalid_executable_candidate = executable_dir.join(EDL_EXECUTABLE_NAME);
    fs::remove_file(&executable_candidate).expect("可移除主程序同目录候选");
    fs::create_dir_all(&invalid_executable_candidate).expect("无效候选目录应可创建");

    let resolved = resolve_edl_executable_with(
        Ok(executable_path),
        &directory.path().join("debug"),
        &directory.path().join("release"),
        Some(path),
    )
    .expect("无效的程序目录候选后应继续搜索");

    assert_eq!(resolved, debug_candidate);
}

#[test]
fn workspace_release_directory_precedes_path() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let executable_dir = directory.path().join("application");
    fs::create_dir_all(&executable_dir).expect("应用目录应可创建");
    let release_dir = directory.path().join("release");
    let release_candidate = create_candidate(&release_dir);
    let path_candidate = create_candidate(&directory.path().join("path"));
    let path = std::env::join_paths([path_candidate.parent().expect("候选应有父目录")])
        .expect("测试 PATH 应可构造");

    let resolved = resolve_edl_executable_with(
        Ok(executable_dir.join("burncloud")),
        &directory.path().join("debug"),
        &release_dir,
        Some(path),
    )
    .expect("release 候选应优先于 PATH");

    assert_eq!(resolved, release_candidate);
}

#[test]
fn path_is_used_after_workspace_candidates_and_missing_path_is_reported() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let application_dir = directory.path().join("application");
    fs::create_dir_all(&application_dir).expect("应用目录应可创建");
    let debug_dir = directory.path().join("debug");
    let release_dir = directory.path().join("release");
    let path_candidate = create_candidate(&directory.path().join("path"));
    let path = std::env::join_paths([path_candidate.parent().expect("候选应有父目录")])
        .expect("测试 PATH 应可构造");

    let resolved = resolve_edl_executable_with(
        Ok(application_dir.join("burncloud")),
        &debug_dir,
        &release_dir,
        Some(path),
    )
    .expect("PATH 候选应在 workspace 目录后找到");
    assert_eq!(resolved, path_candidate);

    let error = resolve_edl_executable_with(
        Ok(application_dir.join("burncloud")),
        &debug_dir,
        &release_dir,
        None,
    )
    .expect_err("没有候选时应返回诊断");
    let message = error.to_string();
    assert!(message.contains(
        &application_dir
            .join(EDL_EXECUTABLE_NAME)
            .display()
            .to_string()
    ));
    assert!(message.contains(&debug_dir.join(EDL_EXECUTABLE_NAME).display().to_string()));
    assert!(message.contains(&release_dir.join(EDL_EXECUTABLE_NAME).display().to_string()));
    assert!(message.contains("PATH"));
    assert!(message.contains("环境变量 PATH 未设置"));
}

#[test]
fn candidate_validation_checks_file_type_and_platform_permissions() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    assert!(validate_edl_candidate(directory.path())
        .expect_err("目录不能作为 EDL")
        .contains("不是普通文件"));

    #[cfg(unix)]
    {
        let path = create_file(directory.path(), "non-executable", false);
        assert!(validate_edl_candidate(&path)
            .expect_err("缺少执行位的文件不能作为 EDL")
            .contains("没有执行权限"));
        let executable = create_file(directory.path(), "custom-edl", true);
        assert!(validate_edl_candidate(&executable).is_ok());
    }

    #[cfg(windows)]
    {
        let invalid = create_file(directory.path(), "edl", true);
        assert!(validate_edl_candidate(&invalid)
            .expect_err("Windows EDL 必须使用 exe 后缀")
            .contains(".exe"));
        let executable = create_file(directory.path(), "custom-edl.exe", true);
        assert!(validate_edl_candidate(&executable).is_ok());
    }
}
