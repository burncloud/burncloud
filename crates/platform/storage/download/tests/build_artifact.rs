#[test]
fn edl_is_published_to_the_active_cargo_profile_directory() {
    let test_executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => panic!("无法读取测试可执行文件路径：{error}"),
    };
    let test_binary_dir = match test_executable.parent() {
        Some(path) => path,
        None => panic!("测试可执行文件路径没有父目录"),
    };
    let profile_dir = match test_binary_dir.parent() {
        Some(path) => path,
        None => panic!("测试可执行文件目录没有 Cargo profile 父目录"),
    };

    #[cfg(windows)]
    let edl_filename = "edl.exe";
    #[cfg(not(windows))]
    let edl_filename = "edl";

    let edl_path = profile_dir.join(edl_filename);
    assert!(
        edl_path.is_file(),
        "Cargo profile 目录中缺少 EDL：{}",
        edl_path.display()
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let metadata = match std::fs::metadata(&edl_path) {
            Ok(metadata) => metadata,
            Err(error) => panic!("无法读取 EDL 文件元数据：{error}"),
        };
        assert_ne!(
            metadata.permissions().mode() & 0o111,
            0,
            "EDL 缺少 Unix 执行权限：{}",
            edl_path.display()
        );
    }
}
