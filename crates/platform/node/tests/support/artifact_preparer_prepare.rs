#![allow(clippy::panic_in_result_fn, reason = "测试断言用于报告准备流程失败")]

use super::ArtifactPreparer;
use crate::preparation::{
    ArtifactPrepareError, Digest, DigestAlgorithm,
};
use url::Url;

#[tokio::test]
async fn rejects_unsupported_sources_before_starting_the_download_manager() {
    let preparer = ArtifactPreparer::new();
    let digest =
        Digest::new(DigestAlgorithm::Sha256, "0".repeat(64)).expect("测试摘要的格式应合法");

    let error = preparer
        .prepare(
            Url::parse("https://example.com/models/example/resolve/main/model.gguf")
                .expect("测试 URL 应合法"),
            digest,
        )
        .await
        .expect_err("未知主机必须被拒绝");

    assert!(matches!(error, ArtifactPrepareError::PrepareFailed(_)));
    let lifecycle = preparer.lifecycle.lock().await;
    assert_eq!(lifecycle.ref_count, 0);
    assert!(lifecycle.download_manager.is_none());
}
