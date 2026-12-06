use super::*;
use crate::domains::chat::state::ChatState;

fn sample_identity() -> super::super::model::ConversationModelIdentity {
    let checksum = format!("sha256:{}", "a".repeat(64));
    super::super::model::ConversationModelIdentity {
        model_id: "model-b".into(),
        variant_id: "q4".into(),
        artifact_source: "https://models.example/model-b/q4.gguf".into(),
        expected_sha256: checksum.clone(),
        actual_sha256: checksum,
    }
}

fn sample_history() -> ChatHistory {
    ChatHistory {
        active_conversation_id: Some("conversation-2".into()),
        revision: 0,
        next_conversation_number: 3,
        conversations: vec![
            StoredConversation {
                id: "conversation-1".into(),
                title: "第一轮问题".into(),
                model_id: Some("model-a".into()),
                model_identity: None,
                messages: vec![StoredMessage {
                    role: StoredRole::User,
                    content: "你好".into(),
                    thinking: None,
                    metrics: None,
                    model_identity: None,
                    completed: true,
                }],
            },
            StoredConversation {
                id: "conversation-2".into(),
                title: "第二轮问题".into(),
                model_id: Some("model-b".into()),
                model_identity: Some(sample_identity()),
                messages: vec![StoredMessage {
                    role: StoredRole::Assistant,
                    content: "你好，有什么可以帮你？".into(),
                    thinking: Some("先确认用户意图".into()),
                    metrics: Some(super::super::model::InferenceMetrics {
                        tokens_per_second: 1.5,
                        ttft_ms: 12,
                        node: "本地节点".into(),
                        cost_usd: 0.01,
                        prompt_tokens: 3,
                        completion_tokens: 4,
                    }),
                    model_identity: Some(sample_identity()),
                    completed: true,
                }],
            },
        ],
    }
}

#[test]
fn missing_file_loads_as_no_saved_history() {
    let directory = tempfile::tempdir().expect("创建临时目录");
    let path = directory.path().join("nested/chat-history.json");

    assert_eq!(load_from_path(&path).expect("读取不存在的记录"), None);
}

#[test]
fn history_file_round_trip_preserves_conversations_and_active_selection() {
    let directory = tempfile::tempdir().expect("创建临时目录");
    let path = directory.path().join("nested/chat-history.json");
    let history = sample_history();

    save_to_path(&path, &history).expect("保存对话记录");

    assert_eq!(load_from_path(&path).expect("读取对话记录"), Some(history));
}

#[test]
fn saving_again_replaces_the_previous_history_file() {
    let directory = tempfile::tempdir().expect("创建临时目录");
    let path = directory.path().join("chat-history.json");
    let mut history = sample_history();
    save_to_path(&path, &history).expect("首次保存对话记录");
    history.conversations[0].title = "更新后的标题".into();

    save_to_path(&path, &history).expect("覆盖旧对话记录");

    assert_eq!(load_from_path(&path).expect("读取更新记录"), Some(history));
}

#[test]
fn restored_state_keeps_messages_and_resets_transient_ui_state() {
    let history = sample_history();
    let state = ChatState::from_history(history.clone());

    assert_eq!(
        state.active_conversation().map(|item| item.id.as_str()),
        Some("conversation-2")
    );
    assert_eq!(state.selected_model_id(), Some("model-b"));
    assert_eq!(state.history_user_message_count(), 1);
    let active = state.active_conversation().expect("恢复活动会话");
    assert_eq!(active.model_identity.as_ref(), Some(&sample_identity()));
    assert_eq!(
        active.messages[0]
            .metrics
            .as_ref()
            .map(|metrics| metrics.ttft_ms),
        Some(12)
    );
    assert_eq!(
        active.messages[0].model_identity.as_ref(),
        Some(&sample_identity())
    );
    assert_eq!(state.history_snapshot(), history);
    assert!(!state.is_generating());
}

#[test]
fn history_without_completion_flags_defaults_to_completed() {
    let history: ChatHistory = serde_json::from_str(
        r#"{"active_conversation_id":null,"conversations":[{"id":"conversation-1","title":"历史","model_id":null,"messages":[{"role":"assistant","content":"已保存回复","thinking":null}]}]}"#,
    )
    .expect("读取旧格式历史");

    assert!(history.conversations[0].messages[0].completed);
}

#[test]
fn malformed_history_is_reported_instead_of_silently_reset() {
    let directory = tempfile::tempdir().expect("创建临时目录");
    let path = directory.path().join("chat-history.json");
    fs::write(&path, b"not json").expect("写入无效数据");

    assert_eq!(
        load_from_path(&path)
            .expect_err("损坏记录应返回错误")
            .kind(),
        io::ErrorKind::InvalidData
    );
}

#[cfg(feature = "liveview")]
#[test]
fn liveview_startup_restores_saved_conversation_and_messages() {
    let directory = tempfile::tempdir().expect("创建临时目录");
    let path = directory.path().join("chat-history.json");
    let history = sample_history();
    save_to_path(&path, &history).expect("保存启动历史");

    let enabled = local_history_enabled(false);
    assert!(enabled, "LiveView 启动也必须加载本地对话记录");
    let state = load_state_from_path(&path)
        .expect("通过启动加载流程读取历史")
        .expect("启动历史存在");

    assert_eq!(state.history_snapshot(), history);
    assert_eq!(
        state
            .active_conversation()
            .map(|conversation| conversation.id.as_str()),
        Some("conversation-2")
    );
}
