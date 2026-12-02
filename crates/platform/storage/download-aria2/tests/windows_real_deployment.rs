#![cfg(target_os = "windows")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "测试中的准备或断言失败必须直接使场景失败"
)]

use burncloud_download_aria2::{Aria2Config, Aria2Manager, Aria2RpcClient};
use std::net::TcpListener;
use std::path::PathBuf;

struct IsolatedHome {
    path: PathBuf,
    previous: Option<std::ffi::OsString>,
}

impl IsolatedHome {
    fn create() -> Self {
        let path = std::env::temp_dir().join(format!(
            "burncloud-aria2-deployment-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        let previous = std::env::var_os("USERPROFILE");
        std::env::set_var("USERPROFILE", &path);
        Self { path, previous }
    }
}

impl Drop for IsolatedHome {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => std::env::set_var("USERPROFILE", value),
            None => std::env::remove_var("USERPROFILE"),
        }
        if let Err(error) = std::fs::remove_dir_all(&self.path) {
            eprintln!("清理隔离用户目录失败: {error}");
        }
    }
}

#[tokio::test]
async fn downloads_starts_queries_and_stops_aria2_in_an_isolated_home() {
    let home = IsolatedHome::create();
    let aria2_path = home
        .path
        .join("AppData")
        .join("Local")
        .join("BurnCloud")
        .join("aria2c.exe");
    assert!(!aria2_path.exists(), "隔离用户目录必须从无 aria2 成品开始");

    let mut expected_port = None;
    for port in 6800..=6900 {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            expected_port.get_or_insert(port);
            continue;
        }

        let existing = Aria2RpcClient::new(port, None);
        assert!(
            !tokio::time::timeout(std::time::Duration::from_secs(1), existing.tell_active())
                .await
                .is_ok_and(|result| result.is_ok()),
            "测试端口范围内存在可响应的 aria2 实例，不能隔离验证本次启动"
        );
    }
    let expected_port = expected_port.expect("测试端口范围内必须有可用端口");

    let config = Aria2Config {
        download_dir: home.path.join("downloads"),
        ..Aria2Config::default()
    };
    let mut manager = Aria2Manager::with_config(config);

    manager.download_and_setup().await.unwrap();
    assert!(
        aria2_path.is_file(),
        "公开准备入口必须在隔离目录创建 aria2c.exe"
    );

    manager.start_daemon().await.unwrap();
    let client = manager
        .create_rpc_client()
        .expect("启动成功后管理器应提供 RPC 客户端");
    assert!(
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            Aria2RpcClient::new(expected_port, None).tell_active()
        )
        .await
        .is_ok_and(|result| result.is_ok()),
        "aria2 应在本次按流程选出的端口 {expected_port} 响应"
    );
    let stats = client.get_global_stat().await.unwrap();
    assert!(!stats.num_active.is_empty(), "RPC 应返回全局统计字段");

    manager.shutdown().await.unwrap();
    assert!(!manager.is_running(), "关闭后管理器应报告未运行");
    assert!(
        TcpListener::bind(("127.0.0.1", expected_port)).is_ok(),
        "关闭后本次 aria2 RPC 端口应释放"
    );
}
