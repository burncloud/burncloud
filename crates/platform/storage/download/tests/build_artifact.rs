#[test]
fn compiled_edl_path_points_to_the_target_executable() {
    let edl_path = std::path::Path::new(env!("BURNCLOUD_EDL_PATH"));

    #[cfg(windows)]
    let edl_filename = "edl.exe";
    #[cfg(not(windows))]
    let edl_filename = "edl";

    assert_eq!(
        edl_path.file_name().and_then(|name| name.to_str()),
        Some(edl_filename),
        "编译期 EDL 路径使用了错误的平台文件名：{}",
        edl_path.display()
    );
    assert!(
        edl_path.is_file(),
        "编译期 EDL 路径不存在或不是文件：{}",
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
