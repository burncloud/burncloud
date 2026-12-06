//! Chat 首页页面组合与交互事件。

use super::{
    backend::{Callback, ChatBackend, HttpBackend},
    model::{
        format_bytes, gib, resource_label, ChatMessage, ChatModel, ErrorKind, HardwareEvent,
        MessageRole, Preparation, PreparationStage,
    },
    preference::SavedModelPreference,
    selector::CatalogPicker,
    state::{ChatAction, ChatState, GenerationPlan, ReasoningEffort},
};
use crate::shared::ui::{GlobalStyle, Icon, IconName, Logo};
use dioxus::core::{Runtime, Task};
use dioxus::prelude::*;
use keyboard_types::{Key, Modifiers};
use std::{rc::Rc, time::Duration};

/// 只在当前组件树中注入，不建立全局服务注册器。
#[derive(Clone)]
pub(super) struct BackendHandle(pub(super) Rc<dyn ChatBackend>);

#[derive(Clone, Copy)]
struct GenerationTask(Signal<Vec<(u64, Task)>>);

#[derive(Clone, Copy)]
struct PreparationTask(Signal<Option<(u64, Task)>>);

#[derive(Clone, Copy)]
struct ChatScope(ScopeId);

const LIVEVIEW_ENTER_PREVENT_DEFAULT: &str =
    "if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); }";
const MODEL_PREFERENCE_STORAGE_KEY: &str = "burncloud_chat_model_preference";

fn start_chat_window_drag(event: Event<MouseData>) {
    if event.data().trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
        crate::platform::desktop::drag_window();
    }
}
fn stop_chat_window_drag(event: Event<MouseData>) {
    event.stop_propagation();
}

// 浏览器本地记录跟随状态，避免每个流式 token 都覆盖用户的历史滚动位置。
const CHAT_SCROLL_SCRIPT: &str = r#"
const scroller = document.querySelector('.chat-message-scroll');
if (scroller) {
    const conversationId = scroller.dataset.conversationId || '';
    if (scroller.dataset.scrollConversationId !== conversationId) {
        scroller.dataset.scrollConversationId = conversationId;
        scroller.dataset.followingBottom = 'true';
    }
    if (scroller.dataset.scrollTracking !== 'true') {
        scroller.dataset.scrollTracking = 'true';
        scroller.addEventListener('scroll', () => {
            scroller.dataset.followingBottom = String(
                scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight <= 80,
            );
        }, { passive: true });
    }
    if (scroller.dataset.followingBottom === 'true') {
        scroller.scrollTop = scroller.scrollHeight;
    }
}
"#;

/// 渲染带模型搜索和初始化卡片的 Chat 工作台。
///
/// # Examples
///
/// ```
/// use burncloud_client::domains::chat::ChatHome;
/// let _page: fn() -> dioxus::prelude::Element = ChatHome;
/// ```
///
/// # Notes
///
/// `/` 和 `/home` 使用同一组件。目录来自主服务的模型选择接口，与网关共用监听端口。
/// 硬件检测与目录工件下载通过公开的 Node 接口完成；目录下载成功只表示文件已校验。
/// `ArtifactReady` 不代表模型已经部署或可以推理。
/// 桌面客户端和 LiveView 会从运行进程的本地数据目录恢复对话记录；LiveView 会话共用该文件。目录可访问不代表已部署。
/// 最近模型制品身份与部署任务 ID 保存在本机模型偏好中；启动时重新查询目录工件和部署任务状态。
#[component]
pub fn ChatHome() -> Element {
    use_context_provider(|| {
        try_consume_context::<BackendHandle>()
            .unwrap_or_else(|| BackendHandle(Rc::new(HttpBackend::default())))
    });
    use_context_provider(|| ChatScope(Runtime::current().current_scope_id()));
    #[cfg(feature = "desktop")]
    let has_desktop_history_context = try_consume_context::<crate::DesktopChatHistory>().is_some();
    #[cfg(not(feature = "desktop"))]
    let has_desktop_history_context = false;
    let local_history_enabled = super::history::local_history_enabled(has_desktop_history_context);
    let mut state = use_signal(|| {
        if let Some(initial) = try_consume_context::<ChatState>() {
            return initial;
        }
        if local_history_enabled {
            match super::history::load_state() {
                Ok(Some(state)) => return state,
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "加载本地 Chat 对话记录失败"),
            }
        }
        ChatState::default()
    });
    let task = use_signal(Vec::<(u64, Task)>::new);
    use_context_provider(|| GenerationTask(task));
    let mut preparation_task = use_signal(|| None::<(u64, Task)>);
    use_context_provider(|| PreparationTask(preparation_task));
    let mut history_save_task = use_signal(|| None::<Task>);
    let last_saved_history = use_signal(|| state.read().history_snapshot());
    let last_saved_user_messages = use_signal(|| state.read().history_user_message_count());
    use_effect(move || {
        let (is_generating, user_message_count) = {
            let snapshot = state.read();
            (
                snapshot.is_generating(),
                snapshot.history_user_message_count(),
            )
        };
        if !local_history_enabled {
            return;
        }
        let previous_user_message_count = *last_saved_user_messages.peek();
        let new_user_message = user_message_count > previous_user_message_count;
        if let Some(task) = history_save_task.peek().as_ref() {
            task.cancel();
        }
        let mut last_saved_history = last_saved_history;
        let mut last_saved_user_messages = last_saved_user_messages;
        let save_task = spawn(async move {
            // 新问题及非流式变更立即落盘；仅对连续到达的回复增量做短暂合并。
            if is_generating && !new_user_message {
                tokio::time::sleep(Duration::from_millis(350)).await;
            }
            let snapshot = state.read().history_snapshot();
            if *last_saved_history.read() == snapshot {
                return;
            }
            match super::history::save(snapshot.clone()).await {
                Ok(()) => {
                    last_saved_history.set(snapshot);
                    last_saved_user_messages.set(user_message_count);
                }
                Err(error) => tracing::warn!(%error, "保存本地 Chat 对话记录失败"),
            }
        });
        history_save_task.set(Some(save_task));
    });
    use_effect(move || {
        let snapshot = state.read();
        if !snapshot.preference_loading() {
            return;
        }
        let backend = consume_context::<BackendHandle>().0;
        spawn(async move {
            let serialized = match load_saved_preference().await {
                Ok(value) => value,
                Err(error) => {
                    tracing::warn!(%error, "读取本机 Chat 模型偏好失败");
                    state.with_mut(ChatState::finish_preference_load);
                    return;
                }
            };
            let Some(serialized) = serialized else {
                state.with_mut(ChatState::finish_preference_load);
                return;
            };
            let preference: SavedModelPreference =
                match serde_json::from_str::<SavedModelPreference>(&serialized) {
                    Ok(preference) if preference.is_valid() => preference,
                    Ok(_) => {
                        tracing::warn!("本机 Chat 模型偏好校验失败，已忽略");
                        remove_saved_preference();
                        state.with_mut(ChatState::finish_preference_load);
                        return;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "本机 Chat 模型偏好格式无效，已忽略");
                        remove_saved_preference();
                        state.with_mut(ChatState::finish_preference_load);
                        return;
                    }
                };
            let Some(id) = state.with_mut(|value| value.begin_saved_restore(preference.clone()))
            else {
                state.with_mut(ChatState::finish_preference_load);
                return;
            };
            let result = backend.restore_catalog_model(preference).await;
            let restart = state.with_mut(|value| value.finish_saved_restore(id, result));
            if let Some(run_id) = restart {
                let saved = state.read().saved_preference().cloned();
                let persisted = match saved {
                    Some(preference) => write_saved_preference(&preference).await,
                    None => Err("恢复偏好已失效".into()),
                };
                if let Err(error) = persisted {
                    tracing::warn!(%error, "无法持久化自动恢复保护，停止自动部署");
                    state.with_mut(|value| value.block_saved_auto_restore(run_id));
                } else {
                    spawn_preparation(state, run_id);
                }
            } else {
                persist_current_preference(state);
            }
        });
    });
    use_effect(move || {
        let active = state
            .read()
            .preparation()
            .and_then(|p| p.stage.is_running().then_some(p.run_id));
        let stale = preparation_task
            .peek()
            .as_ref()
            .is_some_and(|(id, _)| Some(*id) != active);
        if stale {
            if let Some((_, handle)) = preparation_task.take() {
                handle.cancel();
            }
        }
    });
    let snapshot = state.read().clone();
    let sidebar_class = if snapshot.sidebar_collapsed() {
        "chat-sidebar collapsed"
    } else {
        "chat-sidebar open"
    };
    let active_conversation_id = snapshot
        .active_conversation()
        .map(|conversation| conversation.id.clone())
        .unwrap_or_default();

    use_effect(move || {
        // 新内容到达时维持底部跟随；用户上滑后不抢回历史阅读位置。
        let _state_snapshot = state.read();
        spawn(async move {
            if let Err(error) = dioxus::document::eval(CHAT_SCROLL_SCRIPT).await {
                tracing::debug!(%error, "Chat 消息区自动滚动失败");
            }
        });
    });

    rsx! {
        GlobalStyle {}
        div {
            class: "chat-app",
            tabindex: "-1",
            onkeydown: move |event| {
                let modifiers = event.modifiers();
                match event.key() {
                    Key::Escape => {
                        state.with_mut(ChatState::close_menus);
                        focus_element(".chat-model-trigger");
                    }
                    Key::Character(character)
                        if character.eq_ignore_ascii_case("n")
                            && (modifiers.contains(Modifiers::CONTROL)
                                || modifiers.contains(Modifiers::META)) =>
                    {
                        event.prevent_default();
                        let can_start = {
                            let snapshot = state.read();
                            !snapshot.is_preparation_busy() && !snapshot.status_loading()
                        };
                        if can_start {
                            new_conversation_from_ui(state);
                        }
                    }
                    _ => {}
                }
            },
            if !snapshot.sidebar_collapsed() {
                button {
                    class: "chat-mobile-scrim",
                    r#type: "button",
                    aria_label: "关闭侧边栏",
                    onclick: move |_| state.with_mut(ChatState::toggle_sidebar),
                }
            }
            aside { class: sidebar_class,
                div { class: "chat-sidebar-header desktop-drag-region", onmousedown: start_chat_window_drag,
                    a { class: "chat-brand desktop-no-drag", onmousedown: stop_chat_window_drag, href: "/home", aria_label: "BurnCloud Chat 首页",
                        span { class: "chat-brand-logo", Logo { size: 36 } }
                        strong { "BurnCloud" }
                    }
                    if !snapshot.sidebar_collapsed() {
                        button {
                            class: "chat-icon-button desktop-no-drag",
                            onmousedown: stop_chat_window_drag,
                            r#type: "button",
                            aria_label: "折叠侧边栏",
                            aria_pressed: "false",
                            onclick: move |_| state.with_mut(ChatState::toggle_sidebar),
                            Icon { name: IconName::PanelLeftClose, size: 16 }
                        }
                    }
                }
                nav { class: "chat-conversation-list", aria_label: "会话列表",
                    button {
                        class: "chat-conversation-new",
                        r#type: "button",
                        aria_label: "新建会话",
                        disabled: snapshot.is_preparation_busy() || snapshot.status_loading(),
                        onclick: move |_| new_conversation_from_ui(state),
                        Icon { name: IconName::Plus, size: 14 }
                        span { "新会话" }
                    }
                    for conversation in snapshot.conversations().iter() {
                        {
                            let conversation_id = conversation.id.clone();
                            let delete_id = conversation.id.clone();
                            let active = snapshot.is_active_conversation(&conversation.id);
                            rsx! {
                                div {
                                    key: "{conversation.id}",
                                    class: if active { "chat-conversation active" } else { "chat-conversation" },
                                    button {
                                        class: "chat-conversation-select",
                                        r#type: "button",
                                        disabled: snapshot.is_preparation_busy() || snapshot.status_loading(),
                                        aria_current: if active { "page" } else { "false" },
                                        onclick: move |_| select_conversation_from_ui(state, conversation_id.clone()),
                                        Icon { name: IconName::Bot, size: 14 }
                                        span { class: "chat-conversation-title", {conversation.title.clone()} }
                                    }
                                    button {
                                        class: "chat-conversation-delete",
                                        r#type: "button",
                                        disabled: snapshot.is_busy(),
                                        aria_label: "删除会话",
                                        onclick: move |event| {
                                            event.stop_propagation();
                                            state.with_mut(|value| value.delete_conversation(&delete_id));
                                        },
                                        Icon { name: IconName::Trash2, size: 12 }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            main { class: "chat-main",
                if snapshot.sidebar_collapsed() {
                    button {
                        class: "chat-collapsed-toggle",
                        r#type: "button",
                        aria_label: "展开侧边栏",
                        onclick: move |_| state.with_mut(ChatState::toggle_sidebar),
                        Icon { name: IconName::PanelLeftClose, size: 16 }
                    }
                }
                section { class: "chat-content",
                    div {
                        class: "chat-message-scroll",
                        "data-conversation-id": active_conversation_id,
                        if let Some(conversation) = snapshot.active_conversation() {
                            if conversation.messages.is_empty() {
                                EmptyConversation { preference_loading: snapshot.preference_loading() }
                            } else {
                                div { class: "chat-thread",
                                    for (index, message) in conversation.messages.iter().enumerate() {
                                        ChatMessageView {
                                            key: "{conversation.id}-{index}",
                                            message: message.clone(),
                                            conversation_id: conversation.id.clone(),
                                            message_index: index,
                                            state,
                                        }
                                    }
                                    div { id: "chat-scroll-end", class: "chat-scroll-end", aria_hidden: "true" }
                                }
                            }
                        } else {
                            EmptyConversation { preference_loading: snapshot.preference_loading() }
                        }
                    }
                    ChatComposer {
                        state,
                        snapshot: snapshot.clone(),
                        on_send: move |_| start_generation(state),
                    }
                }
            }
        }
    }
}

#[component]
fn ModelSelector(state: Signal<ChatState>, selected_model: Option<ChatModel>) -> Element {
    let snapshot = state.read().clone();
    let model_name = selected_model
        .as_ref()
        .map(|model| model.name.as_str())
        .unwrap_or(if snapshot.preference_loading() {
            "正在恢复上次选择…"
        } else {
            "请输入模型名称"
        });
    let ready = selected_model
        .as_ref()
        .is_some_and(|model| snapshot.is_model_ready(model.id()));
    let reasoning_effort = snapshot.reasoning_effort();
    let menu_open = use_memo(move || state.read().model_menu_open());
    use_effect(move || {
        if menu_open() {
            focus_element(".chat-model-search-input");
        }
    });

    rsx! {
        div { class: "chat-model-selector",
            button {
                class: "chat-model-trigger", r#type: "button",
                aria_haspopup: "dialog", aria_expanded: snapshot.model_menu_open(),
                disabled: snapshot.is_busy() || snapshot.status_loading() || snapshot.preference_loading(),
                onclick: move |_| state.with_mut(ChatState::toggle_model_menu),
                span { class: if ready { "chat-online-dot" } else { "chat-online-dot pending" } }
                strong { {model_name} }
                Icon { name: IconName::ChevronDown, size: 13 }
            }
            if snapshot.model_menu_open() {
                button {
                    class: "chat-model-backdrop", r#type: "button", aria_label: "关闭模型菜单",
                    onclick: move |_| { state.with_mut(ChatState::close_menus); focus_element(".chat-model-trigger"); },
                }
                div { class: "chat-model-menu chat-model-search", role: "dialog", aria_label: "模型搜索与推理强度",
                    CatalogPicker { state, on_confirm: move |run_id| {
                        if let Some(run_id) = run_id {
                            persist_current_preference(state);
                            spawn_preparation(state, run_id);
                        }
                        focus_element(".chat-composer textarea");
                    } }
                    div { class: "chat-reasoning-heading", "推理强度" span { {reasoning_effort.label()} } }
                    div { class: "chat-reasoning-slider", role: "radiogroup", aria_label: "推理强度",
                        div { class: "chat-reasoning-track", aria_hidden: "true" }
                        div { class: "chat-reasoning-fill", style: format!("width: {}%;", reasoning_effort.position_percent()), aria_hidden: "true" }
                        for effort in ReasoningEffort::ALL {
                            button {
                                key: "{effort.label()}",
                                class: if effort == reasoning_effort { "chat-reasoning-stop selected" } else { "chat-reasoning-stop" },
                                r#type: "button", role: "radio", aria_checked: effort == reasoning_effort,
                                aria_label: format!("推理强度：{}", effort.label()), title: effort.label(),
                                style: format!("left: {}%;", effort.position_percent()),
                                onclick: move |_| state.with_mut(|value| value.set_reasoning_effort(effort)),
                            }
                        }
                    }
                }
            }
        }
    }
}

fn route_status_label(status: &str) -> &'static str {
    match status {
        "routable" => "模型已部署，可路由",
        "unroutable" => "模型已启动，等待 Router 准入",
        "saturated" => "模型运行中，当前容量已满",
        "quarantined" | "lost" => "模型暂不可路由，需要重新挂载或恢复",
        "detaching" => "模型正在停止新请求并清理挂载",
        "detached" => "模型已完成摘除",
        "failed" => "模型部署或运行时失败",
        _ => "Router 状态未知",
    }
}

#[component]
fn PreparationCard(preparation: Preparation, state: Signal<ChatState>) -> Element {
    let run_id = preparation.run_id;
    let stage = preparation.stage;
    let active = state
        .read()
        .preparation()
        .is_some_and(|current| current.run_id == run_id);
    let ready_elsewhere = state.read().is_model_ready(preparation.model.id())
        && matches!(
            stage,
            PreparationStage::AwaitingStart
                | PreparationStage::Cancelled
                | PreparationStage::Failed
        );
    let hardware = &preparation.hardware;
    let checks = [
        (
            "CPU",
            hardware.cpu.clone().unwrap_or_else(|| "未知".into()),
            preparation
                .hardware_events
                .iter()
                .any(|e| matches!(e, HardwareEvent::Cpu(_))),
        ),
        (
            "GPU",
            format!(
                "{} · 单卡最大显存容量 {}",
                hardware
                    .gpus
                    .as_ref()
                    .map(|gpus| gpus
                        .iter()
                        .map(|gpu| gpu.name.as_str())
                        .collect::<Vec<_>>()
                        .join("、"))
                    .unwrap_or_else(|| "未知".into()),
                resource_label(hardware.max_vram())
            ),
            preparation
                .hardware_events
                .iter()
                .any(|e| matches!(e, HardwareEvent::Gpus(_))),
        ),
        (
            "内存",
            format!("总量 {}", resource_label(hardware.ram_bytes)),
            preparation
                .hardware_events
                .iter()
                .any(|e| matches!(e, HardwareEvent::Memory(_))),
        ),
        (
            "磁盘",
            format!("可用 {}", resource_label(hardware.disk_bytes)),
            preparation
                .hardware_events
                .iter()
                .any(|e| matches!(e, HardwareEvent::Disk(_))),
        ),
    ];
    let variant_name = preparation
        .variant()
        .map(|variant| variant.quantization.clone());
    let expected_digest = preparation
        .variant()
        .map(|variant| variant.expected_sha256.clone())
        .unwrap_or_default();
    let progress = if stage == PreparationStage::Detecting {
        preparation.progress().map(f64::from)
    } else {
        preparation.progress_ratio()
    };
    let completed_size = format_bytes(preparation.completed_bytes);
    let total_size = preparation.total_bytes.map(format_bytes);
    let variants: Vec<_> = preparation
        .model
        .variants
        .iter()
        .filter(|variant| variant.fits(hardware))
        .map(|v| {
            (
                v.clone(),
                preparation
                    .model
                    .catalog_selection
                    .as_ref()
                    .is_some_and(|s| s.version.verified_path(v).is_some()),
            )
        })
        .collect();
    let platform = hardware
        .platform
        .map(|platform| platform.label())
        .unwrap_or("待检测");

    rsx! {
        article { class: "chat-preparation", aria_label: "模型初始化流程",
            header {
                strong { {preparation.model.name.clone()} }
                span { class: "chat-platform-badge", {platform} }
            }
            p { class: "chat-preparation-status", role: "status", aria_live: "polite",
                if ready_elsewhere { "模型已在本次客户端会话就绪；以下为先前流程记录。" } else { {stage.label()} }
            }
            if let Some(selection) = preparation.model.catalog_selection.as_ref() {
                p { class: "chat-preparation-note", "{selection.name} · {selection.version.source} · {selection.version.model} · {selection.version.revision}" }
                p { class: "chat-preparation-note", match stage {
                    PreparationStage::ArtifactReady => "模型文件已下载并完成校验，尚未部署。",
                    PreparationStage::Deploying => "模型文件已校验，正在部署。",
                    PreparationStage::HealthChecking => "模型已部署，正在检查健康状态。",
                    PreparationStage::Ready => "模型已部署并就绪。",
                    PreparationStage::Failed => "模型下载、校验或部署失败。",
                    _ => "硬件检测、模型下载和 SHA-256 摘要校验由 Node 服务完成。",
                } }
            }
            if !preparation.collapsed {
                if stage != PreparationStage::AwaitingStart {
                    dl { class: "chat-hardware",
                        for (name, detail, checked) in checks.iter() {
                            div {
                                dt { {name.to_string()} }
                                dd { {detail.clone()} }
                                span { class: if *checked { "chat-check-complete" } else { "chat-check-pending" },
                                    if *checked { "已完成" } else { "待检测" }
                                }
                            }
                        }
                    }
                }
                if matches!(stage, PreparationStage::Detecting | PreparationStage::Downloading) {
                    div { class: "chat-preparation-progress",
                        if let Some(percent) = progress {
                            progress { max: 100, value: percent, aria_label: format!("进度：{}", stage.label()) }
                            span {
                                if stage == PreparationStage::Downloading {
                                    if let Some(total) = total_size.as_deref() {
                                        "{percent:.1}% · {completed_size} / {total}"
                                    } else {
                                        "{percent:.1}% · {completed_size}"
                                    }
                                } else { "{percent:.0}%" }
                            }
                        } else { progress { aria_label: "下载进行中" } span { "已接收 {completed_size}" } }
                    }
                }
                if stage == PreparationStage::SelectingVariant {
                    div { class: "chat-variant-list", aria_label: "符合硬件要求的量化版本",
                        for (variant, downloaded) in variants {
                            button {
                                class: "chat-variant", r#type: "button", disabled: !active,
                                onclick: move |_| {
                                    if state.with_mut(|value| value.choose_variant(run_id, &variant.id)) {
                                        persist_current_preference(state);
                                        spawn_preparation(state, run_id);
                                    }
                                },
                                span {
                                    strong { {variant.quantization} }
                                    small {
                                        "最低内存 {gib(variant.ram_bytes)} GiB · "
                                        if variant.vram_bytes == 0 {
                                            "显存要求未声明"
                                        } else {
                                            "显存 {gib(variant.vram_bytes)} GiB"
                                        }
                                        " · 磁盘 {gib(variant.disk_bytes)} GiB"
                                    }
                                }
                                span { if downloaded { "使用已下载版本" } else { "下载此版本" } }
                            }
                        }
                    }
                } else if let Some(variant_name) = variant_name {
                    p { class: "chat-preparation-note", "量化版本：{variant_name}" }
                }
                if stage == PreparationStage::Verifying || preparation.actual_digest.is_some() {
                    details { class: "chat-digest",
                        summary { "校验摘要" }
                        p { "来源预期摘要" code { {expected_digest} } }
                        p { "Node 实际摘要" code { {preparation.actual_digest.as_deref().unwrap_or("等待校验")} } }
                    }
                }
                if let Some(error) = preparation.error.as_ref() {
                    p { class: "chat-preparation-error", role: "alert", "{error}" }
                }
                if let Some(path) = preparation.local_path.as_deref() {
                    p { class: "chat-local-path", "校验成功 · Node 文件路径" code { {path} } }
                } else if stage == PreparationStage::Failed {
                    p { class: "chat-preparation-note", "Node 文件路径：空；不会继续后续阶段。" }
                }
                if stage == PreparationStage::Ready {
                    if let Some(route_status) = preparation.route_status.as_deref() {
                        p { class: "chat-preparation-note", "Router：{route_status_label(route_status)}" }
                    }
                }
            }
            if active {
                div { class: "chat-preparation-actions",
                    if matches!(stage, PreparationStage::Downloading | PreparationStage::Verifying | PreparationStage::ArtifactReady | PreparationStage::Deploying | PreparationStage::HealthChecking) {
                        button { class: "chat-flow-button", r#type: "button",
                            onclick: move |_| cancel_preparation(state, run_id),
                            if matches!(stage, PreparationStage::Downloading | PreparationStage::Verifying) { "取消下载" } else { "取消部署" }
                        }
                    }
                    if matches!(stage, PreparationStage::AwaitingStart | PreparationStage::Failed | PreparationStage::Cancelled) && preparation.model.catalog_selection.is_none() && !state.read().is_model_ready(preparation.model.id()) {
                        button { class: "chat-flow-button primary", r#type: "button",
                            onclick: move |_| {
                                if let Some(id) = state.with_mut(|value| value.start_preparation(run_id)) { spawn_preparation(state, id); }
                            },
                            if stage == PreparationStage::AwaitingStart { "下载" } else { "重试" }
                        }
                    }
                    if !stage.is_running() && !preparation.collapsed {
                        button { class: "chat-flow-button", r#type: "button",
                            onclick: move |_| { state.with_mut(|value| value.close_preparation(run_id)); },
                            if stage == PreparationStage::Ready { "完成并关闭" } else { "关闭" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn EmptyConversation(preference_loading: bool) -> Element {
    rsx! {
        div { class: "chat-empty-state",
            div { class: "chat-empty-logo", Logo { size: 28 } }
            h1 { if preference_loading { "正在恢复上次选择…" } else { "请输入模型名称" } }
            p { if preference_loading { "正在查询本机保存的模型及其部署状态。" } else { "先选择模型，再发送消息。模型准备就绪后即可开始对话。" } }
        }
    }
}

#[component]
fn ChatMessageView(
    message: ChatMessage,
    conversation_id: String,
    message_index: usize,
    state: Signal<ChatState>,
) -> Element {
    if let Some(preparation) = message.preparation {
        return rsx! { PreparationCard { preparation, state } };
    }
    let is_user = message.role == MessageRole::User;
    let copied = message.copied;
    let content = message.content.clone();
    let thinking_conversation_id = conversation_id.clone();
    let copy_conversation_id = conversation_id.clone();
    let retry_conversation_id = conversation_id.clone();
    let retryable = message.error.is_some()
        && state
            .read()
            .can_retry_generation(&conversation_id, message_index);
    let continue_incomplete = message.error.as_ref().is_some_and(|error| {
        error.kind == ErrorKind::Incomplete
            || (error.kind == ErrorKind::ContextBudget && !message.content.is_empty())
    });
    let message_class = if is_user {
        "chat-message user"
    } else {
        "chat-message assistant"
    };

    rsx! {
        article { class: message_class,
            if !is_user {
                div { class: "chat-message-avatar assistant-avatar", Logo { size: 28 } }
            }
            div { class: "chat-message-body",
                if !is_user {
                    if let Some(error) = message.error.as_ref() { p { class: "chat-preparation-error", role: "alert", "{error}" } }
                    if message.streaming && content.is_empty() {
                        div { class: "chat-streaming-bubble",
                            span { class: "chat-streaming-dot" }
                            span { "正在生成回复…" }
                        }
                    } else {
                        if let Some(thinking) = message.thinking.as_deref() {
                            div { class: "chat-thinking",
                                button {
                                    class: "chat-thinking-toggle",
                                    r#type: "button",
                                    aria_expanded: message.thinking_open,
                                    onclick: move |_| {
                                        state.with_mut(|value| {
                                            value.toggle_thinking(&thinking_conversation_id, message_index)
                                        });
                                    },
                                    span { class: "chat-thinking-label",
                                        Icon { name: IconName::Zap, size: 12 }
                                        span { "思考过程" }
                                    }
                                    Icon {
                                        name: IconName::ChevronDown,
                                        size: 13,
                                    }
                                }
                                if message.thinking_open {
                                    div { class: "chat-thinking-content", {thinking} }
                                }
                            }
                        }
                        div { class: "chat-bubble assistant-bubble",
                            div { class: "chat-message-content", {content.clone()} }
                        }
                    }
                    if !message.streaming {
                        div { class: "chat-metrics-row",
                                if retryable {
                                    button {
                                        class: "chat-message-retry",
                                        r#type: "button",
                                        aria_label: "重试失败的本轮对话",
                                        onclick: move |_| {
                                            if let Some(plan) = state.with_mut(|value| {
                                                value.retry_generation(&retry_conversation_id, message_index)
                                            }) {
                                                spawn_stream(state, plan);
                                            }
                                        },
                                        if continue_incomplete { "继续回复" } else { "重试本轮" }
                                    }
                                }
                                if let Some(metrics) = message.metrics { InferenceMetricsView { metrics } }
                                button {
                                    class: "chat-message-copy",
                                    r#type: "button",
                                    title: "Copy response",
                                    aria_label: if copied { "已复制回复" } else { "Copy response" },
                                    onclick: move |_| copy_message(
                                        state,
                                        copy_conversation_id.clone(),
                                        message_index,
                                        content.clone(),
                                    ),
                                    Icon { name: if copied { IconName::Check } else { IconName::Copy }, size: 13 }
                                }
                        }
                    }
                } else {
                    div { class: "chat-bubble user-bubble", {content.clone()} }
                }
            }
            if is_user {
                div { class: "chat-message-avatar user-avatar", Icon { name: IconName::User, size: 16 } }
            }
        }
    }
}

#[component]
fn InferenceMetricsView(metrics: super::model::InferenceMetrics) -> Element {
    rsx! {
        div { class: "chat-inference-metrics", aria_label: "推理指标",
            span { class: "chat-throughput-badge",
                Icon { name: IconName::Zap, size: 10 }
                {format!("{:.1} tok/s", metrics.tokens_per_second)}
            }
            span { class: "chat-metric-separator", "•" }
            span { {format!("{}ms TTFT", metrics.ttft_ms)} }
            span { class: "chat-metric-separator", "•" }
            span { class: "chat-metric-enclave", {metrics.node} }
            span { class: "chat-metric-separator", "•" }
            span { class: "chat-metric-cost", {format!("${:.5}", metrics.cost_usd)} }
        }
    }
}

#[component]
fn ChatComposer(
    state: Signal<ChatState>,
    snapshot: ChatState,
    on_send: EventHandler<()>,
) -> Element {
    let selected_model = snapshot.selected_model();
    let model_name = selected_model
        .as_ref()
        .map(|model| model.name.as_str())
        .unwrap_or(if snapshot.preference_loading() {
            "正在恢复上次选择…"
        } else {
            "尚未选择"
        });
    let can_send = snapshot.can_send();
    let composer_key = format!(
        "{}-{}",
        snapshot
            .active_conversation()
            .map(|conversation| conversation.id.as_str())
            .unwrap_or("no-conversation"),
        snapshot.draft_revision(),
    );

    rsx! {
            div { class: "chat-composer-area",
                div { class: "chat-composer-inner",
                    if snapshot.status_loading() { p { role: "status", "正在查询模型状态…" } }
                    if let Some(status) = snapshot.generation_status() {
                        p { class: "chat-generation-status", role: "status", aria_live: "polite", "{status}" }
                    }
                    if let Some(notice) = snapshot.generation_notice() {
                        p { class: "chat-generation-notice", role: "alert", aria_live: "polite", "{notice}" }
                    }
                    if let Some(error) = snapshot.status_error() {
                        p { role: "alert", "{error}" }
                        button {
                            r#type: "button", aria_label: "重试状态查询",
                            onclick: move |_| retry_saved_model(state),
                            "重试状态查询"
                        }
                        if snapshot.manual_preparation_allowed() {
                            button {
                                r#type: "button", aria_label: "手动重新准备模型",
                                onclick: move |_| {
                                    if let Some(run_id) = state.with_mut(ChatState::start_saved_preparation_manually) {
                                        persist_current_preference(state);
                                        spawn_preparation(state, run_id);
                                    }
                                },
                                "手动重新准备模型"
                            }
                        }
                    }
                    div {
                        // 发送状态变化时重建编辑区域，避免浏览器保留已发送的编辑值。
                        key: "{composer_key}",
                        class: "chat-composer",
                        textarea {
                            rows: 1,
                            value: snapshot.draft().to_string(),
                            placeholder: format!("输入消息或指令（Shift + Enter 换行）· 当前模型: {model_name}"),
                            aria_label: "输入消息或指令",
                            disabled: snapshot.is_preparation_busy(),
                            oninput: move |event| state.with_mut(|value| value.set_draft(event.value())),
                            // LiveView 的事件经 WebSocket 传递，先在浏览器侧阻止 Enter 的默认换行。
                            "onkeydown": LIVEVIEW_ENTER_PREVENT_DEFAULT,
                            onkeydown: move |event| {
                                if event.key() == Key::Escape {
                                    state.with_mut(ChatState::close_menus);
                                } else if event.key() == Key::Enter
                                    && !event.modifiers().contains(Modifiers::SHIFT)
                                {
                                    event.prevent_default();
                                    if state.read().can_send() {
                                        on_send.call(());
                                    }
                                }
                            },
                        }
                        div { class: "chat-composer-footer",
                            ModelSelector { state, selected_model: selected_model.clone() }
                            button {
                                class: "chat-send-button",
                                r#type: "button",
                                aria_label: "发送",
                                title: "发送",
                                disabled: !can_send,
                                onclick: move |_| on_send.call(()),
                                Icon { name: IconName::Send, size: 14 }
                            }
                            if snapshot.is_active_conversation_generating() {
                                button {
                                    class: "chat-send-button chat-stop-button",
                                    r#type: "button",
                                    aria_label: "取消等待或停止生成",
                                    title: "取消等待或停止生成",
                                    onclick: move |_| stop_generation(state),
                                    Icon { name: IconName::Stop, size: 14 }
                                }
                            }
                        }
                    }
                }
        }
    }
}

fn new_conversation_from_ui(mut state: Signal<ChatState>) {
    state.with_mut(ChatState::new_conversation);
    spawn(async move {
        match dioxus::document::eval("window.innerWidth < 768")
            .join::<bool>()
            .await
        {
            Ok(true) => state.with_mut(ChatState::collapse_sidebar),
            Ok(false) => {}
            Err(error) => tracing::debug!(%error, "读取移动端视口宽度失败"),
        }
    });
}

fn select_conversation_from_ui(mut state: Signal<ChatState>, conversation_id: String) {
    state.with_mut(|value| value.select_conversation(&conversation_id));
}

fn start_generation(mut state: Signal<ChatState>) {
    match state.with_mut(ChatState::send_message) {
        Some(ChatAction::Generate(plan)) => spawn_stream(state, plan),
        Some(ChatAction::Prepare(id)) => spawn_preparation(state, id),
        None => {}
    }
}

fn focus_element(selector: &'static str) {
    spawn(async move {
        if let Err(error) =
            dioxus::document::eval(&format!("document.querySelector('{selector}')?.focus();")).await
        {
            tracing::debug!(%error, "Chat 焦点切换失败");
        }
    });
}

async fn load_saved_preference() -> Result<Option<String>, String> {
    let script = format!(
        "try {{ return localStorage.getItem({MODEL_PREFERENCE_STORAGE_KEY:?}) || ''; }} catch (_) {{ return ''; }}"
    );
    dioxus::document::eval(&script)
        .join::<String>()
        .await
        .map(|value| (!value.is_empty()).then_some(value))
        .map_err(|error| error.to_string())
}

fn persist_current_preference(state: Signal<ChatState>) {
    if let Some(preference) = state.read().saved_preference().cloned() {
        persist_model_preference(preference);
    }
}

async fn write_saved_preference(preference: &SavedModelPreference) -> Result<(), String> {
    let serialized = serde_json::to_string(preference).map_err(|error| error.to_string())?;
    let script = format!(
        "try {{ localStorage.setItem({MODEL_PREFERENCE_STORAGE_KEY:?}, {serialized:?}); return 'saved'; }} catch (_) {{ return 'failed'; }}"
    );
    match dioxus::document::eval(&script)
        .join::<String>()
        .await
        .map_err(|error| error.to_string())?
        .as_str()
    {
        "saved" => Ok(()),
        _ => Err("浏览器拒绝写入本机模型偏好".into()),
    }
}

async fn persist_current_preference_now(state: Signal<ChatState>) -> Result<(), String> {
    let preference = state
        .read()
        .saved_preference()
        .cloned()
        .ok_or_else(|| "本机模型偏好不存在".to_string())?;
    write_saved_preference(&preference).await
}

fn persist_model_preference(preference: SavedModelPreference) {
    spawn(async move {
        if let Err(error) = write_saved_preference(&preference).await {
            tracing::warn!(%error, "写入本机模型偏好失败");
        }
    });
}

fn remove_saved_preference() {
    let script = format!(
        "try {{ localStorage.removeItem({MODEL_PREFERENCE_STORAGE_KEY:?}); }} catch (error) {{ console.warn('无法清理本机模型选择', error); }}"
    );
    spawn(async move {
        if let Err(error) = dioxus::document::eval(&script).await {
            tracing::debug!(%error, "清理无效本机模型偏好失败");
        }
    });
}

fn retry_saved_model(mut state: Signal<ChatState>) {
    let retry = state.with_mut(ChatState::begin_saved_retry);
    let Some((id, preference)) = retry else {
        let model_id = state.read().selected_model_id().map(str::to_string);
        if let Some(model_id) = model_id {
            select_model(state, model_id);
        }
        return;
    };
    let backend = consume_context::<BackendHandle>().0;
    let owner = consume_context::<ChatScope>().0;
    Runtime::current().spawn(owner, async move {
        let result = backend.restore_catalog_model(preference).await;
        let restart = state.with_mut(|value| value.finish_saved_restore(id, result));
        if let Some(run_id) = restart {
            if let Err(error) = persist_current_preference_now(state).await {
                tracing::warn!(%error, "无法持久化自动恢复保护，停止自动部署");
                state.with_mut(|value| value.block_saved_auto_restore(run_id));
            } else {
                spawn_preparation(state, run_id);
            }
        } else {
            persist_current_preference(state);
        }
    });
}

fn select_model(mut state: Signal<ChatState>, model_id: String) {
    let backend = consume_context::<BackendHandle>().0;
    let owner = consume_context::<ChatScope>().0;
    let Some(id) = state.with_mut(|value| value.begin_selection(&model_id)) else {
        return;
    };
    Runtime::current().spawn(owner, async move {
        let result = backend.model_status(model_id).await;
        state.with_mut(|value| value.finish_selection(id, result));
    });
}

fn cancel_preparation(mut state: Signal<ChatState>, run_id: u64) {
    let active = state
        .read()
        .preparation()
        .is_some_and(|preparation| preparation.run_id == run_id && preparation.stage.is_running());
    if !active {
        return;
    }
    if let Some(preference) = state.with_mut(|value| value.mark_saved_deployment_cancelled(run_id))
    {
        persist_model_preference(preference);
    }
    let task_id = state.with_mut(|value| value.request_preparation_cancel(run_id));
    let mut preparation_task = consume_context::<PreparationTask>().0;
    if preparation_task
        .peek()
        .as_ref()
        .is_some_and(|(id, _)| *id == run_id)
    {
        if let Some((_, local_task)) = preparation_task.take() {
            local_task.cancel();
        }
    }
    if let Some(task_id) = task_id {
        let backend = consume_context::<BackendHandle>().0;
        let owner = consume_context::<ChatScope>().0;
        Runtime::current().spawn(owner, async move {
            if let Err(error) = backend.cancel_download_task(task_id).await {
                state.with_mut(|value| value.finish_preparation_cancellation(run_id, error));
            }
        });
    }
}
fn spawn_preparation(mut state: Signal<ChatState>, run_id: u64) {
    let backend = consume_context::<BackendHandle>().0;
    let mut task = consume_context::<PreparationTask>().0;
    let previous = task.take();
    if let Some((_, previous)) = previous {
        previous.cancel();
    }
    let owner = consume_context::<ChatScope>().0;
    let detecting = state
        .read()
        .preparation()
        .is_some_and(|p| p.run_id == run_id && p.stage == PreparationStage::Detecting);
    let selection_for_resolution = state.read().resolution_selection(run_id);
    let model_for_resolution = state.read().resolution_model(run_id);
    let handle = Runtime::current().spawn(owner, async move {
        if detecting {
            let result = if let Some(selection) = selection_for_resolution {
                backend
                    .resolve_catalog_model(
                        selection,
                        Box::new(move |event| {
                            state.with_mut(|value| value.hardware_event(run_id, event))
                        }),
                    )
                    .await
            } else if let Some(model) = model_for_resolution {
                backend
                    .resolve_model(
                        model,
                        Box::new(move |event| {
                            state.with_mut(|value| value.hardware_event(run_id, event))
                        }),
                    )
                    .await
            } else {
                Err(super::model::ChatError {
                    kind: super::model::ErrorKind::InvalidResult,
                    operation: super::model::Operation::Resolve,
                    reason: "模型解析任务已失效".into(),
                })
            };
            state.with_mut(|value| value.finish_model_resolution(run_id, result));
        }
        // 恢复时解析结果可能已按已保存的 Variant 自动进入下载阶段；普通解析仍等待用户选择。
        let request = state.read().initialization_request(run_id);
        if let Some(request) = request {
            let callback =
                move |event| state.with_mut(|value| value.preparation_event(run_id, event));
            let is_catalog = request.model.catalog_selection.is_some();
            let result = backend
                .initialize(request.clone(), Box::new(callback))
                .await;
            let plan = match result {
                Ok(prepared) if is_catalog => {
                    if state.with_mut(|value| value.begin_catalog_deployment(run_id, &prepared)) {
                        let mut callback_state = state;
                        let task_created: Callback<String> = Box::new(move |task_id| {
                            if callback_state
                                .with_mut(|value| value.set_saved_deployment_task(run_id, task_id))
                            {
                                persist_current_preference(callback_state);
                            }
                        });
                        let result = backend
                            .deploy_catalog_model(request.clone(), prepared.clone(), task_created)
                            .await;
                        state.with_mut(|value| match result {
                            Ok(deployed) => {
                                value.finish_catalog_deployment(run_id, deployed, Ok(()))
                            }
                            Err(error) => {
                                value.finish_catalog_deployment(run_id, prepared, Err(error))
                            }
                        })
                    } else {
                        None
                    }
                }
                other => state.with_mut(|value| value.finish_preparation(run_id, other)),
            };
            if let Some(plan) = plan {
                spawn_stream(state, plan);
            }
        }
        if task.peek().as_ref().is_some_and(|(id, _)| *id == run_id) {
            task.take();
        }
    });
    task.set(Some((run_id, handle)));
}

fn spawn_stream(mut state: Signal<ChatState>, plan: GenerationPlan) {
    let backend = consume_context::<BackendHandle>().0;
    let owner = consume_context::<ChatScope>().0;
    let mut tasks = consume_context::<GenerationTask>().0;
    let mut completed_tasks = tasks;
    let task_id = plan.generation_id;
    let callback_plan = plan.clone();
    let handle = Runtime::current().spawn(owner, async move {
        let result = backend
            .generate(
                *plan.request.clone(),
                Box::new(move |event| {
                    state.with_mut(|value| value.generation_event(&callback_plan, event));
                }),
            )
            .await;
        state.with_mut(|value| value.complete_generation(&plan, result));
        completed_tasks.with_mut(|tasks| tasks.retain(|(id, _)| *id != task_id));
    });
    tasks.with_mut(|tasks| tasks.push((task_id, handle)));
}

fn stop_generation(mut state: Signal<ChatState>) {
    let generation_ids = state.with_mut(ChatState::interrupt_active_generations);
    if generation_ids.is_empty() {
        return;
    }
    let mut tasks = consume_context::<GenerationTask>().0;
    let handles = tasks.with_mut(|tasks| {
        let mut handles = Vec::with_capacity(generation_ids.len());
        let mut index = 0;
        while index < tasks.len() {
            if generation_ids.contains(&tasks[index].0) {
                handles.push(tasks.remove(index).1);
            } else {
                index += 1;
            }
        }
        handles
    });
    for handle in handles {
        handle.cancel();
    }
}

fn copy_message(
    mut state: Signal<ChatState>,
    conversation_id: String,
    message_index: usize,
    content: String,
) {
    let script = match serde_json::to_string(&content) {
        Ok(value) => format!("navigator.clipboard.writeText({value});"),
        Err(error) => {
            tracing::warn!(%error, "回复文本序列化失败");
            return;
        }
    };
    spawn(async move {
        match dioxus::document::eval(&script).await {
            Ok(_) => {
                state.with_mut(|value| {
                    value.mark_message_copied(&conversation_id, message_index, true);
                });
                tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                state.with_mut(|value| {
                    value.mark_message_copied(&conversation_id, message_index, false);
                });
            }
            Err(error) => tracing::warn!(%error, "回复复制失败"),
        }
    });
}

#[cfg(test)]
#[path = "page_task_tests.rs"]
mod task_tests;
