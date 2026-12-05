#![allow(
    clippy::panic_in_result_fn,
    reason = "测试断言用于报告工件准备错误处理回归"
)]

use std::time::{SystemTime, UNIX_EPOCH};

use super::{resolve_prepare_and_release, ArtifactPreparer};
use crate::preparation::{ArtifactPrepareError, ArtifactVerificationStatus, PreparedArtifact};

#[test]
fn shutdown_error_does_not_replace_failed_receipt() -> Result<(), Box<dyn std::error::Error>> {
    let receipt = PreparedArtifact::new("", ArtifactVerificationStatus::Failed)?;
    let result = resolve_prepare_and_release(
        Ok(receipt.clone()),
        Err(ArtifactPrepareError::PrepareFailed(
            "shutdown failed".to_string(),
        )),
    );

    assert_eq!(result, Ok(receipt));
    Ok(())
}

#[test]
fn shutdown_error_does_not_replace_verified_receipt() -> Result<(), Box<dyn std::error::Error>> {
    let receipt = PreparedArtifact::new("models/model.gguf", ArtifactVerificationStatus::Verified)?;
    let result = resolve_prepare_and_release(
        Ok(receipt.clone()),
        Err(ArtifactPrepareError::PrepareFailed(
            "shutdown failed".to_string(),
        )),
    );

    assert_eq!(result, Ok(receipt));
    Ok(())
}

#[test]
fn preparation_error_keeps_precedence_over_shutdown_error() {
    let result = resolve_prepare_and_release(
        Err(ArtifactPrepareError::PrepareFailed(
            "preparation failed".to_string(),
        )),
        Err(ArtifactPrepareError::PrepareFailed(
            "shutdown failed".to_string(),
        )),
    );

    assert_eq!(
        result,
        Err(ArtifactPrepareError::PrepareFailed(
            "preparation failed".to_string()
        ))
    );
}

#[tokio::test]
async fn verification_persistence_error_returns_failed_receipt_after_file_cleanup(
) -> Result<(), Box<dyn std::error::Error>> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = std::env::temp_dir().join(format!(
        "burncloud-artifact-persistence-{}-{timestamp}.bin",
        std::process::id()
    ));
    tokio::fs::write(&path, b"uncommitted artifact").await?;

    let preparer = ArtifactPreparer::new();
    let error = ArtifactPrepareError::PrepareFailed("database write failed".to_string());
    let result = preparer
        .failed_receipt_after_persistence_error(17, &path, error)
        .await;

    let receipt = result?;
    assert_eq!(
        receipt.verification_status(),
        ArtifactVerificationStatus::Failed
    );
    assert!(receipt.local_path().as_os_str().is_empty());
    assert!(!path.exists());
    Ok(())
}

#[tokio::test]
async fn verification_read_error_is_preserved_after_file_cleanup(
) -> Result<(), Box<dyn std::error::Error>> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = std::env::temp_dir().join(format!(
        "burncloud-artifact-read-error-{}-{timestamp}.bin",
        std::process::id()
    ));
    tokio::fs::write(&path, b"unverified artifact").await?;

    let preparer = ArtifactPreparer::new();
    let error = ArtifactPrepareError::PrepareFailed("file read failed".to_string());
    let result = preparer
        .cleanup_after_verification_error(18, &path, error)
        .await;

    assert_eq!(
        result,
        ArtifactPrepareError::PrepareFailed("file read failed".to_string())
    );
    assert!(!path.exists());
    Ok(())
}
