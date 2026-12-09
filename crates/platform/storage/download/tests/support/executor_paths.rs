#![allow(
    clippy::expect_used,
    reason = "测试中的临时路径和固定候选文件均由用例创建"
)]

use super::{resolve_edl_executable_with, validate_edl_candidate, EDL_EXECUTABLE_NAME};
use std::fs;
use std::io;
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
fn compiled_path_precedes_application_directory_and_path_without_path() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let compiled_candidate = create_candidate(&directory.path().join("compiled"));
    let executable_dir = directory.path().join("application");
    let executable_path = executable_dir.join("burncloud");
    let _application_candidate = create_candidate(&executable_dir);
    let path_candidate = create_candidate(&directory.path().join("path"));
    let path = std::env::join_paths([path_candidate.parent().expect("候选应有父目录")])
        .expect("测试 PATH 应可构造");

    let resolved =
        resolve_edl_executable_with(&compiled_candidate, Ok(executable_path.clone()), Some(path))
            .expect("编译期候选应优先");
    assert_eq!(resolved, compiled_candidate);

    let resolved = resolve_edl_executable_with(&compiled_candidate, Ok(executable_path), None)
        .expect("没有 PATH 时仍应使用编译期 EDL");
    assert_eq!(resolved, compiled_candidate);
}

#[test]
fn application_directory_precedes_path_after_compiled_candidate_fails() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let application_dir = directory.path().join("application");
    let application_candidate = create_candidate(&application_dir);
    let path_candidate = create_candidate(&directory.path().join("path"));
    let path = std::env::join_paths([path_candidate.parent().expect("候选应有父目录")])
        .expect("测试 PATH 应可构造");
    let compiled_candidate = directory
        .path()
        .join("missing-compiled")
        .join(EDL_EXECUTABLE_NAME);

    let resolved = resolve_edl_executable_with(
        &compiled_candidate,
        Ok(application_dir.join("burncloud")),
        Some(path),
    )
    .expect("主程序目录候选应优先于 PATH");
    assert_eq!(resolved, application_candidate);
}

#[test]
fn path_is_used_after_invalid_higher_sources_and_failures_are_reported() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    let application_dir = directory.path().join("application");
    let application_candidate = application_dir.join(EDL_EXECUTABLE_NAME);
    fs::create_dir_all(&application_candidate).expect("无效候选目录应可创建");
    let path_candidate = create_candidate(&directory.path().join("path"));
    let path = std::env::join_paths([path_candidate.parent().expect("候选应有父目录")])
        .expect("测试 PATH 应可构造");
    let compiled_candidate = directory
        .path()
        .join("missing-compiled")
        .join(EDL_EXECUTABLE_NAME);
    let executable_path = application_dir.join("burncloud");

    let resolved =
        resolve_edl_executable_with(&compiled_candidate, Ok(executable_path.clone()), Some(path))
            .expect("高优先级候选无效后应继续搜索 PATH");
    assert_eq!(resolved, path_candidate);

    fs::remove_dir(&application_candidate).expect("可移除无效的程序目录候选");
    let error = resolve_edl_executable_with(&compiled_candidate, Ok(executable_path), None)
        .expect_err("所有文件候选不可用时应返回诊断");
    let message = error.to_string();
    assert!(message.contains(&compiled_candidate.display().to_string()));
    assert!(message.contains(
        &application_dir
            .join(EDL_EXECUTABLE_NAME)
            .display()
            .to_string()
    ));
    assert!(message.contains("PATH"));
    assert!(message.contains("环境变量 PATH 未设置"));

    let error = resolve_edl_executable_with(
        &compiled_candidate,
        Err(io::Error::other("current_exe 不可用")),
        None,
    )
    .expect_err("current_exe 和其他来源不可用时应返回诊断");
    assert!(error.to_string().contains("读取当前进程路径失败"));
}

#[test]
fn candidate_validation_checks_file_type_and_platform_permissions() {
    let directory = tempfile::tempdir().expect("临时目录应可创建");
    assert!(validate_edl_candidate(directory.path())
        .expect_err("目录不能作为 EDL")
        .contains("不是普通文件"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let path = create_file(directory.path(), EDL_EXECUTABLE_NAME, false);
        assert!(validate_edl_candidate(&path)
            .expect_err("缺少执行位的文件不能作为 EDL")
            .contains("没有执行权限"));

        let unexpected = create_file(&directory.path().join("unexpected"), "custom-edl", true);
        assert!(validate_edl_candidate(&unexpected)
            .expect_err("Unix EDL 必须使用标准文件名")
            .contains(EDL_EXECUTABLE_NAME));

        let executable = create_candidate(&directory.path().join("valid"));
        let metadata = fs::metadata(&executable).expect("有效候选元数据应可读取");
        assert_ne!(metadata.permissions().mode() & 0o111, 0);
        assert!(validate_edl_candidate(&executable).is_ok());
    }

    #[cfg(windows)]
    {
        let invalid = create_file(directory.path(), "edl", true);
        assert!(validate_edl_candidate(&invalid)
            .expect_err("Windows EDL 必须使用 edl.exe")
            .contains(EDL_EXECUTABLE_NAME));
        let executable = create_candidate(&directory.path().join("valid"));
        assert!(validate_edl_candidate(&executable).is_ok());
    }
}
