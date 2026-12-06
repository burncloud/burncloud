use super::{
    backend::{ChatBackend, LocalBackend, LOCAL_DIGEST as DEMO_DIGEST, SIMULATED_REPLY_SEGMENTS},
    catalog::{CatalogSelection, CatalogVersion, VersionStatus},
    model::{
        format_bytes, gib, resource_label, ChatError, ChatModel, ErrorKind, GenerationEvent, Gpu,
        Hardware as DemoHardware, HardwareEvent, MessageRole, ModelResolution, ModelVariant,
        Operation, Platform as DemoPlatform, PreparationEvent, PreparationStage, PreparedModel,
        GIB,
    },
    state::{ChatAction, ChatState, GenerationPlan, ReasoningEffort},
};

#[test]
fn resource_display_rounds_and_formats_download_sizes() {
    let bytes = 15 * GIB + 299 * GIB / 1_000;

    assert_eq!(gib(bytes), "15.30");
    assert_eq!(resource_label(Some(bytes)), "15.30 GiB");
    assert_eq!(format_bytes(12 * 1024 * 1024 + 512 * 1024), "12.50 MiB");
    assert_eq!(format_bytes(512), "512 B");
}
use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

fn immediate<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::noop();
    match pin!(future).as_mut().poll(&mut Context::from_waker(waker)) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("此测试替身不得依赖真实等待"),
    }
}
fn catalog() -> Vec<ChatModel> {
    immediate(LocalBackend.search(String::new())).expect("本地目录")
}
fn chat() -> ChatState {
    let mut state = ChatState::default();
    state.set_test_models(catalog());
    state
}
fn select(state: &mut ChatState, id: &str) -> bool {
    let Some(request) = state.begin_selection(id) else {
        return false;
    };
    state.finish_selection(request, immediate(LocalBackend.model_status(id.into())));
    true
}
fn hardware(platform: DemoPlatform) -> DemoHardware {
    let (cpu, gpu) = match platform {
        DemoPlatform::Windows => ("x64 CPU · 8 核", "独立 GPU"),
        DemoPlatform::MacOs => ("Apple CPU · 8 核", "Apple GPU"),
        DemoPlatform::Linux => ("x64 CPU · 8 核", "Linux GPU"),
        DemoPlatform::Other => ("Unknown CPU", "Unknown GPU"),
    };
    DemoHardware {
        platform: Some(platform),
        cpu: Some(cpu.into()),
        gpus: Some(vec![Gpu {
            name: gpu.into(),
            available_bytes: Some(8 * GIB),
        }]),
        ram_bytes: Some(24 * GIB),
        disk_bytes: Some(128 * GIB),
    }
}
fn detected(state: &mut ChatState, id: u64, hardware: DemoHardware) {
    for event in [
        HardwareEvent::Cpu(hardware.cpu.clone().expect("CPU")),
        HardwareEvent::Gpus(hardware.gpus.clone().expect("GPU")),
        HardwareEvent::Memory(hardware.ram_bytes),
        HardwareEvent::Disk(hardware.disk_bytes),
    ] {
        state.hardware_event(id, event);
    }
    state.finish_hardware(id, Ok(hardware));
}
fn prepared(state: &ChatState) -> PreparedModel {
    let p = state.preparation().expect("卡片");
    PreparedModel {
        route_model_id: None,
        model: p.model.clone(),
        variant: p.variant().expect("版本").clone(),
        actual_sha256: p.variant().expect("版本").expected_sha256.clone(),
        local_path: path(
            p.hardware.platform.unwrap_or(DemoPlatform::Windows),
            p.model.id(),
            p.variant_id.as_deref().expect("版本"),
        ),
    }
}
fn path(platform: DemoPlatform, model: &str, variant: &str) -> String {
    let name = model.replace(':', "-");
    match platform {
        DemoPlatform::Windows => format!(r"C:\BurnCloud\models\{name}-{variant}.gguf"),
        DemoPlatform::MacOs => format!("/Users/user/BurnCloud/models/{name}-{variant}.gguf"),
        DemoPlatform::Linux => format!("/home/user/BurnCloud/models/{name}-{variant}.gguf"),
        DemoPlatform::Other => format!("/tmp/BurnCloud/models/{name}-{variant}.gguf"),
    }
}
fn tick(state: &mut ChatState, id: u64) -> Option<GenerationPlan> {
    let p = state.preparation().expect("卡片").clone();
    if p.run_id != id {
        return None;
    }
    let event = match p.stage {
        PreparationStage::Detecting => {
            detected(state, id, hardware(DemoPlatform::Windows));
            return None;
        }
        PreparationStage::Downloading => {
            state.preparation_event(
                id,
                PreparationEvent::DownloadProgress {
                    completed: 100,
                    total: Some(100),
                },
            );
            PreparationEvent::Downloaded
        }
        PreparationStage::Verifying => {
            let digest = p.variant().expect("版本").expected_sha256.clone();
            PreparationEvent::Verified {
                expected: digest.clone(),
                actual: digest,
                path: prepared(state).local_path,
            }
        }
        PreparationStage::LoadingPackage => PreparationEvent::PackageLoaded,
        PreparationStage::Deploying => PreparationEvent::Deployed,
        PreparationStage::HealthChecking => PreparationEvent::Healthy,
        PreparationStage::Reporting => {
            state.preparation_event(id, PreparationEvent::Reported);
            return state.finish_preparation(id, Ok(prepared(state)));
        }
        _ => return None,
    };
    state.preparation_event(id, event);
    None
}
fn failure(state: &mut ChatState, id: u64, reason: &str) -> Option<GenerationPlan> {
    let stage = state.preparation().expect("卡片").stage;
    let error = ChatError {
        kind: ErrorKind::ExecutionFailed,
        operation: Operation::Initialize(stage),
        reason: reason.into(),
    };
    if stage == PreparationStage::Detecting {
        state.finish_hardware(id, Err(error));
        None
    } else {
        state.finish_preparation(id, Err(error))
    }
}
fn chunk(state: &mut ChatState, plan: &GenerationPlan, content: &str) -> bool {
    state.generation_event(plan, GenerationEvent::Content(content.into()))
}

use crate::app::router::routes::Route;

const MODEL: &str = "qwen3:8b";
const READY_MODEL: &str = "llama3.2:1b";

fn selected_chat() -> ChatState {
    let mut state = chat();
    assert!(select(&mut state, MODEL));
    state
}

fn start(state: &mut ChatState) -> u64 {
    let id = state.preparation().expect("已选演示模型应有卡片").run_id;
    state.start_preparation(id).expect("等待或失败任务可以开始")
}

fn send_pending(state: &mut ChatState) -> u64 {
    state.set_draft("请介绍这个模型".into());
    match state.send_message() {
        Some(ChatAction::Prepare(id)) => id,
        _ => panic!("未就绪模型应进入初始化"),
    }
}

fn reach(state: &mut ChatState, id: u64, target: PreparationStage) {
    for _ in 0..24 {
        let stage = state.preparation().expect("流程应存在").stage;
        if stage == target {
            return;
        }
        if stage == PreparationStage::SelectingVariant {
            assert!(state.choose_variant(id, "q4"));
        } else {
            assert!(tick(state, id).is_none());
        }
    }
    panic!("演示流程没有到达目标阶段 {target:?}");
}

fn complete(state: &mut ChatState, id: u64) -> Option<GenerationPlan> {
    reach(state, id, PreparationStage::Reporting);
    let generation = tick(state, id);
    assert_eq!(
        state.preparation().expect("流程应存在").stage,
        PreparationStage::Ready
    );
    generation
}

#[test]
fn selected_catalog_model_resolution_populates_variants_and_hardware() {
    let mut state = ChatState::default();
    let run_id = state
        .accept_catalog(
            CatalogSelection {
                name: "Qwen3-8B".into(),
                preset: Some("qwen3-8b".into()),
                version: CatalogVersion {
                    verified_variants: Vec::new(),
                    name: "Qwen3-8B".into(),
                    model: "Qwen/Qwen3-8B".into(),
                    source: "modelscope".into(),
                    revision: "master".into(),
                    resource_url:
                        "https://modelscope.cn/models/Qwen/Qwen3-8B/files?Revision=master".into(),
                    variants: Vec::new(),
                },
            },
            VersionStatus::Downloadable,
            Vec::new(),
        )
        .expect("目录模型应启动准备流程");
    let hardware = hardware(DemoPlatform::Windows);
    for event in [
        HardwareEvent::Cpu(hardware.cpu.clone().expect("CPU")),
        HardwareEvent::Gpus(hardware.gpus.clone().expect("GPU")),
        HardwareEvent::Memory(hardware.ram_bytes),
        HardwareEvent::Disk(hardware.disk_bytes),
    ] {
        state.hardware_event(run_id, event);
    }
    state.finish_model_resolution(
        run_id,
        Ok(ModelResolution {
            hardware,
            variants: vec![ModelVariant {
                id: "Qwen3-8B-GGUF/qwen3-8b-q4_k_m.gguf".into(),
                quantization: "Q4_K_M".into(),
                runtime: "llama.cpp".into(),
                artifact_source: "https://example.invalid/qwen.gguf".into(),
                expected_sha256:
                    "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                        .into(),
                ram_bytes: 4 * GIB,
                vram_bytes: 3 * GIB,
                disk_bytes: 2 * GIB,
                file_size_bytes: None,
            }],
            reason: None,
        }),
    );
    let preparation = state.preparation().expect("流程卡片");
    assert_eq!(preparation.stage, PreparationStage::SelectingVariant);
    assert_eq!(
        preparation.model.variants[0].id,
        "Qwen3-8B-GGUF/qwen3-8b-q4_k_m.gguf"
    );
    assert_eq!(preparation.hardware.max_vram(), Some(8 * GIB));
}

#[test]
fn initial_chat_is_empty_and_does_not_select_a_model() {
    let state = ChatState::default();
    assert_eq!(state.conversations().len(), 1);
    assert!(state
        .active_conversation()
        .expect("初始新会话")
        .messages
        .is_empty());
    assert_eq!(state.selected_model_id(), None);
    assert_eq!(state.selected_model(), None);
    assert_eq!(state.reasoning_effort(), ReasoningEffort::High);
    assert!(!state.can_send());
    assert!(!state.is_busy());
    assert!(!state.is_generating());
    assert!(!state.model_menu_open());
    assert_eq!(state.preparation(), None);
}

#[test]
fn message_without_a_model_opens_search_and_preserves_draft() {
    let mut state = chat();
    state.set_draft("先保留我的问题".into());
    assert!(state.can_send());
    assert!(state.send_message().is_none());
    assert!(state.model_menu_open());
    assert_eq!(state.draft(), "先保留我的问题");
    assert_eq!(state.selected_model_id(), None);
    assert!(state
        .active_conversation()
        .expect("新会话")
        .messages
        .is_empty());
}

#[test]
fn model_and_hardware_display_copy_has_no_demo_labels() {
    let models = catalog();
    let mut labels: Vec<_> = models
        .iter()
        .flat_map(|model| [model.name.as_str(), model.description.as_str()])
        .collect();
    labels.extend(SIMULATED_REPLY_SEGMENTS);
    for platform in [
        DemoPlatform::Windows,
        DemoPlatform::MacOs,
        DemoPlatform::Linux,
    ] {
        let hardware = hardware(platform);
        assert!(!hardware.cpu.as_deref().expect("CPU").contains("演示"));
        labels.push(platform.label());
        assert!(!path(platform, MODEL, "q4").to_lowercase().contains("demo"));
    }
    for label in labels {
        for marker in ["演示", "示例", "模拟"] {
            assert!(!label.contains(marker), "界面文案不应包含标签：{label}");
        }
    }
}

#[test]
fn selecting_unready_model_waits_and_repeated_selection_does_not_add_cards() {
    let mut state = selected_chat();
    let before = state.preparation().expect("待启动卡片").clone();
    assert_eq!(before.stage, PreparationStage::AwaitingStart);
    assert_eq!(before.hardware_events.len(), 0);
    assert!(!state.is_busy());
    assert!(!state.is_model_ready(MODEL));
    assert!(select(&mut state, MODEL));
    assert_eq!(state.preparation(), Some(&before));
    assert_eq!(state.active_conversation().expect("会话").messages.len(), 1);
    assert!(!select(&mut state, "unknown"));
    assert_eq!(state.selected_model_id(), Some(MODEL));
}

#[test]
fn ready_model_does_not_create_a_preparation_card() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    assert!(state.is_model_ready(READY_MODEL));
    assert!(state.preparation().is_none());
    state.set_draft("直接聊天".into());
    assert!(matches!(
        state.send_message(),
        Some(ChatAction::Generate(_))
    ));
    assert!(state.is_generating());
}

#[test]
fn hardware_callbacks_are_deterministic_and_version_selection_waits_for_user() {
    let mut state = selected_chat();
    let id = start(&mut state);
    let hardware = hardware(DemoPlatform::Windows);
    let events = [
        HardwareEvent::Cpu(hardware.cpu.clone().expect("CPU")),
        HardwareEvent::Gpus(hardware.gpus.clone().expect("GPU")),
        HardwareEvent::Memory(hardware.ram_bytes),
        HardwareEvent::Disk(hardware.disk_bytes),
    ];
    for (index, event) in events.into_iter().enumerate() {
        state.hardware_event(id, event);
        assert_eq!(
            state.preparation().expect("流程").progress(),
            Some(((index + 1) * 25) as u8)
        );
        assert_eq!(
            state.preparation().expect("流程").stage,
            PreparationStage::Detecting
        );
    }
    assert!(state.initialization_request(id).is_none());
    state.finish_hardware(id, Ok(hardware));
    assert_eq!(
        state.preparation().expect("流程").stage,
        PreparationStage::SelectingVariant
    );
    assert!(state.initialization_request(id).is_none());
    assert!(!state.choose_variant(id, "invalid"));
    assert!(!state.choose_variant(id + 1, "q4"));
    assert!(state.choose_variant(id, "q8"));
    assert!(!state.choose_variant(id, "q8"));
    for percent in [20, 40, 60, 80, 100] {
        state.preparation_event(
            id,
            PreparationEvent::DownloadProgress {
                completed: percent,
                total: Some(100),
            },
        );
        assert_eq!(
            state.preparation().expect("流程").progress(),
            Some(percent as u8)
        );
    }
    assert_eq!(
        state.preparation().expect("流程").stage,
        PreparationStage::Downloading
    );
    state.preparation_event(id, PreparationEvent::Downloaded);
    assert_eq!(
        state.preparation().expect("流程").stage,
        PreparationStage::Verifying
    );
}

#[test]
fn resources_match_at_the_boundary_and_report_each_shortfall() {
    let models = catalog();
    let model = models
        .iter()
        .find(|model| model.id() == "qwen3.6-max")
        .expect("不足夹具");
    let variant = &model.variants[0];
    let mut hardware = hardware(DemoPlatform::Windows);
    hardware.ram_bytes = Some(variant.ram_bytes);
    hardware.gpus.as_mut().expect("GPU")[0].available_bytes = Some(variant.vram_bytes);
    hardware.disk_bytes = Some(variant.disk_bytes);
    assert!(variant.fits(&hardware));
    assert!(variant.shortfall(&hardware).is_empty());
    for resource in ["内存", "显存", "磁盘"] {
        let mut insufficient = hardware.clone();
        match resource {
            "内存" => insufficient.ram_bytes = Some(variant.ram_bytes - GIB),
            "显存" => {
                insufficient.gpus.as_mut().expect("GPU")[0].available_bytes =
                    Some(variant.vram_bytes - GIB)
            }
            _ => insufficient.disk_bytes = Some(variant.disk_bytes - GIB),
        }
        assert!(!variant.fits(&insufficient));
        let reason = variant.shortfall(&insufficient);
        assert!(reason.contains(resource));
        assert!(reason.contains("差 1.00 GiB"));
    }
    let mut state = chat();
    assert!(select(&mut state, model.id()));
    let id = start(&mut state);
    detected(&mut state, id, hardware);
    assert!(state.choose_variant(id, "q8"));
}

#[test]
fn undeclared_vram_does_not_block_external_variant_without_a_detectable_gpu() {
    let variant = ModelVariant {
        id: "external-q4".into(),
        quantization: "Q4_K_M".into(),
        runtime: "llama.cpp".into(),
        artifact_source: "https://example.invalid/model.gguf".into(),
        expected_sha256: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            .into(),
        ram_bytes: 4 * GIB,
        vram_bytes: 0,
        disk_bytes: 2 * GIB,
        file_size_bytes: None,
    };
    let hardware = DemoHardware {
        platform: Some(DemoPlatform::Windows),
        cpu: Some("测试 CPU".into()),
        gpus: Some(Vec::new()),
        ram_bytes: Some(8 * GIB),
        disk_bytes: Some(4 * GIB),
    };

    assert!(variant.fits(&hardware));
    assert!(!variant.shortfall(&hardware).contains("显存"));
}

#[test]
fn insufficient_hardware_stops_and_restores_the_pending_message() {
    let mut state = chat();
    assert!(select(&mut state, "qwen3.6-max"));
    let id = send_pending(&mut state);
    detected(&mut state, id, hardware(DemoPlatform::Windows));
    let preparation = state.preparation().expect("失败卡片");
    assert_eq!(preparation.stage, PreparationStage::Failed);
    let error = &preparation.error.as_ref().expect("不足原因").reason;
    for field in [
        "内存要求 96.00 GiB",
        "差 72.00 GiB",
        "显存要求 48.00 GiB",
        "差 40.00 GiB",
        "磁盘要求 256.00 GiB",
        "差 128.00 GiB",
    ] {
        assert!(error.contains(field), "{error}");
    }
    assert!(preparation.local_path.is_none());
    assert_eq!(state.draft(), "请介绍这个模型");
    assert!(!state.choose_variant(id, "q8"));
    assert!(state.close_preparation(id));
    assert!(state.preparation().expect("摘要仍在").collapsed);
}

#[test]
fn filtered_versions_cannot_be_chosen_even_with_a_forged_action() {
    let mut hardware = hardware(DemoPlatform::Linux);
    hardware.gpus = Some(Vec::new());
    let mut state = chat();
    assert!(select(&mut state, MODEL));
    let id = start(&mut state);
    detected(&mut state, id, hardware);
    assert!(!state.choose_variant(id, "q8"));
    assert!(state.choose_variant(id, "q4"));
}

#[test]
fn every_platform_has_a_complete_demo_flow_and_platform_specific_path() {
    for (platform, prefix) in [
        (DemoPlatform::Windows, r"C:\BurnCloud\models\"),
        (DemoPlatform::MacOs, "/Users/user/BurnCloud/models/"),
        (DemoPlatform::Linux, "/home/user/BurnCloud/models/"),
    ] {
        let mut state = chat();
        assert!(select(&mut state, MODEL));
        let id = start(&mut state);
        detected(&mut state, id, hardware(platform));
        assert!(complete(&mut state, id).is_none());
        let preparation = state.preparation().expect("成功卡片");
        assert_eq!(preparation.variant_id.as_deref(), Some("q4"));
        assert_eq!(preparation.actual_digest.as_deref(), Some(DEMO_DIGEST));
        assert!(preparation
            .local_path
            .as_deref()
            .expect("示例路径")
            .starts_with(prefix));
        assert!(!preparation
            .local_path
            .as_deref()
            .expect("示例路径")
            .contains("qwen3:8b"));
        assert!(state.is_model_ready(MODEL));
        assert!(state.close_preparation(id));
        assert!(state.preparation().expect("结果摘要").collapsed);
    }
}

#[test]
fn verification_requires_an_explicit_matching_digest() {
    let mut state = selected_chat();
    let id = send_pending(&mut state);
    reach(&mut state, id, PreparationStage::Verifying);
    assert!(!state.is_model_ready(MODEL));
    state.preparation_event(
        id,
        PreparationEvent::Verified {
            expected: DEMO_DIGEST.into(),
            actual: "sha256:wrong".into(),
            path: "test.gguf".into(),
        },
    );
    let preparation = state.preparation().expect("校验失败");
    assert_eq!(preparation.stage, PreparationStage::Failed);
    assert_eq!(preparation.local_path, None);
    assert!(preparation
        .error
        .as_ref()
        .expect("错误")
        .reason
        .contains("摘要不一致"));
    assert_eq!(state.draft(), "请介绍这个模型");
    assert!(!state.is_model_ready(MODEL));
    let failed = state.clone();
    state.preparation_event(
        id,
        PreparationEvent::Verified {
            expected: DEMO_DIGEST.into(),
            actual: DEMO_DIGEST.into(),
            path: "test.gguf".into(),
        },
    );
    assert_eq!(state, failed);
}

#[test]
fn failure_at_each_running_stage_stops_and_does_not_mark_ready() {
    for stage in [
        PreparationStage::Detecting,
        PreparationStage::Downloading,
        PreparationStage::Verifying,
        PreparationStage::LoadingPackage,
        PreparationStage::Deploying,
        PreparationStage::HealthChecking,
        PreparationStage::Reporting,
    ] {
        let mut state = selected_chat();
        let id = send_pending(&mut state);
        reach(&mut state, id, stage);
        assert!(!state.is_model_ready(MODEL));
        assert!(failure(&mut state, id, "演示阶段故障").is_none());
        let preparation = state.preparation().expect("失败卡片");
        assert_eq!(preparation.stage, PreparationStage::Failed);
        assert_eq!(
            preparation.error.as_ref().expect("错误阶段").operation,
            Operation::Initialize(stage)
        );
        assert_eq!(preparation.local_path, None);
        assert!(!state.is_model_ready(MODEL));
        assert!(!state.is_busy());
        assert_eq!(state.draft(), "请介绍这个模型");
        assert!(state
            .active_conversation()
            .expect("会话")
            .messages
            .iter()
            .all(|message| message.role == MessageRole::System));
    }
}

#[test]
fn only_reporting_success_marks_ready_and_resumes_pending_message_once() {
    let mut state = selected_chat();
    let id = send_pending(&mut state);
    assert!(state.draft().is_empty());
    let generation = complete(&mut state, id).expect("自动续聊");
    assert!(state.is_generation_active(&generation));
    assert_eq!(state.conversations()[0].title, "请介绍这个模型");
    let conversation = state.active_conversation().expect("会话");
    assert_eq!(
        conversation
            .messages
            .iter()
            .filter(|message| message.preparation.is_some())
            .count(),
        1
    );
    assert_eq!(
        conversation
            .messages
            .iter()
            .filter(|message| message.role == MessageRole::User)
            .count(),
        1
    );
    assert!(tick(&mut state, id).is_none());
    assert!(state.send_message().is_none());
    state.generation_event(
        &generation,
        GenerationEvent::Thinking("正在组织回复内容。".into()),
    );
    for segment in SIMULATED_REPLY_SEGMENTS {
        assert!(chunk(&mut state, &generation, segment));
    }
    assert!(state.complete_generation(&generation, Ok(Some(metrics()))));
    let reply = state
        .active_conversation()
        .expect("会话")
        .messages
        .last()
        .expect("回复");
    assert_eq!(reply.content, SIMULATED_REPLY_SEGMENTS.concat());
    assert_eq!(reply.thinking.as_deref(), Some("正在组织回复内容。"));
    assert_eq!(reply.metrics.as_ref().expect("回复指标").node, "本地节点");
    assert!(!state.is_busy());
}

#[test]
fn generation_failure_preserves_partial_streamed_content() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("长回复发生中断".into());
    let plan = state.begin_generation().expect("生成计划");
    assert!(chunk(&mut state, &plan, "已收到的部分"));
    assert!(chunk(&mut state, &plan, "回复内容"));

    let error = ChatError {
        kind: ErrorKind::ExecutionFailed,
        operation: Operation::Generate,
        reason: "数据面连续 120 秒没有返回数据".into(),
    };
    assert!(state.complete_generation(&plan, Err(error)));

    let message = state
        .active_conversation()
        .expect("原会话")
        .messages
        .last()
        .expect("原助手消息");
    assert_eq!(message.content, "已收到的部分回复内容");
    assert_eq!(
        message.error.as_ref().map(|error| error.reason.as_str()),
        Some("数据面连续 120 秒没有返回数据")
    );
    assert!(!message.streaming);
    assert!(!state.is_generating());
}

#[test]
fn download_without_pending_message_does_not_send_an_unsent_draft() {
    let mut state = selected_chat();
    state.set_draft("尚未点击发送".into());
    let id = start(&mut state);
    assert!(complete(&mut state, id).is_none());
    assert_eq!(state.draft(), "尚未点击发送");
    assert!(!state.is_generating());
    assert_eq!(state.active_conversation().expect("会话").messages.len(), 1);
}

#[test]
fn busy_task_blocks_duplicate_start_model_changes_and_conversation_mutations() {
    let mut state = selected_chat();
    let conversation_id = state.active_conversation().expect("会话").id.clone();
    let id = send_pending(&mut state);
    assert!(state.start_preparation(id).is_none());
    assert!(state.send_message().is_none());
    assert!(!state.choose_variant(id, "q4"));
    assert!(!state.close_preparation(id));
    assert!(!select(&mut state, READY_MODEL));
    assert!(!state.select_conversation(&conversation_id));
    assert!(!state.delete_conversation(&conversation_id));
    state.new_conversation();
    assert_eq!(state.conversations().len(), 1);
    state.set_draft("不应覆盖待发消息".into());
    assert!(state.draft().is_empty());
    state.toggle_model_menu();
    assert!(!state.model_menu_open());
    state.set_reasoning_effort(ReasoningEffort::Low);
    assert_eq!(state.reasoning_effort(), ReasoningEffort::High);
    reach(&mut state, id, PreparationStage::SelectingVariant);
    assert!(state.is_busy());
    assert!(!select(&mut state, READY_MODEL));
}

#[test]
fn closing_variant_choice_restores_draft_and_preserves_a_summary() {
    let mut state = selected_chat();
    let id = send_pending(&mut state);
    reach(&mut state, id, PreparationStage::SelectingVariant);
    assert!(state.close_preparation(id));
    assert_eq!(state.draft(), "请介绍这个模型");
    let preparation = state.preparation().expect("摘要");
    assert!(preparation.collapsed);
    assert_eq!(preparation.stage, PreparationStage::Cancelled);
    assert!(!state.is_busy());
    assert!(!state.choose_variant(id, "q4"));
    assert!(tick(&mut state, id).is_none());
    assert_eq!(state.active_conversation().expect("会话").messages.len(), 1);
}

#[test]
fn retry_resets_progress_and_rejects_late_events_from_the_previous_run() {
    let mut state = selected_chat();
    let old_id = send_pending(&mut state);
    reach(&mut state, old_id, PreparationStage::Downloading);
    assert!(failure(&mut state, old_id, "网络失败").is_none());
    let new_id = start(&mut state);
    assert_ne!(old_id, new_id);
    let restarted = state.clone();
    assert!(tick(&mut state, old_id).is_none());
    assert!(failure(&mut state, old_id, "迟到错误").is_none());
    assert_eq!(state, restarted);
    assert_eq!(state.preparation().expect("重试卡片").progress(), Some(0));
    assert!(state.preparation().expect("重试卡片").variant_id.is_none());
    assert!(complete(&mut state, new_id).is_none());
    assert_eq!(state.draft(), "请介绍这个模型");
    assert_eq!(
        state
            .active_conversation()
            .expect("同一卡片")
            .messages
            .len(),
        1
    );
}

#[test]
fn ready_state_is_shared_by_conversations_but_reset_in_a_new_client_session() {
    let mut state = selected_chat();
    let id = start(&mut state);
    assert!(complete(&mut state, id).is_none());
    let original = state.active_conversation().expect("会话").id.clone();
    state.new_conversation();
    assert_eq!(state.selected_model_id(), Some(MODEL));
    assert!(state.preparation().is_none());
    state.set_draft("无需再次部署".into());
    assert!(matches!(
        state.send_message(),
        Some(ChatAction::Generate(_))
    ));
    drop(state.interrupt_active_generations());
    assert!(state.select_conversation(&original));
    assert!(state.is_model_ready(MODEL));
    assert!(!ChatState::default().is_model_ready(MODEL));
}

#[test]
fn empty_message_generation_interruption_and_stale_chunks_are_safe() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft(" \n ".into());
    assert!(!state.can_send());
    assert!(state.begin_generation().is_none());
    state.set_draft("第一条消息".into());
    let plan = state.begin_generation().expect("就绪模型");
    assert!(chunk(&mut state, &plan, "部分内容"));
    drop(state.interrupt_active_generations());
    assert!(!chunk(&mut state, &plan, "迟到分段"));
    assert!(!state.complete_generation(&plan, Ok(None)));
    assert!(!state.is_generating());
    let message = state
        .active_conversation()
        .expect("会话")
        .messages
        .last()
        .expect("回复");
    assert_eq!(message.content, "部分内容");
    assert!(!message.streaming);
    assert_eq!(
        message.error.as_ref().expect("中断原因").kind,
        ErrorKind::Cancelled
    );
    state.set_draft("中断后的新问题".into());
    let follow_up = state.begin_generation().expect("中断后可继续提问");
    assert!(follow_up
        .request
        .messages
        .iter()
        .all(|history| history.content != "部分内容"));
    assert!(follow_up
        .request
        .messages
        .iter()
        .all(|history| history.content != "第一条消息"));
}

#[test]
fn failed_generation_turn_is_excluded_but_kept_visible() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));

    state.set_draft("成功提问".into());
    let successful = state.begin_generation().expect("首轮请求");
    assert!(state.generation_event(&successful, GenerationEvent::Content("成功回复".into())));
    assert!(state.complete_generation(&successful, Ok(None)));

    state.set_draft("失败提问".into());
    let failed = state.begin_generation().expect("失败请求");
    assert!(state.generation_event(&failed, GenerationEvent::Content("不完整片段".into())));
    assert!(state.complete_generation(
        &failed,
        Err(ChatError {
            kind: ErrorKind::ExecutionFailed,
            operation: Operation::Generate,
            reason: "模拟数据面失败".into(),
        })
    ));

    let failed_assistant = state
        .active_conversation()
        .expect("会话")
        .messages
        .last()
        .expect("失败回复保留在界面状态中");
    assert_eq!(failed_assistant.content, "不完整片段");
    assert!(failed_assistant.error.is_some());

    state.set_draft("再次提问".into());
    let follow_up = state.begin_generation().expect("后续请求");
    let history = &follow_up.request.messages;
    assert_eq!(
        history
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "成功提问"),
            (MessageRole::Assistant, "成功回复"),
            (MessageRole::User, "再次提问"),
        ]
    );
    assert!(state
        .active_conversation()
        .expect("会话")
        .messages
        .iter()
        .any(|message| message.role == MessageRole::User && message.content == "失败提问"));
}

#[test]
fn restored_partial_generation_remains_excluded_from_future_context() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("未完成的问题".into());
    let plan = state.begin_generation().expect("开始生成");
    assert!(state.generation_event(&plan, GenerationEvent::Content("未完成的部分回复".into())));
    assert!(state.complete_generation(
        &plan,
        Err(ChatError {
            kind: ErrorKind::ExecutionFailed,
            operation: Operation::Generate,
            reason: "模拟连接中断".into(),
        })
    ));

    let restored = ChatState::from_history(state.history_snapshot());
    let conversation = restored.active_conversation().expect("恢复的会话");
    assert_eq!(conversation.messages.len(), 2);
    assert_eq!(
        conversation.messages[1]
            .error
            .as_ref()
            .map(|error| error.kind),
        Some(ErrorKind::Cancelled)
    );
    assert!(
        !restored.history_snapshot().conversations[0].messages[1].completed,
        "失败的部分回复在恢复后仍必须保持未完成"
    );
}

#[test]
fn empty_failed_generation_turn_is_excluded_but_remains_visible() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));

    state.set_draft("无响应的失败问题".into());
    let failed = state.begin_generation().expect("失败请求");
    assert!(state.complete_generation(
        &failed,
        Err(ChatError {
            kind: ErrorKind::ExecutionFailed,
            operation: Operation::Generate,
            reason: "模拟 503".into(),
        })
    ));

    let conversation = state.active_conversation().expect("会话");
    assert_eq!(conversation.messages.len(), 2);
    assert_eq!(conversation.messages[1].content, "");
    assert!(conversation.messages[1].error.is_some());

    state.set_draft("失败后的新问题".into());
    let follow_up = state.begin_generation().expect("后续请求");
    assert_eq!(
        follow_up
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![(MessageRole::User, "失败后的新问题")]
    );
    assert!(state
        .active_conversation()
        .expect("会话")
        .messages
        .iter()
        .any(|message| message.content == "无响应的失败问题"));
}

#[test]
fn retry_reuses_failed_turn_without_duplicating_or_reusing_partial_output() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));

    state.set_draft("成功提问".into());
    let successful = state.begin_generation().expect("首轮请求");
    assert!(state.generation_event(&successful, GenerationEvent::Content("成功回复".into())));
    assert!(state.complete_generation(&successful, Ok(None)));

    state.set_draft("待重试问题".into());
    let failed = state.begin_generation().expect("失败请求");
    assert!(state.generation_event(&failed, GenerationEvent::Content("不应复用的片段".into())));
    assert!(state.complete_generation(
        &failed,
        Err(ChatError {
            kind: ErrorKind::ExecutionFailed,
            operation: Operation::Generate,
            reason: "模拟数据面失败".into(),
        })
    ));

    let conversation_id = state.active_conversation().expect("会话").id.clone();
    let assistant_index = state.active_conversation().expect("会话").messages.len() - 1;
    let visible_count = state.active_conversation().expect("会话").messages.len();
    assert!(state.can_retry_generation(&conversation_id, assistant_index));
    let retry = state
        .retry_generation(&conversation_id, assistant_index)
        .expect("可重试最近失败轮次");
    assert_eq!(
        state.active_conversation().expect("会话").messages.len(),
        visible_count
    );
    assert_eq!(
        retry
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "成功提问"),
            (MessageRole::Assistant, "成功回复"),
            (MessageRole::User, "待重试问题"),
        ]
    );
    assert!(state.generation_event(&retry, GenerationEvent::Content("重试成功".into())));
    assert!(state.complete_generation(&retry, Ok(None)));
    let assistant = &state.active_conversation().expect("会话").messages[assistant_index];
    assert_eq!(assistant.content, "重试成功");
    assert!(assistant.error.is_none());

    state.set_draft("下一问".into());
    let follow_up = state.begin_generation().expect("重试成功后可继续对话");
    assert_eq!(
        follow_up
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "成功提问"),
            (MessageRole::Assistant, "成功回复"),
            (MessageRole::User, "待重试问题"),
            (MessageRole::Assistant, "重试成功"),
            (MessageRole::User, "下一问"),
        ]
    );
}

#[test]
fn incomplete_generation_continues_from_preserved_partial_text_without_polluting_history() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("长回复问题".into());
    let plan = state.begin_generation().expect("开始生成");
    assert!(state.generation_event(&plan, GenerationEvent::Content("已经生成的部分".into())));
    assert!(state.complete_generation(
        &plan,
        Err(ChatError {
            kind: ErrorKind::Incomplete,
            operation: Operation::Generate,
            reason: "回复未完成，请手动继续".into(),
        })
    ));

    let conversation_id = state.active_conversation().expect("会话").id.clone();
    let assistant_index = state.active_conversation().expect("会话").messages.len() - 1;
    let continued = state
        .retry_generation(&conversation_id, assistant_index)
        .expect("未完成回复应支持继续");
    assert_eq!(
        continued
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "长回复问题"),
            (MessageRole::Assistant, "已经生成的部分"),
            (
                MessageRole::User,
                "请从上一条回复结束处继续，不要重复已经完成的内容。"
            ),
        ]
    );
    let assistant = &state.active_conversation().expect("会话").messages[assistant_index];
    assert_eq!(assistant.content, "已经生成的部分");
    assert!(assistant.streaming);
    assert!(assistant.error.is_none());

    assert!(state.generation_event(&continued, GenerationEvent::Content("后来补完".into())));
    assert!(state.complete_generation(&continued, Ok(None)));
    assert_eq!(
        state.active_conversation().expect("会话").messages[assistant_index].content,
        "已经生成的部分后来补完"
    );

    state.set_draft("下一问".into());
    let follow_up = state.begin_generation().expect("完整回复应进入后续上下文");
    assert_eq!(
        follow_up
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "长回复问题"),
            (MessageRole::Assistant, "已经生成的部分后来补完"),
            (MessageRole::User, "下一问"),
        ]
    );
}

#[test]
fn context_budget_failure_restores_question_and_removes_unstarted_turn() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("这条问题暂时无法放入模型上下文".into());
    let plan = state.begin_generation().expect("开始生成");
    assert!(state.complete_generation(
        &plan,
        Err(ChatError {
            kind: ErrorKind::ContextBudget,
            operation: Operation::Generate,
            reason: "当前问题超过模型上下文窗口".into(),
        })
    ));

    assert_eq!(state.draft(), "这条问题暂时无法放入模型上下文");
    assert!(state
        .active_conversation()
        .expect("会话")
        .messages
        .is_empty());
    assert!(!state.is_generating());
    assert_eq!(
        state.generation_notice(),
        Some("当前问题超过模型上下文窗口")
    );
}

#[test]
fn context_budget_failure_during_manual_continue_preserves_partial_reply() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("生成一段长回复".into());
    let initial = state.begin_generation().expect("开始生成");
    assert!(state.generation_event(&initial, GenerationEvent::Content("已有的部分回复".into())));
    assert!(state.complete_generation(
        &initial,
        Err(ChatError {
            kind: ErrorKind::Incomplete,
            operation: Operation::Generate,
            reason: "回复尚未完成".into(),
        })
    ));

    let conversation_id = state.active_conversation().expect("会话").id.clone();
    let assistant_index = state.active_conversation().expect("会话").messages.len() - 1;
    let continued = state
        .retry_generation(&conversation_id, assistant_index)
        .expect("继续不完整回复");
    assert!(continued.request.continue_incomplete);
    assert!(state.complete_generation(
        &continued,
        Err(ChatError {
            kind: ErrorKind::ContextBudget,
            operation: Operation::Generate,
            reason: "继续回复超过模型上下文".into(),
        })
    ));

    let assistant = &state.active_conversation().expect("会话").messages[assistant_index];
    assert_eq!(assistant.content, "已有的部分回复");
    assert_eq!(
        assistant.error.as_ref().map(|error| error.kind),
        Some(ErrorKind::ContextBudget)
    );
    assert!(!assistant.streaming);
    assert_eq!(state.generation_notice(), Some("继续回复超过模型上下文"));
    assert!(state.draft().is_empty());
    let retry = state
        .retry_generation(&conversation_id, assistant_index)
        .expect("保留的未完成回复仍可手动继续");
    assert!(retry.request.continue_incomplete);
    assert!(retry
        .request
        .messages
        .iter()
        .any(|message| message.content == "已有的部分回复"));
}

#[test]
fn scheduler_wait_status_is_visible_and_cancellation_clears_it() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("排队问题".into());
    let plan = state.begin_generation().expect("开始生成");
    assert!(state.generation_event(
        &plan,
        GenerationEvent::Status("模型繁忙，2 秒后自动重试…".into())
    ));
    assert_eq!(state.generation_status(), Some("模型繁忙，2 秒后自动重试…"));
    drop(state.interrupt_active_generations());
    assert_eq!(state.generation_status(), None);
}
#[test]
fn sidebar_reasoning_and_menus_still_work() {
    let mut state = chat();
    state.toggle_sidebar();
    assert!(state.sidebar_collapsed());
    state.toggle_sidebar();
    state.collapse_sidebar();
    assert!(state.sidebar_collapsed());
    for (effort, label, position) in [
        (ReasoningEffort::Low, "低", 0),
        (ReasoningEffort::Medium, "中", 33),
        (ReasoningEffort::High, "高", 67),
        (ReasoningEffort::ExtraHigh, "极高", 100),
    ] {
        state.set_reasoning_effort(effort);
        assert_eq!(state.reasoning_effort(), effort);
        assert_eq!(effort.label(), label);
        assert_eq!(effort.position_percent(), position);
    }
    assert_eq!(ReasoningEffort::ALL.len(), 4);
    state.toggle_model_menu();
    assert!(state.model_menu_open());
    state.close_menus();
    assert!(!state.model_menu_open());
}

#[test]
fn copy_and_thinking_only_modify_the_target_assistant_message() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("测试复制".into());
    let plan = state.begin_generation().expect("生成计划");
    assert!(chunk(&mut state, &plan, "演示回复"));
    assert!(state.generation_event(&plan, GenerationEvent::Thinking("思考".into())));
    assert!(state.complete_generation(&plan, Ok(None)));
    let id = state.active_conversation().expect("会话").id.clone();
    assert!(state.mark_message_copied(&id, 1, true));
    assert!(state.active_conversation().expect("会话").messages[1].copied);
    assert!(!state.mark_message_copied(&id, 0, true));
    assert!(!state.mark_message_copied("missing", 1, true));
    assert!(!state.mark_message_copied(&id, 99, true));
    assert!(!state.generation_event(&plan, GenerationEvent::Thinking("思考".into())));
    assert!(state.toggle_thinking(&id, 1));
    assert!(!state.active_conversation().expect("会话").messages[1].thinking_open);
    assert!(!state.toggle_thinking(&id, 0));
}

#[test]
fn generation_continues_and_completes_in_its_origin_conversation_after_switch() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("切换期间继续生成".into());
    let plan = state.begin_generation().expect("生成计划");
    let origin_conversation = plan.conversation_id.clone();

    state.new_conversation();
    let new_conversation = state.active_conversation().expect("新会话").id.clone();
    assert_ne!(origin_conversation, new_conversation);
    assert!(state.is_generation_active(&plan));
    assert!(chunk(&mut state, &plan, "后台续写"));
    assert!(state.complete_generation(&plan, Ok(None)));
    assert!(!state.is_generating());
    assert!(state.is_active_conversation(&new_conversation));

    assert!(state.select_conversation(&origin_conversation));
    let reply = state
        .active_conversation()
        .expect("原会话")
        .messages
        .last()
        .expect("助手回复");
    assert_eq!(reply.content, "后台续写");
    assert!(!reply.streaming);
}

#[test]
fn overlapping_generations_update_their_own_messages_and_remain_active_until_done() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));

    state.set_draft("第一条问题".into());
    let first = state.begin_generation().expect("第一条生成");
    state.set_draft("第二条问题".into());
    let second = state
        .begin_generation()
        .expect("生成期间仍可发送第二条问题");

    assert!(state.is_generating());
    assert!(chunk(&mut state, &first, "第一条回复"));
    assert!(chunk(&mut state, &second, "第二条回复"));
    assert!(state.complete_generation(&second, Ok(None)));
    assert!(state.is_generating(), "第一条回复仍在生成");
    assert!(state.complete_generation(&first, Ok(None)));
    assert!(!state.is_generating());

    let messages = &state.active_conversation().expect("会话").messages;
    assert_eq!(messages[1].content, "第一条回复");
    assert_eq!(messages[3].content, "第二条回复");
    assert!(!messages[1].streaming);
    assert!(!messages[3].streaming);
}

#[test]
fn context_budget_failure_does_not_remove_a_later_active_turn() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));

    state.set_draft("第一条问题".into());
    let first = state.begin_generation().expect("第一条生成");
    state.set_draft("第二条问题".into());
    let second = state.begin_generation().expect("并行生成");

    assert!(state.complete_generation(
        &first,
        Err(ChatError {
            kind: ErrorKind::ContextBudget,
            operation: Operation::Generate,
            reason: "当前问题超过模型上下文窗口".into(),
        })
    ));
    assert!(!state.is_generation_active(&first));
    assert!(state.is_generation_active(&second));
    assert_eq!(state.draft(), "");
    let messages = &state.active_conversation().expect("会话").messages;
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0].content, "第一条问题");
    assert_eq!(
        messages[1].error.as_ref().map(|error| error.kind),
        Some(ErrorKind::ContextBudget)
    );
    assert!(messages[3].streaming);

    assert!(chunk(&mut state, &second, "第二条回复"));
    assert!(state.complete_generation(&second, Ok(None)));
    assert_eq!(
        state.active_conversation().expect("会话").messages[3].content,
        "第二条回复"
    );
}

#[test]
fn generations_in_separate_conversations_complete_without_cross_writing() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    state.set_draft("first conversation".into());
    let first = state.begin_generation().expect("first generation");
    let first_conversation = first.conversation_id.clone();

    state.new_conversation();
    state.set_draft("second conversation".into());
    let second = state.begin_generation().expect("second generation");
    let second_conversation = second.conversation_id.clone();
    assert_ne!(first_conversation, second_conversation);

    assert!(chunk(&mut state, &first, "first reply"));
    assert!(chunk(&mut state, &second, "second reply"));
    assert!(state.complete_generation(&first, Ok(None)));
    assert!(state.is_generating());
    assert!(state.complete_generation(&second, Ok(None)));
    assert!(!state.is_generating());

    assert!(state.select_conversation(&first_conversation));
    assert_eq!(
        state.active_conversation().expect("first").messages[1].content,
        "first reply"
    );
    assert!(state.select_conversation(&second_conversation));
    assert_eq!(
        state.active_conversation().expect("second").messages[1].content,
        "second reply"
    );
}

#[test]
fn conversation_switch_and_delete_keep_a_valid_empty_workspace() {
    let mut state = chat();
    assert!(select(&mut state, READY_MODEL));
    let first = state.active_conversation().expect("会话").id.clone();
    state.new_conversation();
    let second = state.active_conversation().expect("会话").id.clone();
    assert_ne!(first, second);
    assert_eq!(state.selected_model_id(), Some(READY_MODEL));
    assert!(state.select_conversation(&first));
    assert!(!state.select_conversation("missing"));
    assert!(state.delete_conversation(&first));
    assert!(state.is_active_conversation(&second));
    assert!(state.delete_conversation(&second));
    assert_eq!(state.conversations().len(), 1);
    assert_eq!(state.selected_model_id(), None);
    assert!(state
        .active_conversation()
        .expect("新会话")
        .messages
        .is_empty());
    assert!(!state.delete_conversation("missing"));
}

#[tokio::test]
async fn public_chat_home_component_builds_without_external_services() {
    let mut dom = dioxus::prelude::VirtualDom::new(super::ChatHome);
    dom.rebuild_in_place();
}

#[test]
fn routes_keep_chat_aliases_and_buyer_workbench() {
    assert!(matches!("/".parse::<Route>(), Ok(Route::Home {})));
    assert!(matches!("/home".parse::<Route>(), Ok(Route::PublicHome {})));
    assert!(matches!("/buyer".parse::<Route>(), Ok(Route::Buyer {})));
    assert!(matches!(
        "/buyer/playground".parse::<Route>(),
        Ok(Route::Playground {})
    ));
    assert!(matches!(
        "/buyer/chat".parse::<Route>(),
        Ok(Route::BuyerChatRoute {})
    ));
}

#[test]
fn an_old_waiting_card_cannot_restart_a_model_prepared_in_another_conversation() {
    let mut state = selected_chat();
    let old_conversation = state.active_conversation().expect("原会话").id.clone();
    let old_run = state.preparation().expect("等待卡片").run_id;
    state.new_conversation();
    let new_run = start(&mut state);
    assert!(complete(&mut state, new_run).is_none());
    assert!(state.select_conversation(&old_conversation));
    assert!(state.is_model_ready(MODEL));
    assert!(state.start_preparation(old_run).is_none());
    state.set_draft("已经就绪，不重新下载".into());
    assert!(matches!(
        state.send_message(),
        Some(ChatAction::Generate(_))
    ));
}

#[test]
fn historical_cards_and_out_of_phase_digest_events_cannot_drive_the_current_task() {
    let mut state = selected_chat();
    let old_id = state.preparation().expect("首个卡片").run_id;
    assert!(select(&mut state, "qwen3:4b"));
    let current_id = start(&mut state);
    let before = state.clone();
    assert!(failure(&mut state, old_id, "迟到错误").is_none());
    state.preparation_event(
        current_id,
        PreparationEvent::Verified {
            expected: DEMO_DIGEST.into(),
            actual: DEMO_DIGEST.into(),
            path: "test.gguf".into(),
        },
    );
    assert!(!state.close_preparation(old_id));
    assert_ne!(state, before);
    assert_eq!(
        state.preparation().expect("流程").stage,
        PreparationStage::Failed
    );
}

fn metrics() -> super::model::InferenceMetrics {
    super::model::InferenceMetrics {
        tokens_per_second: 10.0,
        ttft_ms: 1,
        node: "本地节点".into(),
        cost_usd: 0.0,
        prompt_tokens: 1,
        completion_tokens: 2,
    }
}

#[path = "backend_tests.rs"]
mod backend_tests;

#[test]
fn artifact_ready_remains_running_without_changing_other_stages() {
    for stage in [
        PreparationStage::Detecting,
        PreparationStage::Downloading,
        PreparationStage::Verifying,
        PreparationStage::ArtifactReady,
        PreparationStage::LoadingPackage,
        PreparationStage::Deploying,
        PreparationStage::HealthChecking,
        PreparationStage::Reporting,
    ] {
        assert!(stage.is_running(), "{stage:?} 应处于运行中");
    }
    for stage in [
        PreparationStage::AwaitingStart,
        PreparationStage::SelectingVariant,
        PreparationStage::Ready,
        PreparationStage::Failed,
        PreparationStage::Cancelled,
    ] {
        assert!(!stage.is_running(), "{stage:?} 不应处于运行中");
    }
}

fn catalog_downloading() -> (ChatState, u64) {
    let mut state = ChatState::default();
    let selection = CatalogSelection {
        name: "测试模型".into(),
        preset: None,
        version: CatalogVersion {
            verified_variants: Vec::new(),
            name: "测试版本".into(),
            model: "test/model".into(),
            source: "modelscope".into(),
            revision: "master".into(),
            resource_url: "https://modelscope.cn/models/test/model/files?Revision=master".into(),
            variants: Vec::new(),
        },
    };
    let id = state
        .accept_catalog(selection, VersionStatus::Downloadable, Vec::new())
        .expect("开始");
    state.finish_model_resolution(
        id,
        Ok(ModelResolution {
            hardware: hardware(DemoPlatform::Windows),
            variants: vec![ModelVariant {
                id: "q4".into(),
                quantization: "q4".into(),
                runtime: "llama.cpp".into(),
                artifact_source: "https://example.invalid/model.gguf".into(),
                expected_sha256: DEMO_DIGEST.into(),
                ram_bytes: GIB,
                vram_bytes: 0,
                disk_bytes: GIB,
                file_size_bytes: None,
            }],
            reason: None,
        }),
    );
    assert!(state.choose_variant(id, "q4"));
    state.preparation_event(
        id,
        PreparationEvent::DownloadTaskCreated {
            task_id: "42".into(),
        },
    );
    (state, id)
}

#[test]
fn verified_catalog_artifact_clears_download_cancel_responsibility() {
    let (mut state, id) = catalog_downloading();
    state.preparation_event(id, PreparationEvent::Downloaded);
    let event = PreparationEvent::Verified {
        expected: DEMO_DIGEST.into(),
        actual: DEMO_DIGEST.into(),
        path: "  模型.gguf ".into(),
    };
    state.preparation_event(id + 1, event.clone());
    assert_eq!(
        state.preparation().expect("卡片").stage,
        PreparationStage::Verifying
    );
    state.preparation_event(id, event);
    let p = state.preparation().expect("卡片");
    assert_eq!(p.stage, PreparationStage::ArtifactReady);
    assert_eq!(p.actual_digest.as_deref(), Some(DEMO_DIGEST));
    assert_eq!(p.local_path.as_deref(), Some("  模型.gguf "));
    assert_eq!(p.download_task_id, None);
    assert!(!state.is_model_ready(p.model.id()));
    assert_eq!(state.request_preparation_cancel(id), None);
    assert_eq!(
        state.preparation().expect("卡片").stage,
        PreparationStage::Cancelled
    );
}

#[test]
fn unfinished_catalog_download_still_returns_cancel_id() {
    for verifying in [false, true] {
        let (mut state, id) = catalog_downloading();
        if verifying {
            state.preparation_event(id, PreparationEvent::Downloaded);
        }
        assert_eq!(state.request_preparation_cancel(id).as_deref(), Some("42"));
        let error = ChatError {
            kind: ErrorKind::NotConnected,
            operation: Operation::Initialize(PreparationStage::Downloading),
            reason: "取消失败".into(),
        };
        assert!(state.finish_preparation_cancellation(id, error));
        assert_eq!(
            state.preparation().expect("卡片").stage,
            PreparationStage::Failed
        );
    }
}

fn catalog_artifact() -> (ChatState, u64, PreparedModel) {
    let (mut state, id) = catalog_downloading();
    state.preparation_event(id, PreparationEvent::Downloaded);
    state.preparation_event(
        id,
        PreparationEvent::Verified {
            expected: DEMO_DIGEST.into(),
            actual: DEMO_DIGEST.into(),
            path: "model.gguf".into(),
        },
    );
    let p = state.preparation().expect("卡片");
    let ready = PreparedModel {
        route_model_id: None,
        model: p.model.clone(),
        variant: p.variant().expect("版本").clone(),
        actual_sha256: DEMO_DIGEST.into(),
        local_path: "model.gguf".into(),
    };
    (state, id, ready)
}

#[test]
fn deployment_route_status_updates_only_the_current_ready_run() {
    let (mut state, run_id, artifact) = catalog_artifact();
    assert!(state.begin_catalog_deployment(run_id, &artifact));
    let mut deployed = artifact;
    deployed.route_model_id = Some("route-model-from-deployment".into());
    assert!(state
        .finish_catalog_deployment(run_id, deployed, Ok(()))
        .is_none());

    state.set_deployment_route_status(run_id, "routable".into());
    assert_eq!(
        state
            .preparation()
            .expect("就绪卡片")
            .route_status
            .as_deref(),
        Some("routable")
    );

    state.set_deployment_route_status(run_id, "unknown".into());
    assert_eq!(
        state
            .preparation()
            .expect("就绪卡片")
            .route_status
            .as_deref(),
        Some("routable")
    );
    state.set_deployment_route_status(run_id + 1, "lost".into());
    assert_eq!(
        state
            .preparation()
            .expect("就绪卡片")
            .route_status
            .as_deref(),
        Some("routable")
    );
}

#[test]
fn catalog_deployment_claim_is_unique_and_requires_matching_credentials() {
    for corruption in 0..4 {
        let (mut state, id, mut ready) = catalog_artifact();
        match corruption {
            0 => ready.model.name.push('x'),
            1 => ready.variant.id.push('x'),
            2 => ready.actual_sha256 = format!("sha256:{}", "b".repeat(64)),
            _ => ready.local_path.push('x'),
        }
        assert!(!state.begin_catalog_deployment(id, &ready));
        let p = state.preparation().expect("卡片");
        assert_eq!(p.stage, PreparationStage::Failed);
        assert_eq!(
            p.error.as_ref().expect("错误").kind,
            ErrorKind::InvalidResult
        );
    }
    let (mut state, id, ready) = catalog_artifact();
    assert!(!state.begin_catalog_deployment(id + 1, &ready));
    assert!(state.begin_catalog_deployment(id, &ready));
    assert!(!state.begin_catalog_deployment(id, &ready));
    assert_eq!(
        state.preparation().expect("卡片").stage,
        PreparationStage::Deploying
    );
    let mut deployed = ready.clone();
    deployed.route_model_id = Some("route-model-from-deployment".into());
    assert!(state
        .finish_catalog_deployment(id, deployed, Ok(()))
        .is_none());
    assert_eq!(
        state.preparation().expect("卡片").stage,
        PreparationStage::Ready
    );
    assert!(state.is_model_ready(ready.model.id()));
    state.set_draft("你好".into());
    let request = state.begin_generation().expect("已部署模型可生成");
    assert_eq!(
        request.request.prepared.route_model_id.as_deref(),
        Some("route-model-from-deployment")
    );
}

#[test]
fn catalog_deployment_without_route_model_id_is_not_marked_ready() {
    for route_model_id in [None, Some("  ".to_string())] {
        let (mut state, id, artifact) = catalog_artifact();
        let model_id = artifact.model.id().to_owned();
        assert!(state.begin_catalog_deployment(id, &artifact));

        let mut deployed = artifact;
        deployed.route_model_id = route_model_id;
        assert!(state
            .finish_catalog_deployment(id, deployed, Ok(()))
            .is_none());
        let preparation = state.preparation().expect("准备卡片");
        assert_eq!(preparation.stage, PreparationStage::Failed);
        assert!(preparation
            .error
            .as_ref()
            .is_some_and(|error| error.reason.contains("路由模型标识")));
        assert!(!state.is_model_ready(&model_id));
    }
}

#[test]
fn catalog_deployment_failures_and_stale_results_preserve_state() {
    for stage in [
        PreparationStage::Deploying,
        PreparationStage::HealthChecking,
    ] {
        let (mut state, id, ready) = catalog_artifact();
        assert!(state.begin_catalog_deployment(id, &ready));
        let error = ChatError {
            kind: ErrorKind::ExecutionFailed,
            operation: Operation::Initialize(stage),
            reason: "部署错误".into(),
        };
        assert!(state
            .finish_catalog_deployment(id, ready.clone(), Err(error))
            .is_none());
        let p = state.preparation().expect("卡片");
        assert_eq!(p.stage, PreparationStage::Failed);
        assert_eq!(
            p.error.as_ref().expect("错误").operation,
            Operation::Initialize(stage)
        );
        assert!(!state.is_model_ready(ready.model.id()));
    }
    let (mut state, id, ready) = catalog_artifact();
    assert!(state.begin_catalog_deployment(id, &ready));
    assert_eq!(state.request_preparation_cancel(id), None);
    let cancelled = state.clone();
    assert!(state.finish_catalog_deployment(id, ready, Ok(())).is_none());
    assert_eq!(state, cancelled);
}

#[test]
fn old_deployment_success_and_failure_do_not_change_restarted_run() {
    for old_result in [
        Ok(()),
        Err(ChatError {
            kind: ErrorKind::Timeout,
            operation: Operation::Initialize(PreparationStage::Deploying),
            reason: "旧错误".into(),
        }),
    ] {
        let (mut state, old_id, ready) = catalog_artifact();
        assert!(state.begin_catalog_deployment(old_id, &ready));
        assert_eq!(state.request_preparation_cancel(old_id), None);
        state.set_draft("新运行草稿".into());
        let selection = ready.model.catalog_selection.clone().expect("目录选择");
        let new_id = state
            .accept_catalog(
                selection,
                VersionStatus::Downloadable,
                vec![ready.variant.clone()],
            )
            .expect("重启目录运行");
        assert_ne!(new_id, old_id);
        state.finish_model_resolution(
            new_id,
            Ok(ModelResolution {
                hardware: hardware(DemoPlatform::Windows),
                variants: vec![ready.variant.clone()],
                reason: None,
            }),
        );
        assert!(state.choose_variant(new_id, &ready.variant.id));
        let before = state.clone();
        assert!(state
            .finish_catalog_deployment(old_id, ready.clone(), old_result)
            .is_none());
        assert!(!state.begin_catalog_deployment(old_id, &ready));
        assert_eq!(state, before);
        assert_eq!(state.draft(), "新运行草稿");
        assert!(!state.is_model_ready(ready.model.id()));
    }
}

#[test]
fn duplicate_verified_callbacks_cannot_reclaim_deployment() {
    let (mut state, id, ready) = catalog_artifact();
    let event = PreparationEvent::Verified {
        expected: DEMO_DIGEST.into(),
        actual: DEMO_DIGEST.into(),
        path: "model.gguf".into(),
    };
    state.preparation_event(id, event.clone());
    assert!(state.begin_catalog_deployment(id, &ready));
    state.preparation_event(id, event);
    assert!(!state.begin_catalog_deployment(id, &ready));
    assert_eq!(
        state.preparation().expect("卡片").stage,
        PreparationStage::Deploying
    );
}

#[test]
fn downloaded_event_accepts_a_stale_progress_snapshot() {
    let mut state = selected_chat();
    let run_id = start(&mut state);
    reach(&mut state, run_id, PreparationStage::Downloading);
    state.preparation_event(
        run_id,
        PreparationEvent::DownloadProgress {
            completed: 3,
            total: Some(100),
        },
    );
    state.preparation_event(run_id, PreparationEvent::Downloaded);
    let preparation = state.preparation().expect("下载流程");
    assert_eq!(preparation.stage, PreparationStage::Verifying);
    assert!(preparation.error.is_none());
}

#[test]
fn progress_ratio_keeps_fractional_progress_visible_for_large_files() {
    let mut state = selected_chat();
    let run_id = start(&mut state);
    reach(&mut state, run_id, PreparationStage::Downloading);
    state.preparation_event(
        run_id,
        PreparationEvent::DownloadProgress {
            completed: 1,
            total: Some(10_000),
        },
    );
    let ratio = state
        .preparation()
        .expect("下载流程")
        .progress_ratio()
        .expect("已知总大小");
    assert!(ratio > 0.0 && ratio < 1.0);
}

#[test]
fn stale_resolution_error_and_download_progress_do_not_overwrite_current_run() {
    let mut state = selected_chat();
    let id = start(&mut state);
    let before = state.clone();
    state.finish_model_resolution(
        id.wrapping_sub(1),
        Err(ChatError {
            kind: ErrorKind::Timeout,
            operation: Operation::Resolve,
            reason: "旧请求超时".into(),
        }),
    );
    assert_eq!(state, before);
    reach(&mut state, id, PreparationStage::Downloading);
    for completed in [5, 3] {
        state.preparation_event(
            id,
            PreparationEvent::DownloadProgress {
                completed,
                total: Some(10),
            },
        );
    }
    assert_eq!(state.preparation().expect("当前运行").completed_bytes, 5);
    state.finish_preparation(
        id,
        Err(ChatError {
            kind: ErrorKind::Cancelled,
            operation: Operation::Initialize(PreparationStage::Downloading),
            reason: "远端取消".into(),
        }),
    );
    assert_eq!(
        state.preparation().expect("当前运行").stage,
        PreparationStage::Cancelled
    );
}
fn complete_chat_reply(state: &mut ChatState, generation: &GenerationPlan, reply: &str) {
    assert!(state.generation_event(generation, GenerationEvent::Content(reply.into()),));
    assert!(state.complete_generation(generation, Ok(None)));
}

fn state_with_qwen_and_deepseek_turns() -> ChatState {
    let mut state = selected_chat();
    let qwen_run = send_pending(&mut state);
    let qwen_generation = complete(&mut state, qwen_run).expect("千问首轮生成");
    complete_chat_reply(&mut state, &qwen_generation, "我是千问模型。");

    assert!(state.set_model("deepseek-r1:1.5b"));
    let deepseek_run = start(&mut state);
    assert!(complete(&mut state, deepseek_run).is_none());
    state.set_draft("请介绍一下 DeepSeek 的特点。".into());
    let deepseek_generation = state.begin_generation().expect("DeepSeek 新一轮生成");
    complete_chat_reply(
        &mut state,
        &deepseek_generation,
        "DeepSeek 是一个模型系列。",
    );
    state
}

#[test]
fn switching_models_keeps_one_conversation_and_hides_old_context_from_new_model() {
    let mut state = selected_chat();
    let qwen_run = send_pending(&mut state);
    let qwen_generation = complete(&mut state, qwen_run).expect("千问首轮生成");
    complete_chat_reply(&mut state, &qwen_generation, "我是千问模型。");
    let conversation_id = state.active_conversation().expect("千问会话").id.clone();

    state.set_draft("你是什么模型？".into());
    assert!(state.set_model("deepseek-r1:1.5b"));
    assert_eq!(
        state.active_conversation().expect("当前会话").id,
        conversation_id
    );
    assert_eq!(state.conversations().len(), 1);
    assert_eq!(state.draft(), "你是什么模型？");

    let deepseek_run = start(&mut state);
    assert!(complete(&mut state, deepseek_run).is_none());
    assert!(state.send_message().is_none());
    assert!(!state.is_generating());
    assert!(state.draft().is_empty());
    let active = state
        .active_conversation()
        .expect("同一会话显示两种模型消息");
    assert_eq!(active.id, conversation_id);
    assert_eq!(
        active
            .messages
            .iter()
            .filter(|message| message.preparation.is_none())
            .count(),
        4
    );
    assert!(active
        .messages
        .iter()
        .any(|message| message.content == "我是千问模型。"));
    let identity_answer = active.messages.last().expect("身份回答");
    assert_eq!(
        identity_answer.content,
        "当前应用选择的模型是「deepseek-r1:1.5b」。"
    );
    assert_eq!(
        identity_answer
            .model_identity
            .as_ref()
            .map(|identity| identity.model_id.as_str()),
        Some("deepseek-r1:1.5b")
    );
}

#[test]
fn explicit_model_identity_questions_use_the_current_model_without_generation() {
    let mut state = selected_chat();
    let run_id = start(&mut state);
    assert!(complete(&mut state, run_id).is_none());
    let conversation_id = state.active_conversation().expect("会话").id.clone();

    for question in ["你是什么模型？", "你是 DeepSeek 吗？", "你是千问吗？"] {
        state.set_draft(question.into());
        assert!(state.send_message().is_none());
        assert!(!state.is_generating());
        assert!(state.draft().is_empty());
        let conversation = state.active_conversation().expect("同一会话");
        assert_eq!(conversation.id, conversation_id);
        let answer = conversation.messages.last().expect("直接身份回答");
        assert_eq!(answer.content, "当前应用选择的模型是「qwen3:8b」。");
        assert!(!answer.streaming);
        assert!(answer.error.is_none());
        assert_eq!(
            answer
                .model_identity
                .as_ref()
                .map(|identity| identity.model_id.as_str()),
            Some("qwen3:8b")
        );
    }
}

#[test]
fn direct_identity_question_is_answered_after_first_time_preparation() {
    let mut state = selected_chat();
    state.set_draft("你是什么模型？".into());
    let run_id = match state.send_message() {
        Some(ChatAction::Prepare(run_id)) => run_id,
        _ => panic!("未就绪模型应先准备"),
    };

    assert!(complete(&mut state, run_id).is_none());
    assert!(!state.is_generating());
    let messages = &state.active_conversation().expect("会话").messages;
    let chat_messages = messages
        .iter()
        .filter(|message| message.preparation.is_none())
        .collect::<Vec<_>>();
    assert_eq!(chat_messages.len(), 2);
    assert_eq!(
        chat_messages[1].content,
        "当前应用选择的模型是「qwen3:8b」。"
    );
}

#[test]
fn general_model_discussion_still_uses_the_selected_model() {
    let mut state = selected_chat();
    let run_id = start(&mut state);
    assert!(complete(&mut state, run_id).is_none());
    state.set_draft("请比较 Qwen 和 DeepSeek 的模型特点。".into());

    let Some(ChatAction::Generate(plan)) = state.send_message() else {
        panic!("一般模型讨论应交给当前模型生成")
    };
    assert_eq!(plan.request.messages.len(), 1);
    assert_eq!(
        plan.request.messages[0].content,
        "请比较 Qwen 和 DeepSeek 的模型特点。"
    );
}

#[test]
fn switching_back_restores_only_the_original_models_context() {
    let mut state = state_with_qwen_and_deepseek_turns();
    let conversation_id = state.active_conversation().expect("同一会话").id.clone();
    assert!(select(&mut state, MODEL));
    assert_eq!(
        state.active_conversation().expect("同一会话").id,
        conversation_id
    );

    state.set_draft("千问继续提问".into());
    let qwen_follow_up = state.begin_generation().expect("切回千问后恢复其上下文");
    assert_eq!(
        qwen_follow_up
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "请介绍这个模型"),
            (MessageRole::Assistant, "我是千问模型。"),
            (MessageRole::User, "千问继续提问"),
        ],
    );
}

#[test]
fn changed_variant_source_and_digest_keep_the_conversation_but_isolate_context() {
    let mut state = selected_chat();
    let qwen_run = send_pending(&mut state);
    let qwen_generation = complete(&mut state, qwen_run).expect("千问首轮生成");
    assert!(state.generation_event(
        &qwen_generation,
        GenerationEvent::Content("旧工件回答".into()),
    ));
    assert!(state.complete_generation(&qwen_generation, Ok(None)));
    let conversation_id = state.active_conversation().expect("旧工件会话").id.clone();

    let changed_digest = format!("sha256:{}", "b".repeat(64));
    let mut models = catalog();
    let qwen = models
        .iter_mut()
        .find(|model| model.id() == MODEL)
        .expect("测试目录中的千问模型");
    qwen.variants.retain(|variant| variant.id == "q4");
    qwen.variants[0].id = "q5".into();
    qwen.variants[0].expected_sha256 = changed_digest.clone();
    qwen.variants[0].artifact_source = "https://example.invalid/qwen-v2.gguf".into();
    state.set_test_models(models);
    state.set_draft("新摘要工件问题".into());

    assert!(state.set_model(MODEL));
    let active = state.active_conversation().expect("同一会话");
    assert_eq!(active.id, conversation_id);
    assert_eq!(active.model_id.as_deref(), Some(MODEL));
    assert_eq!(state.draft(), "新摘要工件问题");

    let run_id = start(&mut state);
    reach(&mut state, run_id, PreparationStage::SelectingVariant);
    assert!(state.choose_variant(run_id, "q5"));
    assert!(complete(&mut state, run_id).is_none());
    let generation = state.begin_generation().expect("新制品生成");
    assert_eq!(generation.request.prepared.variant.id, "q5");
    assert_eq!(
        generation.request.prepared.variant.expected_sha256,
        changed_digest
    );
    assert_eq!(
        generation
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![(MessageRole::User, "新摘要工件问题")],
    );
    assert!(state
        .active_conversation()
        .expect("同一会话保留旧消息")
        .messages
        .iter()
        .any(|message| message.content == "旧工件回答"));
}

#[test]
fn failed_turn_retry_requires_its_original_artifact_and_filters_other_models() {
    let mut state = selected_chat();
    let qwen_run = send_pending(&mut state);
    let qwen_generation = complete(&mut state, qwen_run).expect("千问首轮生成");
    assert!(state.generation_event(
        &qwen_generation,
        GenerationEvent::Content("我是千问模型。".into()),
    ));
    assert!(state.complete_generation(&qwen_generation, Ok(None)));

    assert!(state.set_model("deepseek-r1:1.5b"));
    let deepseek_run = start(&mut state);
    assert!(complete(&mut state, deepseek_run).is_none());
    state.set_draft("DeepSeek 独立问题".into());
    let deepseek_generation = state.begin_generation().expect("DeepSeek 生成");
    assert!(state.generation_event(
        &deepseek_generation,
        GenerationEvent::Content("DeepSeek 回答。".into()),
    ));
    assert!(state.complete_generation(&deepseek_generation, Ok(None)));

    assert!(select(&mut state, MODEL));
    state.set_draft("千问失败问题".into());
    let failed = state.begin_generation().expect("千问失败轮次");
    assert!(state.complete_generation(
        &failed,
        Err(ChatError {
            kind: ErrorKind::ExecutionFailed,
            operation: Operation::Generate,
            reason: "模拟失败".into(),
        })
    ));
    let conversation_id = state.active_conversation().expect("同一会话").id.clone();
    let assistant_index = state
        .active_conversation()
        .expect("同一会话")
        .messages
        .len()
        - 1;

    assert!(select(&mut state, "deepseek-r1:1.5b"));
    assert!(!state.can_retry_generation(&conversation_id, assistant_index));

    assert!(select(&mut state, MODEL));
    assert!(state.can_retry_generation(&conversation_id, assistant_index));
    let retry = state
        .retry_generation(&conversation_id, assistant_index)
        .expect("切回原制品后可以重试");
    assert_eq!(
        retry
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "请介绍这个模型"),
            (MessageRole::Assistant, "我是千问模型。"),
            (MessageRole::User, "千问失败问题"),
        ]
    );
}

#[test]
fn incomplete_continuation_requires_its_original_artifact() {
    let mut state = selected_chat();
    let qwen_run = send_pending(&mut state);
    let qwen_generation = complete(&mut state, qwen_run).expect("千问首轮生成");
    assert!(state.generation_event(
        &qwen_generation,
        GenerationEvent::Content("我是千问模型。".into()),
    ));
    assert!(state.complete_generation(&qwen_generation, Ok(None)));

    assert!(state.set_model("deepseek-r1:1.5b"));
    let deepseek_run = start(&mut state);
    assert!(complete(&mut state, deepseek_run).is_none());
    state.set_draft("DeepSeek 独立问题".into());
    let deepseek_generation = state.begin_generation().expect("DeepSeek 生成");
    assert!(state.generation_event(
        &deepseek_generation,
        GenerationEvent::Content("DeepSeek 回答。".into()),
    ));
    assert!(state.complete_generation(&deepseek_generation, Ok(None)));

    assert!(select(&mut state, MODEL));
    state.set_draft("千问未完问题".into());
    let incomplete = state.begin_generation().expect("千问不完整轮次");
    assert!(state.generation_event(&incomplete, GenerationEvent::Content("千问部分回复".into()),));
    assert!(state.complete_generation(
        &incomplete,
        Err(ChatError {
            kind: ErrorKind::Incomplete,
            operation: Operation::Generate,
            reason: "回复不完整".into(),
        })
    ));
    let conversation_id = state.active_conversation().expect("同一会话").id.clone();
    let assistant_index = state
        .active_conversation()
        .expect("同一会话")
        .messages
        .len()
        - 1;

    assert!(select(&mut state, "deepseek-r1:1.5b"));
    assert!(!state.can_retry_generation(&conversation_id, assistant_index));

    assert!(select(&mut state, MODEL));
    let continued = state
        .retry_generation(&conversation_id, assistant_index)
        .expect("切回千问后可继续");
    assert!(continued.request.continue_incomplete);
    assert_eq!(
        continued
            .request
            .messages
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (MessageRole::User, "请介绍这个模型"),
            (MessageRole::Assistant, "我是千问模型。"),
            (MessageRole::User, "千问未完问题"),
            (MessageRole::Assistant, "千问部分回复"),
            (
                MessageRole::User,
                "请从上一条回复结束处继续，不要重复已经完成的内容。"
            ),
        ]
    );
    assert!(!continued
        .request
        .messages
        .iter()
        .any(|message| message.content == "DeepSeek 回答。"));
}
