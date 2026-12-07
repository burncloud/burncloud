use super::{DownloadTaskStatus, TaskRuntimeState};
use std::path::PathBuf;

fn task_state(status: DownloadTaskStatus) -> TaskRuntimeState {
    TaskRuntimeState {
        task_id: 7,
        executor_task_id: "runtime-1".to_string(),
        url: "https://example.invalid/org/model/resolve/main/model.gguf".to_string(),
        download_dir: PathBuf::from(r"C:\project\models"),
        filename: "model".to_string(),
        status,
        verification_required: false,
        retry_count: 0,
        total_bytes: None,
        completed_bytes: 0,
        download_speed: 0,
        last_progress_at: std::time::Instant::now(),
        waiters: Vec::new(),
    }
}

#[test]
fn joins_same_active_key_and_only_promotes_verification_requirement() {
    let mut task = task_state(DownloadTaskStatus::Queued);
    let first = task.join(false);
    let second = task.join(true);
    let third = task.join(false);

    assert_eq!(first.task_id, 7);
    assert_eq!(second.task_id, first.task_id);
    assert_eq!(third.task_id, first.task_id);
    assert_eq!(task.status, DownloadTaskStatus::Queued);
    assert!(task.verification_required);
}

#[test]
fn active_key_requires_same_normalized_url_directory_and_filename() {
    let task = task_state(DownloadTaskStatus::Downloading);
    assert!(task.matches_key(
        "https://example.invalid/org/model/resolve/main/model.gguf",
        PathBuf::from(r"C:\project\models").as_path(),
        "model"
    ));
    assert!(!task.matches_key(
        "https://example.invalid/org/other/resolve/main/model.gguf",
        PathBuf::from(r"C:\project\models").as_path(),
        "model"
    ));
    assert!(!task.matches_key(
        "https://example.invalid/org/model/resolve/main/model.gguf",
        PathBuf::from(r"C:\project\other").as_path(),
        "model"
    ));
    assert!(!task.matches_key(
        "https://example.invalid/org/model/resolve/main/model.gguf",
        PathBuf::from(r"C:\project\models").as_path(),
        "other"
    ));
    assert!(!task_state(DownloadTaskStatus::Succeeded).matches_key(
        "https://example.invalid/org/model/resolve/main/model.gguf",
        PathBuf::from(r"C:\project\models").as_path(),
        "model"
    ));
}
