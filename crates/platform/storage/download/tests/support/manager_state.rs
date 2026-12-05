use super::{DownloadStatus, DownloadTaskStatus, MonitorState, TaskRuntimeState};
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

fn state(status: DownloadStatus) -> MonitorState {
    MonitorState {
        db_id: 1,
        gid: "gid-1".to_string(),
        url: "https://huggingface.co/org/repo/resolve/main/file".to_string(),
        dir: PathBuf::from(r"C:\project\models"),
        filename: "repo".to_string(),
        status,
        retry_count: 0,
        max_retries: 1,
        total_length: 0,
        completed_length: 0,
        download_speed: 0,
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

#[test]
fn maps_aria2_statuses_and_rejects_unknown_values() {
    let cases = [
        ("pending", DownloadStatus::Pending),
        ("active", DownloadStatus::Active),
        ("waiting", DownloadStatus::Waiting),
        ("paused", DownloadStatus::Paused),
        ("complete", DownloadStatus::Completed),
        ("completed", DownloadStatus::Completed),
        ("error", DownloadStatus::Failed),
        ("failed", DownloadStatus::Failed),
        ("removed", DownloadStatus::Cancelled),
        ("cancelled", DownloadStatus::Cancelled),
    ];

    for (value, expected) in cases {
        assert_eq!(DownloadStatus::from_aria2(value), Some(expected), "{value}");
    }
    assert_eq!(DownloadStatus::from_aria2("unknown"), None);
}

#[test]
fn recognizes_only_terminal_statuses() {
    for status in [
        DownloadStatus::Completed,
        DownloadStatus::Failed,
        DownloadStatus::Cancelled,
    ] {
        assert!(status.is_terminal());
    }
    for status in [
        DownloadStatus::Pending,
        DownloadStatus::Active,
        DownloadStatus::Waiting,
        DownloadStatus::Paused,
    ] {
        assert!(!status.is_terminal());
    }
}

#[test]
fn matches_only_same_key_for_non_terminal_tasks() {
    let active = state(DownloadStatus::Active);
    assert!(active.has_key(
        "https://huggingface.co/org/repo/resolve/main/file",
        r"C:\project\models",
        "repo"
    ));
    assert!(!active.has_key(
        "https://huggingface.co/other/repo/resolve/main/file",
        r"C:\project\models",
        "repo"
    ));
    assert!(!active.has_key(
        "https://huggingface.co/org/repo/resolve/main/file",
        r"C:\project\other",
        "repo"
    ));
    assert!(!active.has_key(
        "https://huggingface.co/org/repo/resolve/main/file",
        r"C:\project\models",
        "other"
    ));
    assert!(!state(DownloadStatus::Completed).has_key(
        "https://huggingface.co/org/repo/resolve/main/file",
        r"C:\project\models",
        "repo"
    ));
}

#[test]
fn takes_waiters_and_leaves_the_state_empty() {
    let (first_sender, first_receiver) = tokio::sync::oneshot::channel();
    let (second_sender, second_receiver) = tokio::sync::oneshot::channel();
    let mut task = state(DownloadStatus::Active);
    task.waiters = vec![first_sender, second_sender];

    let waiters = task.take_waiters();

    assert_eq!(waiters.len(), 2);
    assert!(task.waiters.is_empty());
    drop(waiters);
    drop(first_receiver);
    drop(second_receiver);
}
