//! Chat 首页的会话与结果驱动状态；不生成目录、设备、进度或成功凭据。

use super::history::{ChatHistory, StoredConversation, StoredMessage, StoredRole};
use super::model::{
    valid_digest, ChatConversation, ChatError, ChatMessage, ChatModel, ConversationModelIdentity,
    ErrorKind, GenerationEvent, GenerationRequest, Hardware, HardwareEvent, HistoryMessage,
    InferenceMetrics, InitializationRequest, MessageRole, ModelResolution, ModelVariant, Operation,
    Preparation, PreparationEvent, PreparationStage, PreparedModel,
};
use super::{
    catalog::{CatalogRestore, CatalogSelection, DeploymentRestore, VersionStatus},
    preference::SavedModelPreference,
};

// 只截获明确询问助手自身模型身份的问题，避免吞掉一般模型讨论。
fn is_model_identity_question(question: &str, models: &[ChatModel]) -> bool {
    let normalized = normalize_model_identity_text(question);
    let normalized = normalized
        .strip_prefix("请问")
        .or_else(|| normalized.strip_prefix("想问"))
        .unwrap_or(&normalized);
    let direct_questions = [
        "你是什么模型",
        "你是啥模型",
        "你是哪种模型",
        "你是哪个模型",
        "你是哪个大模型",
        "你现在用的是什么模型",
        "你当前用的是什么模型",
        "你目前用的是什么模型",
        "你使用的是什么模型",
        "你正在使用什么模型",
        "你叫什么模型",
        "当前使用的是什么模型",
        "当前模型是什么",
        "whatmodelareyou",
        "whichmodelareyou",
        "whatmodelareyouusing",
        "whichmodelareyouusing",
    ];
    if direct_questions.iter().any(|phrase| {
        normalized == *phrase
            || normalized
                .strip_prefix(phrase)
                .is_some_and(|suffix| matches!(suffix, "吗" | "呢" | "啊" | "呀"))
    }) {
        return true;
    }

    let question = normalized
        .strip_suffix("吗")
        .or_else(|| normalized.strip_suffix("呢"))
        .unwrap_or(normalized);
    let Some(candidate) = ["你是不是", "你当前是", "你现在是", "你是"]
        .iter()
        .find_map(|prefix| question.strip_prefix(prefix))
    else {
        return false;
    };
    let candidate = candidate.strip_suffix("模型").unwrap_or(candidate);
    let candidate = match candidate {
        "千问" | "通义千问" => "qwen",
        "深度求索" => "deepseek",
        value => value,
    };
    if candidate.chars().count() < 3 {
        return false;
    }

    models.iter().any(|model| {
        [&model.name, &model.id].into_iter().any(|name| {
            let name = normalize_model_identity_text(name);
            name == candidate || name.starts_with(candidate)
        })
    })
}

fn normalize_model_identity_text(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|character| character.is_alphanumeric())
        .collect()
}

// 失败轮次仍留在 UI，但上下文只包含当前精确制品身份的完整成功问答。
fn completed_generation_history(
    messages: &[ChatMessage],
    identity: &ConversationModelIdentity,
) -> Vec<HistoryMessage> {
    let mut history = Vec::new();
    let mut pending_user = None;

    for message in messages {
        if message.preparation.is_some() {
            continue;
        }
        match message.role {
            MessageRole::User => pending_user = Some(message),
            MessageRole::Assistant => {
                let Some(user) = pending_user.take() else {
                    continue;
                };
                if user.error.is_none()
                    && !user.content.trim().is_empty()
                    && message.error.is_none()
                    && !message.streaming
                    && !message.content.trim().is_empty()
                    && user
                        .model_identity
                        .as_ref()
                        .is_some_and(|user_identity| identities_match(user_identity, identity))
                    && message
                        .model_identity
                        .as_ref()
                        .is_some_and(|assistant_identity| {
                            identities_match(assistant_identity, identity)
                        })
                {
                    history.push(HistoryMessage {
                        role: MessageRole::User,
                        content: user.content.clone(),
                    });
                    history.push(HistoryMessage {
                        role: MessageRole::Assistant,
                        content: message.content.clone(),
                    });
                }
            }
            MessageRole::System => pending_user = None,
        }
    }
    history
}

fn identity_for_prepared(prepared: &PreparedModel) -> ConversationModelIdentity {
    ConversationModelIdentity {
        model_id: prepared.model.id.clone(),
        variant_id: prepared.variant.id.clone(),
        artifact_source: prepared.variant.artifact_source.clone(),
        expected_sha256: prepared.variant.expected_sha256.clone(),
        actual_sha256: prepared.actual_sha256.clone(),
    }
}

// 目录模型 ID 已包含来源、模型和修订；此处再核对 Variant 来源与摘要。
fn identity_matches_model(identity: &ConversationModelIdentity, model: &ChatModel) -> bool {
    identity.model_id == model.id
        && model.variants.iter().any(|variant| {
            variant.id == identity.variant_id
                && variant.artifact_source == identity.artifact_source
                && variant
                    .expected_sha256
                    .eq_ignore_ascii_case(&identity.expected_sha256)
        })
}

fn identities_match(first: &ConversationModelIdentity, second: &ConversationModelIdentity) -> bool {
    first.model_id == second.model_id
        && first.variant_id == second.variant_id
        && first.artifact_source == second.artifact_source
        && first
            .expected_sha256
            .eq_ignore_ascii_case(&second.expected_sha256)
        && first
            .actual_sha256
            .eq_ignore_ascii_case(&second.actual_sha256)
}

fn identity_matches_prepared(
    identity: &ConversationModelIdentity,
    prepared: &PreparedModel,
) -> bool {
    identity.model_id == prepared.model.id
        && identity.variant_id == prepared.variant.id
        && identity.artifact_source == prepared.variant.artifact_source
        && identity
            .expected_sha256
            .eq_ignore_ascii_case(&prepared.variant.expected_sha256)
        && identity
            .actual_sha256
            .eq_ignore_ascii_case(&prepared.actual_sha256)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct GenerationPlan {
    pub(super) conversation_id: String,
    pub(super) generation_id: u64,
    pub(super) assistant_message_index: usize,
    pub(super) request: Box<GenerationRequest>,
}

#[derive(Clone, Debug, PartialEq)]
struct ActiveGeneration {
    generation_id: u64,
    conversation_id: String,
    assistant_message_index: usize,
}

/// 发送入口只调度一种动作，防止初始化与回复重复启动。
pub(super) enum ChatAction {
    Prepare(u64),
    Generate(GenerationPlan),
}

/// Chat 模型可使用的推理强度档位。
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ReasoningEffort {
    Low,
    Medium,
    #[default]
    High,
    ExtraHigh,
}

impl ReasoningEffort {
    /// 返回供选择器按从低到高渲染的固定档位。
    ///
    /// # Examples
    ///
    /// `ReasoningEffort::ALL` 可直接用于渲染四个单选档位。
    ///
    /// # Notes
    ///
    /// 档位顺序同时决定滑块的位置顺序。
    pub(super) const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::ExtraHigh];

    /// 返回当前档位在界面中显示的中文名称。
    ///
    /// # Examples
    ///
    /// `ReasoningEffort::High.label()` 返回 `"高"`。
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
            Self::ExtraHigh => "极高",
        }
    }

    /// 返回当前档位在离散滑块上的百分比位置。
    ///
    /// # Notes
    ///
    /// 返回值只用于本地界面布局，不代表远端模型接口的实际参数。
    pub(super) fn position_percent(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Medium => 33,
            Self::High => 67,
            Self::ExtraHigh => 100,
        }
    }
}

/// Chat 首页状态包含当前会话及可恢复的对话记录。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChatState {
    conversations: Vec<ChatConversation>,
    active_conversation_id: Option<String>,
    selected_model_id: Option<String>,
    reasoning_effort: ReasoningEffort,
    draft: String,
    pending_draft: Option<String>,
    draft_revision: u64,
    active_generations: Vec<ActiveGeneration>,
    generation_status: Option<String>,
    generation_notice: Option<String>,
    sidebar_collapsed: bool,
    model_menu_open: bool,
    generation_id: u64,
    preparation_id: u64,
    next_conversation_number: u64,
    history_revision: u64,
    models: Vec<ChatModel>,
    selection_id: u64,
    status_loading: bool,
    status_error: Option<ChatError>,
    ready_models: Vec<PreparedModel>,
    preference_loading: bool,
    saved_preference: Option<SavedModelPreference>,
    manual_preparation_allowed: bool,
}

impl Default for ChatState {
    fn default() -> Self {
        Self {
            conversations: vec![ChatConversation {
                id: "conversation-1".into(),
                title: "新建会话".into(),
                model_id: None,
                model_identity: None,
                messages: Vec::new(),
            }],
            active_conversation_id: Some("conversation-1".into()),
            selected_model_id: None,
            reasoning_effort: ReasoningEffort::default(),
            draft: String::new(),
            pending_draft: None,
            draft_revision: 0,
            active_generations: Vec::new(),
            generation_status: None,
            generation_notice: None,
            sidebar_collapsed: false,
            model_menu_open: false,
            generation_id: 0,
            preparation_id: 0,
            next_conversation_number: 2,
            history_revision: 0,
            models: Vec::new(),
            selection_id: 0,
            status_loading: false,
            status_error: None,
            ready_models: Vec::new(),
            preference_loading: true,
            saved_preference: None,
            manual_preparation_allowed: false,
        }
    }
}

fn chat_model_from_selection(selection: &CatalogSelection) -> ChatModel {
    ChatModel {
        id: selection.id(),
        name: selection.name.clone(),
        description: format!("{} · {}", selection.version.model, selection.version.source),
        updated_at: None,
        variants: selection.version.variants.clone(),
        catalog_selection: Some(selection.clone()),
    }
}

impl ChatState {
    fn upsert_model(&mut self, model: ChatModel) {
        if let Some(existing) = self
            .models
            .iter_mut()
            .find(|existing| existing.id == model.id)
        {
            *existing = model;
        } else {
            self.models.push(model);
        }
    }
}

// Node 任务 ID 使用服务端稳定十进制标识，状态层再次拒绝越界值避免伪造取消目标。
fn valid_download_task_id(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<i64>().is_ok()
}
impl ChatState {
    pub(super) fn from_history(history: ChatHistory) -> Self {
        let ChatHistory {
            active_conversation_id,
            revision,
            next_conversation_number,
            conversations: stored_conversations,
        } = history;
        let mut state = Self::default();
        let conversations: Vec<_> = stored_conversations
            .into_iter()
            .map(|conversation| ChatConversation {
                id: conversation.id,
                title: conversation.title,
                model_id: conversation.model_id,
                model_identity: conversation.model_identity,
                messages: conversation
                    .messages
                    .into_iter()
                    .map(|message| {
                        let role = match message.role {
                            StoredRole::User => MessageRole::User,
                            StoredRole::Assistant => MessageRole::Assistant,
                        };
                        ChatMessage {
                            role,
                            content: message.content,
                            thinking: message.thinking,
                            thinking_open: false,
                            streaming: false,
                            copied: false,
                            metrics: message.metrics,
                            error: (role == MessageRole::Assistant && !message.completed).then(
                                || ChatError {
                                    kind: ErrorKind::Cancelled,
                                    operation: Operation::Generate,
                                    reason: "应用关闭前生成未完成".into(),
                                },
                            ),
                            preparation: None,
                            model_identity: message.model_identity,
                        }
                    })
                    .collect(),
            })
            .collect();
        if conversations.is_empty() {
            return state;
        }

        let active_conversation_id = active_conversation_id
            .filter(|id| {
                conversations
                    .iter()
                    .any(|conversation| &conversation.id == id)
            })
            .or_else(|| {
                conversations
                    .last()
                    .map(|conversation| conversation.id.clone())
            });
        let minimum_next_number = conversations
            .iter()
            .filter_map(|conversation| {
                conversation
                    .id
                    .strip_prefix("conversation-")?
                    .parse::<u64>()
                    .ok()
            })
            .max()
            .unwrap_or(1)
            .saturating_add(1);
        state.next_conversation_number = next_conversation_number.max(minimum_next_number);
        state.history_revision = revision;
        state.selected_model_id = active_conversation_id.as_ref().and_then(|active_id| {
            conversations
                .iter()
                .find(|conversation| &conversation.id == active_id)
                .and_then(|conversation| conversation.model_id.clone())
        });
        state.conversations = conversations;
        state.active_conversation_id = active_conversation_id;
        state
    }

    pub(super) fn history_snapshot(&self) -> ChatHistory {
        ChatHistory {
            active_conversation_id: self.active_conversation_id.clone(),
            revision: self.history_revision,
            next_conversation_number: self.next_conversation_number,
            conversations: self
                .conversations
                .iter()
                .map(|conversation| StoredConversation {
                    id: conversation.id.clone(),
                    title: conversation.title.clone(),
                    model_id: conversation.model_id.clone(),
                    model_identity: conversation.model_identity.clone(),
                    messages: conversation
                        .messages
                        .iter()
                        .filter_map(|message| {
                            let role = match message.role {
                                MessageRole::User => StoredRole::User,
                                MessageRole::Assistant
                                    if !message.content.is_empty()
                                        || message.thinking.is_some() =>
                                {
                                    StoredRole::Assistant
                                }
                                MessageRole::Assistant | MessageRole::System => return None,
                            };
                            Some(StoredMessage {
                                role,
                                content: message.content.clone(),
                                thinking: message.thinking.clone(),
                                metrics: message.metrics.clone(),
                                model_identity: message.model_identity.clone(),
                                completed: message.role == MessageRole::User
                                    || (!message.streaming && message.error.is_none()),
                            })
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    pub(super) fn history_user_message_count(&self) -> usize {
        self.conversations
            .iter()
            .flat_map(|conversation| &conversation.messages)
            .filter(|message| message.role == MessageRole::User)
            .count()
    }

    fn mark_history_changed(&mut self) {
        self.history_revision = self.history_revision.wrapping_add(1);
    }

    pub(super) fn conversations(&self) -> &[ChatConversation] {
        &self.conversations
    }

    pub(super) fn active_conversation(&self) -> Option<&ChatConversation> {
        let id = self.active_conversation_id.as_deref()?;
        self.conversations
            .iter()
            .find(|conversation| conversation.id == id)
    }

    pub(super) fn selected_model(&self) -> Option<ChatModel> {
        self.models
            .iter()
            .find(|model| Some(model.id()) == self.selected_model_id())
            .cloned()
    }

    pub(super) fn selected_model_id(&self) -> Option<&str> {
        self.selected_model_id.as_deref()
    }
    pub(super) fn reasoning_effort(&self) -> ReasoningEffort {
        self.reasoning_effort
    }
    pub(super) fn is_active_conversation(&self, id: &str) -> bool {
        self.active_conversation_id.as_deref() == Some(id)
    }
    pub(super) fn draft(&self) -> &str {
        &self.draft
    }
    pub(super) fn draft_revision(&self) -> u64 {
        self.draft_revision
    }
    pub(super) fn is_generating(&self) -> bool {
        !self.active_generations.is_empty()
    }
    pub(super) fn is_active_conversation_generating(&self) -> bool {
        self.active_conversation_id
            .as_deref()
            .is_some_and(|conversation_id| {
                self.active_generations
                    .iter()
                    .any(|generation| generation.conversation_id == conversation_id)
            })
    }
    pub(super) fn generation_status(&self) -> Option<&str> {
        self.generation_status.as_deref()
    }
    pub(super) fn generation_notice(&self) -> Option<&str> {
        self.generation_notice.as_deref()
    }
    pub(super) fn sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }
    pub(super) fn model_menu_open(&self) -> bool {
        self.model_menu_open
    }

    /// 生成任务占用模型控制区；初始化任务和待选版本占用共享工作区。
    pub(super) fn is_busy(&self) -> bool {
        self.is_generating() || self.is_preparation_busy()
    }

    pub(super) fn is_preparation_busy(&self) -> bool {
        self.preparation()
            .is_some_and(|p| p.stage.is_running() || p.stage == PreparationStage::SelectingVariant)
    }

    /// 就绪凭据绑定完整版本与摘要，模型目录变化不能复用旧工件。
    pub(super) fn is_model_ready(&self, model_id: &str) -> bool {
        self.ready_models.iter().any(|ready| {
            ready.model.id == model_id
                && self
                    .models
                    .iter()
                    .any(|model| model.id == model_id && model.variants.contains(&ready.variant))
        })
    }
    pub(super) fn status_loading(&self) -> bool {
        self.status_loading
    }
    pub(super) fn preference_loading(&self) -> bool {
        self.preference_loading
    }
    pub(super) fn saved_preference(&self) -> Option<&SavedModelPreference> {
        self.saved_preference.as_ref()
    }
    pub(super) fn finish_preference_load(&mut self) {
        self.preference_loading = false;
    }
    pub(super) fn manual_preparation_allowed(&self) -> bool {
        self.manual_preparation_allowed
    }
    pub(super) fn begin_saved_retry(&mut self) -> Option<(u64, SavedModelPreference)> {
        let preference = self.saved_preference.clone()?;
        self.selection_id = self.selection_id.wrapping_add(1);
        self.status_loading = true;
        self.status_error = None;
        Some((self.selection_id, preference))
    }
    pub(super) fn start_saved_preparation_manually(&mut self) -> Option<u64> {
        if !self.manual_preparation_allowed || self.is_busy() {
            return None;
        }
        self.status_error = None;
        self.manual_preparation_allowed = false;
        if let Some(preference) = self.saved_preference.as_mut() {
            preference.user_cancelled = false;
            preference.restore_attempted = false;
        }
        let run_id = self.preparation()?.run_id;
        self.start_preparation(run_id)
    }

    /// 先展示本機保存的模型，再以新鮮目錄和任務快照恢復其狀態。
    pub(super) fn begin_saved_restore(&mut self, preference: SavedModelPreference) -> Option<u64> {
        self.preference_loading = false;
        if !preference.is_valid() || self.is_busy() {
            return None;
        }
        let selection = preference.selection(Vec::new());
        let model = chat_model_from_selection(&selection);
        self.upsert_model(model.clone());
        self.saved_preference = Some(preference);
        self.manual_preparation_allowed = false;
        if !self.set_model(model.id()) {
            self.saved_preference = None;
            return None;
        }
        self.selection_id = self.selection_id.wrapping_add(1);
        self.status_loading = true;
        self.status_error = None;
        Some(self.selection_id)
    }

    /// 只在状态和完整制品身份重新核对后登记运行凭据或启动一次恢复。
    #[allow(
        clippy::too_many_lines,
        reason = "恢复终态必须原子地协调选择、凭据、重试次数和可操作提示"
    )]
    pub(super) fn finish_saved_restore(
        &mut self,
        id: u64,
        result: Result<CatalogRestore, ChatError>,
    ) -> Option<u64> {
        if id != self.selection_id || !self.status_loading {
            return None;
        }
        self.status_loading = false;
        self.manual_preparation_allowed = false;
        let restored = match result {
            Ok(restored) => restored,
            Err(error) => {
                self.status_error = Some(error);
                return None;
            }
        };
        let saved = self.saved_preference.as_ref()?;
        if restored.selection.version.model != saved.model
            || restored.selection.version.source != saved.source
            || restored.selection.version.revision != saved.revision
        {
            self.status_error = Some(ChatError {
                kind: ErrorKind::InvalidResult,
                operation: Operation::Status,
                reason: "重新查询的目录身份与本机保存的模型不一致".into(),
            });
            return None;
        }
        let model = chat_model_from_selection(&restored.selection);
        self.upsert_model(model.clone());
        if !self.set_model(model.id()) {
            self.status_error = Some(ChatError {
                kind: ErrorKind::InvalidResult,
                operation: Operation::Status,
                reason: "恢复模型选择时状态已变化".into(),
            });
            return None;
        }
        let saved = self.saved_preference.as_mut()?;
        match restored.deployment {
            DeploymentRestore::Ready {
                route_model_id,
                actual_sha256,
                local_path,
            } => {
                let Some(variant) = model
                    .variants
                    .iter()
                    .find(|variant| {
                        saved.matches_variant(variant)
                            && actual_sha256.eq_ignore_ascii_case(&variant.expected_sha256)
                    })
                    .cloned()
                else {
                    self.status_error = Some(ChatError {
                        kind: ErrorKind::InvalidResult,
                        operation: Operation::Status,
                        reason: "服务端就绪状态与本机保存的工件不一致".into(),
                    });
                    return None;
                };
                let prepared = PreparedModel {
                    model: model.clone(),
                    variant: variant.clone(),
                    actual_sha256: actual_sha256.clone(),
                    local_path: local_path.clone(),
                    route_model_id: Some(route_model_id),
                };
                if !prepared.is_valid() {
                    self.status_error = Some(ChatError {
                        kind: ErrorKind::InvalidResult,
                        operation: Operation::Status,
                        reason: "重新核对的模型运行凭据无效".into(),
                    });
                    return None;
                }
                if let Some(preparation) = self.preparation_mut() {
                    preparation.variant_id = Some(variant.id.clone());
                    preparation.actual_digest = Some(actual_sha256);
                    preparation.local_path = Some(local_path);
                    preparation.route_status = Some("routable".into());
                    preparation.stage = PreparationStage::Ready;
                    preparation.error = None;
                    preparation.collapsed = false;
                }
                self.record_ready(prepared);
                self.status_error = None;
                None
            }
            DeploymentRestore::RetryRequired
                if !saved.restore_attempted
                    && !saved.user_cancelled
                    && saved.deployment_task_id.is_some()
                    && saved.variant_id.is_some()
                    && saved.checksum.is_some() =>
            {
                saved.restore_attempted = true;
                self.status_error = None;
                self.preparation()
                    .map(|preparation| preparation.run_id)
                    .and_then(|run_id| self.start_preparation(run_id))
            }
            DeploymentRestore::RetryRequired => {
                self.manual_preparation_allowed = true;
                self.status_error = Some(ChatError {
                    kind: ErrorKind::ExecutionFailed,
                    operation: Operation::Status,
                    reason: "自动恢复次数已用完；请手动确认后重新准备模型。".into(),
                });
                None
            }
            DeploymentRestore::NotTracked => {
                self.manual_preparation_allowed = true;
                self.status_error = Some(ChatError {
                    kind: ErrorKind::NotConnected,
                    operation: Operation::Status,
                    reason:
                        "模型选择已恢复，但没有可复用的部署任务；不会自动部署，请手动准备模型。"
                            .into(),
                });
                None
            }
            DeploymentRestore::Cancelled => {
                saved.user_cancelled = true;
                self.manual_preparation_allowed = true;
                self.status_error = Some(ChatError {
                    kind: ErrorKind::Cancelled,
                    operation: Operation::Status,
                    reason: "上次部署已取消；已保留模型选择，不会自动重新部署。发送消息或手动准备可再次开始。".into(),
                });
                None
            }
            DeploymentRestore::Hold(reason) => {
                self.manual_preparation_allowed = false;
                self.status_error = Some(ChatError {
                    kind: ErrorKind::NotConnected,
                    operation: Operation::Status,
                    reason,
                });
                None
            }
        }
    }

    /// 本机写入“一次性恢复”保护失败时，停止自动任务并开放明确的用户操作。
    pub(super) fn block_saved_auto_restore(&mut self, run_id: u64) {
        let Some(preparation) = self.preparation_mut() else {
            return;
        };
        if preparation.run_id != run_id || preparation.stage != PreparationStage::Detecting {
            return;
        }
        preparation.stage = PreparationStage::AwaitingStart;
        self.manual_preparation_allowed = true;
        self.status_error = Some(ChatError {
            kind: ErrorKind::NotConnected,
            operation: Operation::Status,
            reason: "无法安全保存自动恢复标记，已停止自动部署；请手动确认后重试。".into(),
        });
    }

    /// 新任务 ID 只绑定当前选择和同一部署运行。
    pub(super) fn set_saved_deployment_task(&mut self, run_id: u64, task_id: String) -> bool {
        let active = self.preparation().is_some_and(|preparation| {
            preparation.run_id == run_id && preparation.stage == PreparationStage::Deploying
        });
        if !active || task_id.trim().is_empty() {
            return false;
        }
        let Some(preference) = self.saved_preference.as_mut() else {
            return false;
        };
        preference.deployment_task_id = Some(task_id);
        preference.user_cancelled = false;
        true
    }

    /// 将当前部署取消标记写入本机偏好，阻止下次启动自动重部署。
    pub(super) fn mark_saved_deployment_cancelled(
        &mut self,
        run_id: u64,
    ) -> Option<SavedModelPreference> {
        let active = self.preparation().is_some_and(|preparation| {
            preparation.run_id == run_id && preparation.stage.is_running()
        });
        if !active {
            return None;
        }
        let preference = self.saved_preference.as_mut()?;
        preference.user_cancelled = true;
        Some(preference.clone())
    }
    pub(super) fn status_error(&self) -> Option<&ChatError> {
        self.status_error.as_ref()
    }
    /// 每次用户选择都查询本客户端状态，不使用模型市场的在线标志。
    pub(super) fn begin_selection(&mut self, model_id: &str) -> Option<u64> {
        if !self.set_model(model_id) {
            return None;
        }
        self.selection_id = self.selection_id.wrapping_add(1);
        self.status_loading = true;
        self.status_error = None;
        Some(self.selection_id)
    }
    /// 校验选择快照与就绪凭据，迟到或矛盾结果不能启用发送。
    pub(super) fn finish_selection(
        &mut self,
        id: u64,
        result: Result<Vec<PreparedModel>, ChatError>,
    ) {
        if id != self.selection_id || !self.status_loading {
            return;
        }
        self.status_loading = false;
        match result {
            Ok(versions) => {
                let model = self.selected_model();
                if versions
                    .iter()
                    .any(|ready| !ready.is_valid() || Some(&ready.model) != model.as_ref())
                {
                    self.status_error = Some(ChatError {
                        kind: ErrorKind::InvalidResult,
                        operation: Operation::Status,
                        reason: "模型状态返回了不匹配的版本或无效凭据".into(),
                    });
                    return;
                }
                for ready in versions {
                    self.record_ready(ready);
                }
                if self
                    .selected_model_id()
                    .is_some_and(|id| self.is_model_ready(id))
                {
                    if let Some(conversation) = self.active_conversation_mut() {
                        conversation.messages.retain(|message| {
                            !message
                                .preparation
                                .as_ref()
                                .is_some_and(|p| p.stage == PreparationStage::AwaitingStart)
                        });
                    }
                }
            }
            Err(error) => self.status_error = Some(error),
        }
    }

    pub(super) fn set_draft(&mut self, draft: String) {
        if !self.is_preparation_busy() {
            self.draft = draft;
        }
    }

    pub(super) fn set_model(&mut self, model_id: &str) -> bool {
        if self.is_busy() {
            return false;
        }
        let Some(model) = self
            .models
            .iter()
            .find(|model| model.id() == model_id)
            .cloned()
        else {
            return false;
        };
        let model_changed = self.selected_model_id() != Some(model.id());
        let artifact_changed = self
            .active_conversation()
            .and_then(|conversation| conversation.model_identity.as_ref())
            .is_some_and(|identity| !identity_matches_model(identity, &model));
        let conversation_changed = self.active_conversation().is_some_and(|conversation| {
            conversation.model_id.as_deref() != Some(model.id())
                || ((model_changed || artifact_changed) && conversation.model_identity.is_some())
        });
        if !model_changed && !artifact_changed {
            if let Some(current) = self
                .preparation_mut()
                .filter(|current| current.model == model)
            {
                current.collapsed = false;
                if current.stage == PreparationStage::Cancelled {
                    current.stage = PreparationStage::AwaitingStart;
                }
                self.close_menus();
                return true;
            }
        }
        if let Some(previous) = self.preparation_mut() {
            previous.collapsed = true;
            if previous.stage == PreparationStage::AwaitingStart {
                previous.stage = PreparationStage::Cancelled;
            }
        }
        self.selected_model_id = Some(model.id().to_string());
        if let Some(conversation) = self.active_conversation_mut() {
            conversation.model_id = Some(model.id().to_string());
            if model_changed || artifact_changed {
                conversation.model_identity = None;
            }
        }
        if !self.is_model_ready(model.id()) {
            self.preparation_id = self.preparation_id.wrapping_add(1);
            let preparation = Preparation {
                run_id: self.preparation_id,
                model,
                stage: PreparationStage::AwaitingStart,
                download_task_id: None,
                completed_bytes: 0,
                total_bytes: None,
                hardware_events: Vec::new(),
                events: Vec::new(),
                hardware: Hardware::default(),
                variant_id: None,
                actual_digest: None,
                local_path: None,
                route_status: None,
                error: None,
                collapsed: false,
            };
            if let Some(conversation) = self.active_conversation_mut() {
                conversation.messages.push(ChatMessage {
                    role: MessageRole::System,
                    content: String::new(),
                    thinking: None,
                    thinking_open: false,
                    streaming: false,
                    copied: false,
                    metrics: None,
                    error: None,
                    preparation: Some(preparation),
                    model_identity: None,
                });
            }
        }
        if conversation_changed {
            self.mark_history_changed();
        }
        self.close_menus();
        true
    }

    /// 提交已确认的目录版本；远端可用状态不能伪造本客户端运行凭据。
    ///
    /// # Examples
    /// `Downloadable` 携带工件清单启动硬件检测，`Available` 缺少工件凭据时停止。
    ///
    /// # Notes
    /// 浏览预览不调用此入口；重复确认和忙碌状态不会启动第二个任务。
    pub(super) fn accept_catalog(
        &mut self,
        selection: CatalogSelection,
        status: VersionStatus,
        variants: Vec<ModelVariant>,
    ) -> Option<u64> {
        let has_verified_variant = !selection.version.verified_variants.is_empty();
        if self.is_active_conversation_generating()
            || self.is_preparation_busy()
            || self.status_loading
            || selection.name.trim().is_empty()
            || selection.version.validate().is_err()
            || (!has_verified_variant
                && !matches!(
                    status,
                    VersionStatus::Downloadable | VersionStatus::Available
                ))
        {
            return None;
        }
        let preference = SavedModelPreference::from_selection(&selection);
        let mut selection = selection;
        selection.version.variants = variants;
        let model = chat_model_from_selection(&selection);
        let id = model.id.clone();
        self.upsert_model(model);
        self.saved_preference = Some(preference);
        self.manual_preparation_allowed = false;
        self.selection_id = self.selection_id.wrapping_add(1);
        self.status_error = None;
        if !self.set_model(&id) {
            return None;
        }
        if status == VersionStatus::Available && !has_verified_variant {
            self.fail_preparation(ChatError {
                kind: ErrorKind::NotConnected,
                operation: Operation::Status,
                reason: "目录显示版本可用，但本客户端尚未接入该版本的运行后端与有效工件凭据".into(),
            });
            return None;
        }
        let run_id = self.preparation()?.run_id;
        self.start_preparation(run_id)
    }

    pub(super) fn set_reasoning_effort(&mut self, effort: ReasoningEffort) {
        if !self.is_busy() {
            self.reasoning_effort = effort;
        }
    }

    pub(super) fn new_conversation(&mut self) {
        if self.is_preparation_busy() || self.status_loading {
            return;
        }
        self.create_conversation(self.selected_model_id.clone());
        self.draft.clear();
        self.generation_status = None;
        self.generation_notice = None;
        self.status_loading = false;
        self.status_error = None;
        self.selection_id = self.selection_id.wrapping_add(1);
        self.close_menus();
        if let Some(model) = self.selected_model() {
            self.set_model(model.id());
        }
    }

    pub(super) fn select_conversation(&mut self, id: &str) -> bool {
        if self.is_preparation_busy() || self.status_loading {
            return false;
        }
        let Some(conversation) = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == id)
        else {
            return false;
        };
        let changed = self.active_conversation_id.as_deref() != Some(id);
        self.selected_model_id = conversation.model_id.clone();
        self.active_conversation_id = Some(id.to_string());
        self.draft.clear();
        self.generation_status = None;
        self.generation_notice = None;
        self.close_menus();
        if changed {
            self.mark_history_changed();
        }
        true
    }

    pub(super) fn delete_conversation(&mut self, id: &str) -> bool {
        if self.is_busy() || self.status_loading {
            return false;
        }
        let Some(index) = self
            .conversations
            .iter()
            .position(|conversation| conversation.id == id)
        else {
            return false;
        };
        let active = self.is_active_conversation(id);
        self.conversations.remove(index);
        if active {
            self.active_conversation_id = self
                .conversations
                .last()
                .map(|conversation| conversation.id.clone());
            self.selected_model_id = self
                .active_conversation()
                .and_then(|conversation| conversation.model_id.clone());
            self.draft.clear();
            self.close_menus();
            if self.conversations.is_empty() {
                self.new_conversation();
            }
        }
        self.mark_history_changed();
        true
    }

    pub(super) fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }
    pub(super) fn collapse_sidebar(&mut self) {
        self.sidebar_collapsed = true;
    }

    pub(super) fn toggle_thinking(&mut self, conversation_id: &str, message_index: usize) -> bool {
        let Some(message) = self
            .conversations
            .iter_mut()
            .find(|conversation| conversation.id == conversation_id)
            .and_then(|conversation| conversation.messages.get_mut(message_index))
        else {
            return false;
        };
        if message.role != MessageRole::Assistant || message.thinking.is_none() {
            return false;
        }
        message.thinking_open = !message.thinking_open;
        true
    }

    pub(super) fn toggle_model_menu(&mut self) {
        if !self.is_busy() {
            self.model_menu_open = !self.model_menu_open;
        }
    }

    pub(super) fn close_menus(&mut self) {
        self.model_menu_open = false;
    }

    pub(super) fn can_send(&self) -> bool {
        !self.is_preparation_busy()
            && !self.status_loading
            && self.status_error.is_none()
            && self.selected_model().is_none_or(|model| {
                model.catalog_selection.is_none() || self.is_model_ready(model.id())
            })
            && !self.draft.trim().is_empty()
            && self.active_conversation_id.is_some()
    }

    /// 统一处理发送：未选模型保留草稿，未就绪则等待初始化，已就绪才回复。
    pub(super) fn send_message(&mut self) -> Option<ChatAction> {
        if !self.can_send() {
            return None;
        }
        let Some(model) = self.selected_model() else {
            self.model_menu_open = true;
            return None;
        };
        if self.is_model_ready(model.id()) {
            if self.answer_model_identity_question() {
                return None;
            }
            return self.begin_generation().map(ChatAction::Generate);
        }
        let run_id = self.preparation()?.run_id;
        let run_id = self.start_preparation(run_id)?;
        self.pending_draft = Some(std::mem::take(&mut self.draft));
        self.draft_revision = self.draft_revision.wrapping_add(1);
        Some(ChatAction::Prepare(run_id))
    }

    fn finish_pending_draft(&mut self, draft: String) -> Option<GenerationPlan> {
        self.draft = draft;
        if self.answer_model_identity_question() {
            None
        } else {
            self.begin_generation()
        }
    }

    fn answer_model_identity_question(&mut self) -> bool {
        let question = self.draft.trim();
        if !is_model_identity_question(question, &self.models) {
            return false;
        }
        let Some(selected) = self.selected_model() else {
            return false;
        };
        let Some(prepared) = self
            .ready_models
            .iter()
            .find(|ready| {
                ready.model.id == selected.id && selected.variants.contains(&ready.variant)
            })
            .cloned()
        else {
            return false;
        };

        let identity = identity_for_prepared(&prepared);
        let draft = std::mem::take(&mut self.draft).trim().to_string();
        let display_name = if prepared.model.name.trim().is_empty() {
            prepared.model.id.as_str()
        } else {
            prepared.model.name.as_str()
        };
        let answer = format!("当前应用选择的模型是「{display_name}」。");
        let Some(conversation) = self.active_conversation_mut() else {
            self.draft = draft;
            return false;
        };
        conversation.model_id = Some(selected.id);
        conversation.model_identity = Some(identity.clone());
        if conversation.title == "新建会话" {
            conversation.title = draft
                .lines()
                .next()
                .unwrap_or("新建会话")
                .chars()
                .take(32)
                .collect();
        }
        conversation.messages.push(ChatMessage {
            role: MessageRole::User,
            content: draft,
            thinking: None,
            thinking_open: false,
            streaming: false,
            copied: false,
            metrics: None,
            error: None,
            preparation: None,
            model_identity: Some(identity.clone()),
        });
        conversation.messages.push(ChatMessage {
            role: MessageRole::Assistant,
            content: answer,
            thinking: None,
            thinking_open: false,
            streaming: false,
            copied: false,
            metrics: None,
            error: None,
            preparation: None,
            model_identity: Some(identity),
        });
        self.generation_status = None;
        self.generation_notice = None;
        self.close_menus();
        self.mark_history_changed();
        true
    }

    /// 当前选中模型最后一张流程卡片；历史卡片保持可读但不能驱动新任务。
    pub(super) fn preparation(&self) -> Option<&Preparation> {
        self.active_conversation()?
            .messages
            .iter()
            .rev()
            .filter_map(|message| message.preparation.as_ref())
            .find(|p| Some(p.model.id()) == self.selected_model_id())
    }

    /// 启动或重试必须从硬件检测开始；新的编号使旧任务回调失效。
    pub(super) fn start_preparation(&mut self, run_id: u64) -> Option<u64> {
        if self.is_preparation_busy() || self.status_loading || self.status_error.is_some() {
            return None;
        }
        let current = self.preparation()?;
        if current.run_id != run_id
            || !matches!(
                current.stage,
                PreparationStage::AwaitingStart
                    | PreparationStage::Failed
                    | PreparationStage::Cancelled
            )
            || self.is_model_ready(current.model.id())
        {
            return None;
        }
        if current.model.catalog_selection.is_some()
            && current.stage != PreparationStage::AwaitingStart
        {
            return None;
        }
        self.preparation_id = self.preparation_id.wrapping_add(1);
        let new_id = self.preparation_id;
        let preparation = self.preparation_mut()?;
        preparation.run_id = new_id;
        preparation.stage = PreparationStage::Detecting;
        preparation.download_task_id = None;
        preparation.completed_bytes = 0;
        preparation.total_bytes = None;
        preparation.hardware = Hardware::default();
        preparation.hardware_events.clear();
        preparation.events.clear();
        preparation.variant_id = None;
        preparation.actual_digest = None;
        preparation.local_path = None;
        preparation.route_status = None;
        preparation.error = None;
        preparation.collapsed = false;
        self.close_menus();
        Some(new_id)
    }

    /// 仅接受当前匹配列表中的版本，不允许跳过解析或重复点击下载。
    pub(super) fn choose_variant(&mut self, run_id: u64, variant_id: &str) -> bool {
        let (selected_variant, catalog_model) =
            {
                let Some(preparation) = self.preparation_mut() else {
                    return false;
                };
                if preparation.run_id != run_id
                    || preparation.stage != PreparationStage::SelectingVariant
                {
                    return false;
                }
                let Some(variant) = preparation.model.variants.iter().find(|variant| {
                    variant.id == variant_id && variant.fits(&preparation.hardware)
                }) else {
                    return false;
                };
                preparation.variant_id = Some(variant.id.clone());
                preparation.stage = PreparationStage::Downloading;
                preparation.download_task_id = None;
                preparation.completed_bytes = 0;
                (
                    variant.clone(),
                    preparation.model.catalog_selection.is_some(),
                )
            };
        if catalog_model {
            if let Some(preference) = self.saved_preference.as_mut() {
                preference.variant_id = Some(selected_variant.id.clone());
                preference.checksum = Some(selected_variant.expected_sha256.clone());
                preference.deployment_task_id = None;
                preference.restore_attempted = false;
                preference.user_cancelled = false;
            }
        }
        true
    }

    /// 返回当前任务应提交给 Manifest 解析接口的模型标识。
    pub(super) fn resolution_model(&self, run_id: u64) -> Option<String> {
        let preparation = self.preparation()?;
        if preparation.run_id != run_id || preparation.stage != PreparationStage::Detecting {
            return None;
        }
        Some(
            preparation
                .model
                .catalog_selection
                .as_ref()
                .map(|selection| selection.version.model.clone())
                .unwrap_or_else(|| preparation.model.id.clone()),
        )
    }

    /// 返回当前任务确认的外部仓库选择；解析接口必须使用完整仓库身份。
    pub(super) fn resolution_selection(&self, run_id: u64) -> Option<CatalogSelection> {
        let preparation = self.preparation()?;
        if preparation.run_id != run_id || preparation.stage != PreparationStage::Detecting {
            return None;
        }
        preparation.model.catalog_selection.clone()
    }

    /// 接收已完成硬件项；重复项无副作用，矛盾回调结束当前任务。
    pub(super) fn hardware_event(&mut self, run_id: u64, event: HardwareEvent) {
        let Some(p) = self.preparation_mut() else {
            return;
        };
        if p.run_id != run_id || p.stage != PreparationStage::Detecting {
            return;
        }
        if p.hardware_events.contains(&event) {
            return;
        }
        if p.hardware_events
            .iter()
            .any(|old| std::mem::discriminant(old) == std::mem::discriminant(&event))
        {
            self.invalid_preparation("硬件检测项返回矛盾结果");
            return;
        }
        match &event {
            HardwareEvent::Cpu(cpu) => p.hardware.cpu = Some(cpu.clone()),
            HardwareEvent::Gpus(gpus) => p.hardware.gpus = Some(gpus.clone()),
            HardwareEvent::Memory(bytes) => p.hardware.ram_bytes = *bytes,
            HardwareEvent::Disk(bytes) => p.hardware.disk_bytes = *bytes,
        }
        p.hardware_events.push(event);
    }
    /// 检测返回后才能匹配版本；未知资源不推断为充足。
    pub(super) fn finish_hardware(&mut self, run_id: u64, result: Result<Hardware, ChatError>) {
        let Some(p) = self.preparation_mut() else {
            return;
        };
        if p.run_id != run_id || p.stage != PreparationStage::Detecting {
            return;
        }
        let hardware = match result {
            Ok(value) => value,
            Err(error) => {
                self.fail_preparation(error);
                return;
            }
        };
        let consistent = p.hardware_events.iter().all(|event| match event {
            HardwareEvent::Cpu(cpu) => hardware.cpu.as_ref() == Some(cpu),
            HardwareEvent::Gpus(gpus) => hardware.gpus.as_ref() == Some(gpus),
            HardwareEvent::Memory(bytes) => hardware.ram_bytes == *bytes,
            HardwareEvent::Disk(bytes) => hardware.disk_bytes == *bytes,
        });
        if !consistent {
            self.invalid_preparation("硬件返回值与已完成检测项矛盾");
            return;
        }
        p.hardware = hardware;
        if p.model.catalog_selection.is_some() && p.model.variants.is_empty() {
            self.fail_preparation(ChatError {
                kind: ErrorKind::NotConnected,
                operation: Operation::Hardware,
                reason: "尚未接入该仓库版本的工件解析与部署".into(),
            });
            return;
        }
        if p.model
            .variants
            .iter()
            .any(|variant| variant.fits(&p.hardware))
        {
            p.stage = PreparationStage::SelectingVariant;
        } else {
            let reason = p
                .model
                .variants
                .iter()
                .map(|v| format!("{}：{}", v.quantization, v.shortfall(&p.hardware)))
                .collect::<Vec<_>>()
                .join("\n");
            self.fail_preparation(ChatError {
                kind: ErrorKind::InsufficientResources,
                operation: Operation::Hardware,
                reason: format!("硬件不足\n{reason}"),
            });
        }
    }
    /// 接收服务端一次性硬件检测和模型解析结果。
    pub(super) fn finish_model_resolution(
        &mut self,
        run_id: u64,
        result: Result<ModelResolution, ChatError>,
    ) {
        if !self
            .preparation()
            .is_some_and(|p| p.run_id == run_id && p.stage == PreparationStage::Detecting)
        {
            return;
        }
        let resolution = match result {
            Ok(resolution) => resolution,
            Err(error) => {
                self.fail_preparation(error);
                return;
            }
        };
        let reason = resolution.reason.clone();
        let hardware = resolution.hardware.clone();
        let candidates = resolution.variants;
        let has_candidates = !candidates.is_empty();
        let preferred_variant = self.preparation().and_then(|preparation| {
            let selection = preparation.model.catalog_selection.as_ref()?;
            let saved = self.saved_preference.as_ref()?;
            (saved.restore_attempted
                && !saved.user_cancelled
                && selection.version.model == saved.model
                && selection.version.source == saved.source
                && selection.version.revision == saved.revision)
                .then_some(saved.variant_id.as_ref())
                .flatten()
                .zip(saved.checksum.as_ref())
                .map(|(variant_id, checksum)| (variant_id.clone(), checksum.clone()))
        });
        let Some(preparation) = self.preparation_mut() else {
            return;
        };
        if preparation.run_id != run_id || preparation.stage != PreparationStage::Detecting {
            return;
        }
        let consistent = preparation.hardware_events.iter().all(|event| match event {
            HardwareEvent::Cpu(cpu) => hardware.cpu.as_ref() == Some(cpu),
            HardwareEvent::Gpus(gpus) => hardware.gpus.as_ref() == Some(gpus),
            HardwareEvent::Memory(bytes) => hardware.ram_bytes == *bytes,
            HardwareEvent::Disk(bytes) => hardware.disk_bytes == *bytes,
        });
        if !consistent {
            self.invalid_preparation("硬件返回值与已完成检测项矛盾");
            return;
        }
        preparation.hardware = hardware.clone();
        if has_candidates {
            preparation.model.variants = candidates;
        }
        if let Some(reason) = reason {
            self.fail_preparation(ChatError {
                kind: ErrorKind::InsufficientResources,
                operation: Operation::Resolve,
                reason,
            });
            return;
        }
        let use_local_variants = !has_candidates && preparation.model.catalog_selection.is_none();
        if use_local_variants {
            self.finish_hardware(run_id, Ok(hardware));
            return;
        }
        if !has_candidates {
            let (kind, reason) = if preparation.model.catalog_selection.is_some() {
                (
                    ErrorKind::NotConnected,
                    "尚未接入该仓库版本的工件解析与部署".into(),
                )
            } else {
                (
                    ErrorKind::InvalidResult,
                    "模型解析接口没有返回兼容版本".into(),
                )
            };
            self.fail_preparation(ChatError {
                kind,
                operation: Operation::Resolve,
                reason,
            });
            return;
        }
        let preferred_variant = preferred_variant.and_then(|(saved_id, saved_sha256)| {
            preparation
                .model
                .variants
                .iter()
                .find(|variant| {
                    variant.id == saved_id
                        && variant.expected_sha256.eq_ignore_ascii_case(&saved_sha256)
                        && variant.fits(&preparation.hardware)
                })
                .map(|variant| variant.id.clone())
        });
        if let Some(variant_id) = preferred_variant {
            preparation.variant_id = Some(variant_id);
            preparation.stage = PreparationStage::Downloading;
            preparation.download_task_id = None;
            preparation.completed_bytes = 0;
            return;
        }
        preparation.stage = PreparationStage::SelectingVariant;
    }

    /// 用户明确选中版本后才提供初始化输入快照。
    pub(super) fn initialization_request(&self, run_id: u64) -> Option<InitializationRequest> {
        let p = self.preparation()?;
        if p.run_id != run_id || p.stage != PreparationStage::Downloading {
            return None;
        }
        Some(InitializationRequest {
            run_id,
            model: p.model.clone(),
            variant: p.variant()?.clone(),
        })
    }
    /// 严格消费同一任务的类型化事件；下载百分比不意味着后续成功。
    pub(super) fn preparation_event(&mut self, run_id: u64, event: PreparationEvent) {
        let Some(p) = self.preparation_mut() else {
            return;
        };
        if p.run_id != run_id || !p.stage.is_running() {
            return;
        }
        if p.events.contains(&event) {
            return;
        }
        let valid = match &event {
            PreparationEvent::DownloadTaskCreated { task_id }
                if p.stage == PreparationStage::Downloading =>
            {
                if p.model.catalog_selection.is_none()
                    || p.download_task_id.is_some()
                    || !valid_download_task_id(task_id)
                {
                    false
                } else {
                    p.download_task_id = Some(task_id.clone());
                    true
                }
            }
            PreparationEvent::DownloadProgress { completed, total }
                if p.stage == PreparationStage::Downloading =>
            {
                if total.is_some_and(|size| size == 0 || *completed > size) {
                    false
                } else {
                    p.completed_bytes = p.completed_bytes.max(*completed);
                    p.total_bytes = p
                        .total_bytes
                        .max(*total)
                        .map(|size| size.max(p.completed_bytes));
                    true
                }
            }
            PreparationEvent::Downloaded if p.stage == PreparationStage::Downloading => {
                // 下载器完成事件是校验阶段的唯一边界；进度快照可能来自较早的轮询，
                // 不能因为一次暂时落后的 completed_bytes 阻断摘要校验。
                p.completed_bytes = p.total_bytes.unwrap_or(p.completed_bytes);
                p.stage = PreparationStage::Verifying;
                true
            }
            PreparationEvent::DownloadProgress { completed, total }
                if p.stage == PreparationStage::Verifying =>
            {
                // 校验阶段不再修改下载进度，但允许合法的迟到快照通过，避免轮询竞态误报非法状态。
                total.is_none_or(|total| total > 0 && *completed <= total)
            }
            PreparationEvent::Verified {
                expected,
                actual,
                path,
            } if p.stage == PreparationStage::Verifying => {
                if !valid_digest(expected)
                    || !expected.eq_ignore_ascii_case(actual)
                    || p.variant()
                        .is_none_or(|v| !v.expected_sha256.eq_ignore_ascii_case(expected))
                    || path.trim().is_empty()
                    || path.contains('\0')
                {
                    self.fail_preparation(ChatError {
                        kind: ErrorKind::VerificationFailed,
                        operation: Operation::Initialize(PreparationStage::Verifying),
                        reason: "校验失败：摘要不一致、缺失或本地路径为空".into(),
                    });
                    return;
                }
                p.actual_digest = Some(actual.clone());
                p.local_path = Some(path.clone());
                // 下载已完成，不再对它发出远端取消请求。
                p.download_task_id = None;
                p.stage = if p.model.catalog_selection.is_some() {
                    PreparationStage::ArtifactReady
                } else {
                    PreparationStage::LoadingPackage
                };
                true
            }
            PreparationEvent::PackageLoaded if p.stage == PreparationStage::LoadingPackage => {
                p.stage = PreparationStage::Deploying;
                true
            }
            PreparationEvent::Deployed if p.stage == PreparationStage::Deploying => {
                p.stage = PreparationStage::HealthChecking;
                true
            }
            PreparationEvent::Healthy if p.stage == PreparationStage::HealthChecking => {
                p.stage = PreparationStage::Reporting;
                true
            }
            PreparationEvent::Reported if p.stage == PreparationStage::Reporting => true,
            _ => false,
        };
        if valid {
            // 下载回调频率可能很高，只保留最新进度，避免状态无限增长。
            if matches!(event, PreparationEvent::DownloadProgress { .. }) {
                p.events
                    .retain(|old| !matches!(old, PreparationEvent::DownloadProgress { .. }));
            }
            p.events.push(event);
        } else {
            self.invalid_preparation("接口事件跳过必要阶段或下载进度异常");
        }
    }
    /// 原子失效当前初始化运行并取出可取消的 Node 下载任务 ID。
    ///
    /// # Examples
    ///
    /// 当前运行拥有任务 ID 时返回该 ID；本地初始化或硬件检测没有 Node 任务时返回 `None`，
    /// 但仍会使当前运行进入 `Cancelled`，避免取消后的回调继续写入状态。
    ///
    /// # Notes
    ///
    /// 此方法只修改客户端状态，不发 HTTP 请求。调用方拿到任务 ID 后必须先完成远端取消，
    /// 再停止本地初始化 Future；远端取消失败时应调用
    /// [`Self::finish_preparation_cancellation`] 记录错误。
    pub(super) fn request_preparation_cancel(&mut self, run_id: u64) -> Option<String> {
        let task_id = {
            let preparation = self.preparation_mut()?;
            if preparation.run_id != run_id || !preparation.stage.is_running() {
                return None;
            }
            let downloading = matches!(
                preparation.stage,
                PreparationStage::Downloading | PreparationStage::Verifying
            );
            preparation.stage = PreparationStage::Cancelled;
            let task_id = preparation.download_task_id.take();
            if downloading {
                task_id
            } else {
                None
            }
        };
        self.restore_pending_draft();
        task_id
    }

    /// 记录远端取消请求失败，并保持失败状态而不是伪装成已取消。
    ///
    /// # Examples
    ///
    /// 取消接口超时或返回错误时，将其交给此方法可让初始化卡片展示原始结构化错误。
    ///
    /// # Notes
    ///
    /// 只有仍属于同一运行且尚未开始新重试的 `Cancelled` 卡片会被改为 `Failed`；
    /// 新运行不会被旧取消请求的迟到错误覆盖。
    pub(super) fn finish_preparation_cancellation(
        &mut self,
        run_id: u64,
        error: ChatError,
    ) -> bool {
        let Some(preparation) = self.preparation_mut() else {
            return false;
        };
        if preparation.run_id != run_id || preparation.stage != PreparationStage::Cancelled {
            return false;
        }
        preparation.stage = PreparationStage::Failed;
        preparation.local_path = None;
        preparation.error = Some(error);
        self.restore_pending_draft();
        true
    }
    /// 原子认领当前目录工件，防止同一运行重复部署。
    ///
    /// # Examples
    /// 下载成功后使用该运行的原始凭据认领，再发起部署。
    ///
    /// # Notes
    /// 过期或重复结果无副作用，当前凭据不一致则记录失败。
    #[allow(dead_code, reason = "页面协调任务将调用此状态边界")]
    pub(super) fn begin_catalog_deployment(
        &mut self,
        run_id: u64,
        prepared: &PreparedModel,
    ) -> bool {
        let Some(p) = self.preparation_mut() else {
            return false;
        };
        if p.run_id != run_id
            || p.stage != PreparationStage::ArtifactReady
            || p.model.catalog_selection.is_none()
        {
            return false;
        }
        let valid = prepared.is_valid()
            && prepared.model == p.model
            && Some(&prepared.variant) == p.variant()
            && p.actual_digest
                .as_ref()
                .is_some_and(|actual| actual.eq_ignore_ascii_case(&prepared.actual_sha256))
            && p.local_path.as_ref() == Some(&prepared.local_path);
        if !valid {
            self.invalid_preparation("部署凭据与下载模型、版本、摘要或路径不一致");
            return false;
        }
        p.stage = PreparationStage::Deploying;
        true
    }

    /// 消费当前运行的部署结果并按健康状态登记已就绪模型。
    ///
    /// # Examples
    /// 部署成功时仅当前运行的凭据可登记就绪。
    ///
    /// # Notes
    /// 取消或新运行之后到达的旧结果被忽略，不恢复草稿或更改句柄。
    #[allow(dead_code, reason = "页面协调任务将调用此状态边界")]
    pub(super) fn finish_catalog_deployment(
        &mut self,
        run_id: u64,
        prepared: PreparedModel,
        result: Result<(), ChatError>,
    ) -> Option<GenerationPlan> {
        let p = self.preparation_mut()?;
        if p.run_id != run_id
            || p.stage != PreparationStage::Deploying
            || p.model.catalog_selection.is_none()
        {
            return None;
        }
        let valid = prepared.is_valid()
            && prepared.model == p.model
            && Some(&prepared.variant) == p.variant()
            && p.actual_digest
                .as_ref()
                .is_some_and(|actual| actual.eq_ignore_ascii_case(&prepared.actual_sha256))
            && p.local_path.as_ref() == Some(&prepared.local_path);
        if !valid {
            self.invalid_preparation("部署结果凭据与当前运行不一致");
            return None;
        }
        if let Err(mut error) = result {
            if error.operation == Operation::Initialize(PreparationStage::HealthChecking) {
                p.stage = PreparationStage::HealthChecking;
            } else {
                error.operation = Operation::Initialize(PreparationStage::Deploying);
            }
            self.fail_preparation(error);
            return None;
        }
        if prepared
            .route_model_id
            .as_deref()
            .is_none_or(|model_id| model_id.trim().is_empty())
        {
            self.invalid_preparation("部署成功结果缺少有效的路由模型标识");
            return None;
        }
        p.stage = PreparationStage::HealthChecking;
        p.stage = PreparationStage::Ready;
        // 解析出的版本此前只保存在流程卡片中，就绪查询还依赖模型目录中的同一版本。
        if let Some(model) = self
            .models
            .iter_mut()
            .find(|model| model.id == prepared.model.id)
        {
            *model = prepared.model.clone();
        }
        self.record_ready(prepared);
        if let Some(draft) = self.pending_draft.take() {
            return self.finish_pending_draft(draft);
        }
        None
    }

    /// 更新当前目录部署的 Router 准入状态；状态查询失败不改变已就绪结果。
    #[allow(dead_code, reason = "旧部署路由状态兼容测试仍覆盖该状态边界")]
    pub(super) fn set_deployment_route_status(&mut self, run_id: u64, route_status: String) {
        let Some(preparation) = self.preparation_mut() else {
            return;
        };
        if preparation.run_id != run_id || preparation.stage != PreparationStage::Ready {
            return;
        }
        if matches!(
            route_status.as_str(),
            "unroutable"
                | "routable"
                | "saturated"
                | "quarantined"
                | "lost"
                | "detaching"
                | "detached"
                | "failed"
        ) {
            preparation.route_status = Some(route_status);
        }
    }

    /// 最终返回值与全部阶段凭据一致才能记录就绪；目录模型只停在文件已就绪。
    pub(super) fn finish_preparation(
        &mut self,
        run_id: u64,
        result: Result<PreparedModel, ChatError>,
    ) -> Option<GenerationPlan> {
        let stage = self.preparation()?.stage;
        let p = self.preparation_mut()?;
        if p.run_id != run_id
            || (!p.stage.is_running() && p.stage != PreparationStage::ArtifactReady)
        {
            return None;
        }
        let ready = match result {
            Ok(value) => value,
            Err(error) if error.kind == ErrorKind::Cancelled => {
                self.request_preparation_cancel(run_id);
                return None;
            }
            Err(error) => {
                self.fail_preparation(error);
                return None;
            }
        };
        let is_catalog_model = p.model.catalog_selection.is_some();
        let valid = if is_catalog_model {
            stage == PreparationStage::ArtifactReady
                && p.stage == PreparationStage::ArtifactReady
                && ready.is_valid()
                && ready.model == p.model
                && Some(&ready.variant) == p.variant()
                && p.actual_digest
                    .as_ref()
                    .is_some_and(|actual| actual.eq_ignore_ascii_case(&ready.actual_sha256))
                && p.local_path.as_ref() == Some(&ready.local_path)
        } else {
            p.stage == PreparationStage::Reporting
                && p.events.contains(&PreparationEvent::Reported)
                && ready.is_valid()
                && ready.model == p.model
                && Some(&ready.variant) == p.variant()
                && p.actual_digest
                    .as_ref()
                    .is_some_and(|actual| actual.eq_ignore_ascii_case(&ready.actual_sha256))
                && p.local_path.as_ref() == Some(&ready.local_path)
        };
        if !valid {
            self.invalid_preparation("接口提前成功或返回了不匹配的版本、摘要、路径");
            return None;
        }
        if is_catalog_model {
            return None;
        }
        p.stage = PreparationStage::Ready;
        self.record_ready(ready);
        if let Some(draft) = self.pending_draft.take() {
            return self.finish_pending_draft(draft);
        }
        None
    }

    fn record_ready(&mut self, ready: PreparedModel) {
        self.ready_models
            .retain(|old| !(old.model.id == ready.model.id && old.variant.id == ready.variant.id));
        self.ready_models.push(ready);
    }
    fn invalid_preparation(&mut self, reason: &str) {
        let stage = self
            .preparation()
            .map(|p| p.stage)
            .unwrap_or(PreparationStage::Failed);
        self.fail_preparation(ChatError {
            kind: ErrorKind::InvalidResult,
            operation: Operation::Initialize(stage),
            reason: reason.into(),
        });
    }

    /// 等待和终态可以关闭；运行中不关闭，避免假装取消了后台动作。
    pub(super) fn close_preparation(&mut self, run_id: u64) -> bool {
        let Some(preparation) = self.preparation_mut() else {
            return false;
        };
        if preparation.run_id != run_id || preparation.stage.is_running() {
            return false;
        }
        if matches!(
            preparation.stage,
            PreparationStage::AwaitingStart | PreparationStage::SelectingVariant
        ) {
            preparation.stage = PreparationStage::Cancelled;
        }
        preparation.collapsed = true;
        self.restore_pending_draft();
        true
    }

    fn preparation_mut(&mut self) -> Option<&mut Preparation> {
        let selected_id = self.selected_model_id.as_deref();
        let conversation_id = self.active_conversation_id.as_deref()?;
        self.conversations
            .iter_mut()
            .find(|conversation| conversation.id == conversation_id)?
            .messages
            .iter_mut()
            .rev()
            .filter_map(|message| message.preparation.as_mut())
            .find(|p| Some(p.model.id()) == selected_id)
    }

    fn fail_preparation(&mut self, error: ChatError) {
        if let Some(preparation) = self.preparation_mut() {
            preparation.stage = PreparationStage::Failed;
            preparation.local_path = None;
            preparation.error = Some(error);
        }
        self.restore_pending_draft();
    }

    fn restore_pending_draft(&mut self) {
        if let Some(draft) = self.pending_draft.take() {
            self.draft = draft;
            self.draft_revision = self.draft_revision.wrapping_add(1);
        }
    }

    pub(super) fn begin_generation(&mut self) -> Option<GenerationPlan> {
        if !self.can_send()
            || !self
                .selected_model()
                .is_some_and(|model| self.is_model_ready(model.id()))
        {
            return None;
        }
        let selected = self.selected_model()?;
        let prepared = self
            .ready_models
            .iter()
            .find(|ready| {
                ready.model.id == selected.id && selected.variants.contains(&ready.variant)
            })
            .cloned()?;
        let identity = identity_for_prepared(&prepared);
        let reasoning_effort = self.reasoning_effort;
        let conversation_id = self.active_conversation_id.clone()?;
        let draft = std::mem::take(&mut self.draft).trim().to_string();
        self.draft_revision = self.draft_revision.wrapping_add(1);
        let (messages, assistant_message_index) = {
            let conversation = self.active_conversation_mut()?;
            conversation.model_id = Some(selected.id.clone());
            conversation.model_identity = Some(identity.clone());
            if conversation.title == "新建会话" {
                conversation.title = draft
                    .lines()
                    .next()
                    .unwrap_or("新建会话")
                    .chars()
                    .take(32)
                    .collect();
            }
            let mut messages = completed_generation_history(&conversation.messages, &identity);
            messages.push(HistoryMessage {
                role: MessageRole::User,
                content: draft.clone(),
            });
            conversation.messages.push(ChatMessage {
                role: MessageRole::User,
                content: draft,
                thinking: None,
                thinking_open: false,
                streaming: false,
                copied: false,
                metrics: None,
                error: None,
                preparation: None,
                model_identity: Some(identity.clone()),
            });
            let assistant_message_index = conversation.messages.len();
            conversation.messages.push(ChatMessage {
                role: MessageRole::Assistant,
                content: String::new(),
                thinking: None,
                thinking_open: true,
                streaming: true,
                copied: false,
                metrics: None,
                error: None,
                preparation: None,
                model_identity: Some(identity),
            });
            (messages, assistant_message_index)
        };
        self.generation_id = self.generation_id.wrapping_add(1);
        let generation_id = self.generation_id;
        self.active_generations.push(ActiveGeneration {
            generation_id,
            conversation_id: conversation_id.clone(),
            assistant_message_index,
        });
        self.generation_status = None;
        self.generation_notice = None;
        self.close_menus();
        self.mark_history_changed();
        Some(GenerationPlan {
            conversation_id,
            generation_id,
            assistant_message_index,
            request: Box::new(GenerationRequest {
                prepared,
                messages,
                reasoning_effort,
                continue_incomplete: false,
            }),
        })
    }

    /// 只允许使用产生该失败轮次的相同模型制品进行重试。
    pub(super) fn can_retry_generation(
        &self,
        conversation_id: &str,
        assistant_index: usize,
    ) -> bool {
        if self.is_busy()
            || self.status_loading
            || self.status_error.is_some()
            || !self.draft.trim().is_empty()
            || !self.is_active_conversation(conversation_id)
            || !self
                .selected_model()
                .is_some_and(|model| self.is_model_ready(model.id()))
        {
            return false;
        }
        self.retry_generation_matches_selected_artifact(conversation_id, assistant_index)
            == Some(true)
    }

    fn retry_generation_matches_selected_artifact(
        &self,
        conversation_id: &str,
        assistant_index: usize,
    ) -> Option<bool> {
        let selected = self.selected_model()?;
        let prepared = self.ready_models.iter().find(|ready| {
            ready.model.id == selected.id && selected.variants.contains(&ready.variant)
        })?;
        let conversation = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == conversation_id)?;
        let assistant = conversation.messages.get(assistant_index)?;
        if assistant_index + 1 != conversation.messages.len()
            || assistant.role != MessageRole::Assistant
            || assistant.streaming
            || assistant.preparation.is_some()
            || !assistant
                .error
                .as_ref()
                .is_some_and(|error| error.operation == Operation::Generate)
        {
            return None;
        }
        let user = conversation.messages.get(assistant_index.checked_sub(1)?)?;
        if user.role != MessageRole::User
            || user.error.is_some()
            || user.preparation.is_some()
            || user.content.trim().is_empty()
        {
            return None;
        }
        let user_identity = user.model_identity.as_ref()?;
        let assistant_identity = assistant.model_identity.as_ref()?;
        if !identities_match(user_identity, assistant_identity) {
            return None;
        }
        Some(identity_matches_prepared(user_identity, prepared))
    }

    /// 复用失败轮次的问题与助手气泡；普通重试丢弃半截输出，手动续写保留它作为上下文。
    pub(super) fn retry_generation(
        &mut self,
        conversation_id: &str,
        assistant_index: usize,
    ) -> Option<GenerationPlan> {
        if !self.can_retry_generation(conversation_id, assistant_index) {
            return None;
        }
        let selected = self.selected_model()?;
        let prepared = self
            .ready_models
            .iter()
            .find(|ready| {
                ready.model.id == selected.id && selected.variants.contains(&ready.variant)
            })?
            .clone();
        let conversation_id = conversation_id.to_owned();
        let reasoning_effort = self.reasoning_effort;
        let continue_incomplete = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == conversation_id)
            .and_then(|conversation| conversation.messages.get(assistant_index))
            .is_some_and(|message| {
                message.error.as_ref().is_some_and(|error| {
                    error.kind == ErrorKind::Incomplete
                        || (error.kind == ErrorKind::ContextBudget && !message.content.is_empty())
                })
            });
        let messages = {
            let conversation = self.active_conversation_mut()?;
            let user_index = assistant_index.checked_sub(1)?;
            let user_content = conversation.messages.get(user_index)?.content.clone();
            let identity = identity_for_prepared(&prepared);
            conversation.model_id = Some(selected.id.clone());
            conversation.model_identity = Some(identity.clone());
            let mut messages =
                completed_generation_history(&conversation.messages[..user_index], &identity);
            messages.push(HistoryMessage {
                role: MessageRole::User,
                content: user_content,
            });
            let assistant = conversation.messages.get_mut(assistant_index)?;
            if continue_incomplete {
                messages.push(HistoryMessage {
                    role: MessageRole::Assistant,
                    content: assistant.content.clone(),
                });
                messages.push(HistoryMessage {
                    role: MessageRole::User,
                    content: "请从上一条回复结束处继续，不要重复已经完成的内容。".into(),
                });
            } else {
                assistant.content.clear();
                assistant.thinking = None;
            }
            assistant.thinking_open = true;
            assistant.streaming = true;
            assistant.copied = false;
            assistant.metrics = None;
            assistant.error = None;
            messages
        };
        self.generation_id = self.generation_id.wrapping_add(1);
        let generation_id = self.generation_id;
        self.active_generations.push(ActiveGeneration {
            generation_id,
            conversation_id: conversation_id.clone(),
            assistant_message_index: assistant_index,
        });
        self.generation_status = None;
        self.generation_notice = None;
        self.close_menus();
        self.mark_history_changed();
        Some(GenerationPlan {
            conversation_id,
            generation_id,
            assistant_message_index: assistant_index,
            request: Box::new(GenerationRequest {
                prepared,
                messages,
                reasoning_effort,
                continue_incomplete,
            }),
        })
    }
    pub(super) fn is_generation_active(&self, plan: &GenerationPlan) -> bool {
        self.active_generations.iter().any(|generation| {
            generation.generation_id == plan.generation_id
                && generation.conversation_id == plan.conversation_id
                && generation.assistant_message_index == plan.assistant_message_index
        })
    }

    /// 正文与思考增量独立积累，旧请求或停止后的事件不再写入。
    pub(super) fn generation_event(
        &mut self,
        plan: &GenerationPlan,
        event: GenerationEvent,
    ) -> bool {
        if !self.is_generation_active(plan) {
            return false;
        }
        let event = match event {
            GenerationEvent::Status(status) => {
                if self.is_active_conversation(&plan.conversation_id) {
                    self.generation_status = Some(status);
                }
                return true;
            }
            GenerationEvent::Notice(notice) => {
                if self.is_active_conversation(&plan.conversation_id) {
                    self.generation_notice = Some(notice);
                }
                return true;
            }
            event => {
                if self.is_active_conversation(&plan.conversation_id) {
                    self.generation_status = None;
                }
                event
            }
        };
        let Some(message) = self
            .conversations
            .iter_mut()
            .find(|conversation| conversation.id == plan.conversation_id)
            .and_then(|conversation| conversation.messages.get_mut(plan.assistant_message_index))
        else {
            return false;
        };
        if message.role != MessageRole::Assistant || !message.streaming {
            return false;
        }
        match event {
            GenerationEvent::Content(chunk) => message.content.push_str(&chunk),
            GenerationEvent::Thinking(chunk) => message
                .thinking
                .get_or_insert_with(String::new)
                .push_str(&chunk),
            GenerationEvent::Status(_) => return false,
            GenerationEvent::Notice(_) => return false,
            GenerationEvent::ReplaceContent(content) => message.content = content,
        }
        self.mark_history_changed();
        true
    }

    /// 缺省指标保持缺省；错误留在原助手消息，不编造补充回复。
    pub(super) fn complete_generation(
        &mut self,
        plan: &GenerationPlan,
        result: Result<Option<InferenceMetrics>, ChatError>,
    ) -> bool {
        if !self.is_generation_active(plan) {
            return false;
        }
        if let Err(error) = &result {
            if error.kind == ErrorKind::ContextBudget {
                let Some(user_index) = plan.assistant_message_index.checked_sub(1) else {
                    return false;
                };
                if plan.request.continue_incomplete {
                    let Some(assistant) = self
                        .conversations
                        .iter_mut()
                        .find(|conversation| conversation.id == plan.conversation_id)
                        .and_then(|conversation| {
                            let user_is_valid = conversation
                                .messages
                                .get(user_index)
                                .is_some_and(|message| message.role == MessageRole::User);
                            user_is_valid
                                .then(|| {
                                    conversation.messages.get_mut(plan.assistant_message_index)
                                })
                                .flatten()
                        })
                    else {
                        return false;
                    };
                    if assistant.role != MessageRole::Assistant || !assistant.streaming {
                        return false;
                    }
                    assistant.streaming = false;
                    assistant.error = Some(error.clone());
                    self.finish_generation(plan);
                    if self.is_active_conversation(&plan.conversation_id) {
                        self.generation_notice = Some(error.reason.clone());
                    }
                    return true;
                }

                let can_restore_draft = self.is_active_conversation(&plan.conversation_id)
                    && self.draft.is_empty()
                    && !self.active_generations.iter().any(|generation| {
                        generation.generation_id != plan.generation_id
                            && generation.conversation_id == plan.conversation_id
                    });
                let restored_draft = if can_restore_draft {
                    self.conversations
                        .iter()
                        .find(|conversation| conversation.id == plan.conversation_id)
                        .and_then(|conversation| {
                            (plan.assistant_message_index + 1 == conversation.messages.len())
                                .then(|| conversation.messages.get(user_index))
                                .flatten()
                        })
                        .filter(|message| {
                            message.role == MessageRole::User
                                && message.error.is_none()
                                && message.preparation.is_none()
                        })
                        .map(|message| message.content.clone())
                } else {
                    None
                };
                if let Some(restored_draft) = restored_draft {
                    let Some(conversation) = self
                        .conversations
                        .iter_mut()
                        .find(|conversation| conversation.id == plan.conversation_id)
                    else {
                        return false;
                    };
                    conversation.messages.truncate(user_index);
                    self.draft = restored_draft;
                    self.draft_revision = self.draft_revision.wrapping_add(1);
                    self.finish_generation(plan);
                    self.generation_notice = Some(error.reason.clone());
                    self.mark_history_changed();
                    return true;
                }
            }
        }

        if let Err(error) = &result {
            if error.kind == ErrorKind::ContextBudget
                && self.is_active_conversation(&plan.conversation_id)
            {
                self.generation_notice = Some(error.reason.clone());
            }
        }
        let Some(message) = self
            .conversations
            .iter_mut()
            .find(|conversation| conversation.id == plan.conversation_id)
            .and_then(|conversation| conversation.messages.get_mut(plan.assistant_message_index))
        else {
            return false;
        };
        if message.role != MessageRole::Assistant || !message.streaming {
            return false;
        }
        message.streaming = false;
        match result {
            Ok(metrics) => message.metrics = metrics,
            Err(error) => message.error = Some(error),
        }
        self.finish_generation(plan);
        self.mark_history_changed();
        true
    }

    // 状态层按会话隔离活动生成，结束一个请求不能清除其他会话的状态。
    fn finish_generation(&mut self, plan: &GenerationPlan) {
        self.active_generations
            .retain(|generation| generation.generation_id != plan.generation_id);
        if self.is_active_conversation(&plan.conversation_id)
            && !self.is_active_conversation_generating()
        {
            self.generation_status = None;
        }
    }

    pub(super) fn interrupt_active_generations(&mut self) -> Vec<u64> {
        let Some(conversation_id) = self.active_conversation_id.clone() else {
            return Vec::new();
        };
        let interrupted: Vec<_> = self
            .active_generations
            .iter()
            .filter(|generation| generation.conversation_id == conversation_id)
            .cloned()
            .collect();
        for generation in &interrupted {
            if let Some(message) = self
                .conversations
                .iter_mut()
                .find(|conversation| conversation.id == generation.conversation_id)
                .and_then(|conversation| {
                    conversation
                        .messages
                        .get_mut(generation.assistant_message_index)
                })
            {
                if message.role == MessageRole::Assistant {
                    message.streaming = false;
                    message.error = Some(ChatError {
                        kind: ErrorKind::Cancelled,
                        operation: Operation::Generate,
                        reason: "生成已中断，未完成内容不会进入后续上下文".into(),
                    });
                }
            }
        }
        self.active_generations
            .retain(|generation| generation.conversation_id != conversation_id);
        self.generation_status = None;
        if interrupted.is_empty() {
            return Vec::new();
        }
        self.mark_history_changed();
        interrupted
            .into_iter()
            .map(|generation| generation.generation_id)
            .collect()
    }

    pub(super) fn mark_message_copied(
        &mut self,
        conversation_id: &str,
        message_index: usize,
        copied: bool,
    ) -> bool {
        let Some(conversation) = self
            .conversations
            .iter_mut()
            .find(|conversation| conversation.id == conversation_id)
        else {
            return false;
        };
        let Some(message) = conversation.messages.get_mut(message_index) else {
            return false;
        };
        if message.role != MessageRole::Assistant {
            return false;
        }
        message.copied = copied;
        true
    }

    fn create_conversation(&mut self, model_id: Option<String>) {
        let id = format!("conversation-{}", self.next_conversation_number);
        self.next_conversation_number = self.next_conversation_number.wrapping_add(1);
        self.conversations.push(ChatConversation {
            id: id.clone(),
            title: "新建会话".into(),
            model_id,
            model_identity: None,
            messages: Vec::new(),
        });
        self.active_conversation_id = Some(id);
        self.mark_history_changed();
    }

    fn active_conversation_mut(&mut self) -> Option<&mut ChatConversation> {
        let id = self.active_conversation_id.as_deref()?;
        self.conversations
            .iter_mut()
            .find(|conversation| conversation.id == id)
    }
}

#[cfg(test)]
#[path = "state_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "restore_tests.rs"]
mod restore_tests;
