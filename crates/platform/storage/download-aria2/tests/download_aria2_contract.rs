#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "测试断言与临时目录准备失败时应直接报告测试失败"
)]

use burncloud_download_aria2::download_aria2;

#[tokio::test]
async fn reuses_cached_platform_aria2_executable() {
    let home_variable = if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    };
    let previous_home = std::env::var_os(home_variable);
    let test_home = std::env::temp_dir().join(format!(
        "burncloud-aria2-download-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));

    let executable_path = if cfg!(target_os = "windows") {
        test_home
            .join("AppData")
            .join("Local")
            .join("BurnCloud")
            .join("aria2c.exe")
    } else if cfg!(target_os = "macos") {
        test_home
            .join("Library")
            .join("Application Support")
            .join("BurnCloud")
            .join("aria2c")
    } else {
        test_home
            .join(".local")
            .join("share")
            .join("BurnCloud")
            .join("aria2c")
    };

    std::env::set_var(home_variable, &test_home);
    std::fs::create_dir_all(executable_path.parent().unwrap()).unwrap();
    std::fs::write(&executable_path, b"cached aria2").unwrap();

    let result = download_aria2().await;

    match previous_home {
        Some(home) => std::env::set_var(home_variable, home),
        None => std::env::remove_var(home_variable),
    }
    std::fs::remove_dir_all(&test_home).unwrap();

    assert_eq!(result.unwrap(), executable_path);
}
