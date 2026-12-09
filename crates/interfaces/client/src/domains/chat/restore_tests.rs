use super::*;
use crate::domains::chat::{
    catalog::{CatalogRestore, CatalogVersion, DeploymentRestore},
    model::{Platform, GIB},
};

const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn variant() -> ModelVariant {
    ModelVariant {
        id: "Q4_K_M.gguf".into(),
        quantization: "Q4_K_M".into(),
        runtime: "llama.cpp".into(),
        artifact_source: "https://hf-mirror.com/Qwen/Qwen3-8B/resolve/main/Q4_K_M.gguf".into(),
        expected_sha256: DIGEST.into(),
        ram_bytes: GIB,
        vram_bytes: 0,
        disk_bytes: GIB,
        file_size_bytes: Some(1),
    }
}

fn preference(task_id: Option<&str>) -> SavedModelPreference {
    let selection = CatalogSelection {
        name: "Qwen3-8B".into(),
        preset: None,
        version: CatalogVersion {
            name: "Qwen3-8B".into(),
            model: "Qwen/Qwen3-8B".into(),
            source: "hf-mirror".into(),
            revision: "main".into(),
            resource_url: "https://hf-mirror.com/Qwen/Qwen3-8B".into(),
            variants: vec![variant()],
            verified_variants: Vec::new(),
        },
    };
    let mut saved = SavedModelPreference::from_selection(&selection);
    saved.variant_id = Some(variant().id);
    saved.checksum = Some(variant().expected_sha256);
    saved.deployment_task_id = task_id.map(str::to_string);
    saved
}

fn restored(deployment: DeploymentRestore) -> CatalogRestore {
    let saved = preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9"));
    CatalogRestore {
        selection: saved.selection(vec![variant()]),
        deployment,
    }
}

#[test]
fn startup_restores_the_selected_model_before_the_status_request_finishes() {
    let mut state = ChatState::default();
    let id = state
        .begin_saved_restore(preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9")))
        .expect("启动恢复");

    assert!(!state.preference_loading());
    assert!(state.status_loading());
    assert_eq!(
        state.selected_model().as_ref().map(ChatModel::id),
        Some("catalog:hf-mirror:13:Qwen/Qwen3-8B:4:main")
    );
    assert!(state.selected_model().is_some());
    assert_eq!(
        state.finish_saved_restore(id, Ok(restored(DeploymentRestore::NotTracked))),
        None
    );
    assert!(!state.status_loading());
    assert!(!state.is_model_ready(state.selected_model_id().expect("已选模型")));
}

#[test]
fn matching_ready_task_restores_chat_readiness_without_preparation() {
    let mut state = ChatState::default();
    let id = state
        .begin_saved_restore(preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9")))
        .expect("启动恢复");
    assert_eq!(
        state.finish_saved_restore(
            id,
            Ok(restored(DeploymentRestore::Ready {
                route_model_id: "restored-qwen".into(),
                actual_sha256: DIGEST.into(),
                local_path: "/freshly-verified/model.gguf".into(),
            })),
        ),
        None
    );

    let selected_id = state.selected_model_id().expect("模型仍选中").to_string();
    assert!(state.is_model_ready(&selected_id));
    state.set_draft("你好".into());
    assert!(matches!(
        state.send_message(),
        Some(ChatAction::Generate(_))
    ));
}

#[test]
fn explicit_failure_starts_only_one_recovery_and_keeps_the_exact_variant() {
    let mut state = ChatState::default();
    let id = state
        .begin_saved_restore(preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9")))
        .expect("启动恢复");
    let run_id = state
        .finish_saved_restore(id, Ok(restored(DeploymentRestore::RetryRequired)))
        .expect("失败任务仅触发一次恢复");
    assert!(state.saved_preference().expect("偏好").restore_attempted);

    let hardware = Hardware {
        platform: Some(Platform::Linux),
        ram_bytes: Some(8 * GIB),
        disk_bytes: Some(8 * GIB),
        ..Hardware::default()
    };
    state.finish_model_resolution(
        run_id,
        Ok(ModelResolution {
            hardware,
            variants: vec![variant()],
            reason: None,
        }),
    );
    let request = state
        .initialization_request(run_id)
        .expect("自动恢复选择相同 Variant");
    assert_eq!(request.variant.id, "Q4_K_M.gguf");
    assert_eq!(request.variant.expected_sha256, DIGEST);
}

#[test]
fn exhausted_retry_cancelled_and_unknown_states_preserve_selection_without_starting_work() {
    for outcome in [
        DeploymentRestore::RetryRequired,
        DeploymentRestore::Cancelled,
        DeploymentRestore::Hold("状态未知".into()),
    ] {
        let mut saved = preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9"));
        if outcome == DeploymentRestore::RetryRequired {
            saved.restore_attempted = true;
        }
        let mut state = ChatState::default();
        let id = state.begin_saved_restore(saved).expect("启动恢复");
        assert_eq!(
            state.finish_saved_restore(id, Ok(restored(outcome.clone()))),
            None
        );
        assert!(state.selected_model().is_some());
        assert!(state.status_error().is_some());
        assert!(!state.is_busy());
        assert_eq!(
            state.manual_preparation_allowed(),
            outcome == DeploymentRestore::RetryRequired || outcome == DeploymentRestore::Cancelled
        );
    }
}

#[test]
fn status_query_error_and_identity_mismatch_never_start_a_deployment() {
    let mut state = ChatState::default();
    let id = state
        .begin_saved_restore(preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9")))
        .expect("启动恢复");
    let error = ChatError {
        kind: ErrorKind::NotConnected,
        operation: Operation::Status,
        reason: "查询超时".into(),
    };
    assert_eq!(state.finish_saved_restore(id, Err(error)), None);
    assert!(state.selected_model().is_some());
    assert!(state.status_error().is_some());
    assert!(!state.manual_preparation_allowed());

    let mut state = ChatState::default();
    let id = state
        .begin_saved_restore(preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9")))
        .expect("启动恢复");
    let mut mismatch = restored(DeploymentRestore::RetryRequired);
    mismatch.selection.version.revision = "another-revision".into();
    assert_eq!(state.finish_saved_restore(id, Ok(mismatch)), None);
    assert!(state.selected_model().is_some());
    assert!(state.status_error().is_some());
    assert!(!state.manual_preparation_allowed());
}

#[test]
fn taskless_saved_selection_is_not_deployed_automatically() {
    let mut saved = preference(None);
    saved.variant_id = Some(variant().id);
    saved.checksum = Some(variant().expected_sha256);
    let mut state = ChatState::default();
    let id = state.begin_saved_restore(saved).expect("启动恢复");
    assert_eq!(
        state.finish_saved_restore(id, Ok(restored(DeploymentRestore::NotTracked))),
        None
    );
    assert!(state.selected_model().is_some());
    assert!(!state.is_busy());
    assert!(state.status_error().is_some());
    assert!(state.manual_preparation_allowed());
    let run_id = state
        .start_saved_preparation_manually()
        .expect("用户主动开始准备");
    assert_eq!(
        state.preparation().map(|preparation| preparation.run_id),
        Some(run_id)
    );
    assert!(!state.saved_preference().expect("偏好").restore_attempted);
}

#[test]
fn recovery_guard_is_persistable_before_any_automatic_request_starts() {
    let mut state = ChatState::default();
    let id = state
        .begin_saved_restore(preference(Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9")))
        .expect("启动恢复");
    let run_id = state
        .finish_saved_restore(id, Ok(restored(DeploymentRestore::RetryRequired)))
        .expect("只认领一次自动恢复");

    state.block_saved_auto_restore(run_id);

    assert!(!state.is_busy());
    assert_eq!(
        state.preparation().map(|preparation| preparation.stage),
        Some(PreparationStage::AwaitingStart)
    );
    assert!(state.manual_preparation_allowed());
    assert!(state.saved_preference().expect("偏好").restore_attempted);
    assert!(state.start_saved_preparation_manually().is_some());
}
