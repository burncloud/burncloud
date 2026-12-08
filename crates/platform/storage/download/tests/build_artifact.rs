#[test]
fn edl_is_published_to_the_active_cargo_profile_directory() {
    let test_executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => panic!("无法读取测试可执行文件路径：{error}"),
    };
    let profile_dir = match test_executable.ancestors().find(|ancestor| {
        matches!(
            ancestor.file_name().and_then(|name| name.to_str()),
            Some("debug" | "release")
        )
    }) {
        Some(path) => path,
        None => panic!(
            "无法从测试可执行文件路径定位 Cargo profile 目录：{}",
            test_executable.display()
        ),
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
