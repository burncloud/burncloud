//! 聊天模块内部的接口数据契约与纯资源比较；不生成外部能力结果。

use super::state::ReasoningEffort;
use serde::{Deserialize, Serialize};

/// 字节与 GiB 的展示换算基数。
pub(super) const GIB: u64 = 1024 * 1024 * 1024;
const KIB: u64 = 1024;

/// 模型身份与显示名称分离，更新时间采用可排序的 ISO 日期或时间。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChatModel {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) updated_at: Option<String>,
    pub(super) variants: Vec<ModelVariant>,
    /// 真实目录选择快照，不等同于量化工件。
    pub(super) catalog_selection: Option<super::catalog::CatalogSelection>,
}
impl ChatModel {
    /// 返回稳定模型标识，不以显示名称代替。
    pub(super) fn id(&self) -> &str {
        &self.id
    }
}

/// 版本及不可变工件快照；资源要求统一使用字节。
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct ModelVariant {
    pub(super) id: String,
    pub(super) quantization: String,
    pub(super) runtime: String,
    pub(super) artifact_source: String,
    pub(super) expected_sha256: String,
    pub(super) ram_bytes: u64,
    pub(super) vram_bytes: u64,
    pub(super) disk_bytes: u64,
    /// 状态接口提供的原始工件大小；解析候选不重复推断该值。
    ///
    /// # Examples
    /// 状态响应中的 `1024` 字节工件保存为 `Some(1024)`。
    ///
    /// # Notes
    /// 解析响应不单独提供原始工件大小，因此保留为 `None`。
    #[serde(default)]
    pub(super) file_size_bytes: Option<u64>,
}
impl ModelVariant {
    /// RAM 和磁盘未知时不视为充足；显存只比较单卡最大可用量。
    ///
    /// 显存门槛为 `0` 表示外部仓库未声明要求，不能因为当前没有可识别 GPU
    /// 就阻挡该候选；真正的显存门槛仍必须有已知单卡容量才能通过。
    pub(super) fn fits(&self, hardware: &Hardware) -> bool {
        let vram = (self.vram_bytes == 0)
            .then_some(0)
            .or_else(|| hardware.max_vram());
        [
            (self.ram_bytes, hardware.ram_bytes),
            (self.vram_bytes, vram),
            (self.disk_bytes, hardware.disk_bytes),
        ]
        .into_iter()
        .all(|(required, available)| available.is_some_and(|value| value >= required))
    }
    /// 直接列出不足差额或未知项，不计算推荐评分。
    pub(super) fn shortfall(&self, hardware: &Hardware) -> String {
        let vram = (self.vram_bytes == 0)
            .then_some(0)
            .or_else(|| hardware.max_vram());
        [
            ("内存", self.ram_bytes, hardware.ram_bytes),
            ("显存", self.vram_bytes, vram),
            ("磁盘", self.disk_bytes, hardware.disk_bytes),
        ]
        .into_iter()
        .filter_map(|(name, required, available)| match available {
            None => Some(format!("{name}要求 {} GiB，可用量未知", gib(required))),
            Some(value) if value < required => Some(format!(
                "{name}要求 {} GiB，可用 {} GiB，差 {} GiB",
                gib(required),
                gib(value),
                gib(required - value)
            )),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("；")
    }
}
/// 只在展示边界转换单位。
pub(super) fn gib(bytes: u64) -> String {
    format!("{:.2}", bytes as f64 / GIB as f64)
}

/// 将下载字节数转换为适合界面阅读的二进制单位，并保留两位小数。
pub(super) fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= KIB as f64 && unit < UNITS.len() - 1 {
        value /= KIB as f64;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}
/// 未知资源使用明确的文字，而非零或充足。
pub(super) fn resource_label(bytes: Option<u64>) -> String {
    bytes
        .map(|value| format!("{} GiB", gib(value)))
        .unwrap_or_else(|| "未知".into())
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Platform {
    Windows,
    MacOs,
    Linux,
    Other,
}
impl Platform {
    /// 平台名称仅用于呈现后端结果。
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
            Self::Other => "其他",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Gpu {
    pub(super) name: String,
    pub(super) available_bytes: Option<u64>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ModelResolution {
    pub(super) hardware: Hardware,
    pub(super) variants: Vec<ModelVariant>,
    pub(super) reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Hardware {
    pub(super) platform: Option<Platform>,
    pub(super) cpu: Option<String>,
    pub(super) gpus: Option<Vec<Gpu>>,
    pub(super) ram_bytes: Option<u64>,
    pub(super) disk_bytes: Option<u64>,
}
impl Hardware {
    /// 已知无 GPU 时可用显存为零；未知 GPU 不推断为可用。
    pub(super) fn max_vram(&self) -> Option<u64> {
        self.gpus.as_ref().and_then(|gpus| {
            if gpus.is_empty() {
                Some(0)
            } else {
                gpus.iter().filter_map(|gpu| gpu.available_bytes).max()
            }
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum HardwareEvent {
    Cpu(String),
    Gpus(Vec<Gpu>),
    Memory(Option<u64>),
    Disk(Option<u64>),
}

/// 一张流程卡片的全部阶段，失败原因单独保存以避免多套状态机。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PreparationStage {
    AwaitingStart,
    Detecting,
    SelectingVariant,
    Downloading,
    Verifying,
    /// Node 已完成下载和摘要校验，但尚未部署模型。
    ArtifactReady,
    LoadingPackage,
    Deploying,
    HealthChecking,
    Reporting,
    Ready,
    Failed,
    Cancelled,
}

impl PreparationStage {
    /// 返回描述当前流程的阶段名称。
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::AwaitingStart => "启用中…（等待点击下载或发送消息）",
            Self::Detecting => "正在进行硬件检测…",
            Self::SelectingVariant => "模型解析完成，请选择量化版本",
            Self::Downloading => "正在下载模型…",
            Self::Verifying => "下载完成，正在校验摘要…",
            Self::ArtifactReady => "模型文件已下载并完成校验（尚未部署）",
            Self::LoadingPackage => "正在加载安装包…",
            Self::Deploying => "正在自动部署…",
            Self::HealthChecking => "正在健康检查…",
            Self::Reporting => "正在上报模型状态…",
            Self::Ready => "部署成功，模型已就绪",
            Self::Failed => "初始化失败",
            Self::Cancelled => "已关闭初始化流程",
        }
    }

    /// 是否仍在等待后端结果；等待用户选择版本时必须暂停。
    pub(super) fn is_running(self) -> bool {
        matches!(
            self,
            Self::Detecting
                | Self::Downloading
                | Self::Verifying
                | Self::ArtifactReady
                | Self::LoadingPackage
                | Self::Deploying
                | Self::HealthChecking
                | Self::Reporting
        )
    }
}

/// 流程事件必须按现有阶段顺序消费；重复的同值回调不再次产生副作用。
#[derive(Clone, Debug, PartialEq)]
pub(super) enum PreparationEvent {
    DownloadTaskCreated {
        task_id: String,
    },
    DownloadProgress {
        completed: u64,
        total: Option<u64>,
    },
    Downloaded,
    Verified {
        expected: String,
        actual: String,
        path: String,
    },
    PackageLoaded,
    Deployed,
    Healthy,
    Reported,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Preparation {
    pub(super) run_id: u64,
    pub(super) model: ChatModel,
    pub(super) stage: PreparationStage,
    /// 当前 Node 异步下载任务的稳定标识；本地模型初始化保持为空。
    pub(super) download_task_id: Option<String>,
    pub(super) completed_bytes: u64,
    pub(super) total_bytes: Option<u64>,
    pub(super) hardware_events: Vec<HardwareEvent>,
    pub(super) hardware: Hardware,
    pub(super) variant_id: Option<String>,
    pub(super) events: Vec<PreparationEvent>,
    pub(super) actual_digest: Option<String>,
    pub(super) local_path: Option<String>,
    /// Node 部署成功后返回的 Router 准入状态；查询失败时保持未知。
    pub(super) route_status: Option<String>,
    pub(super) error: Option<ChatError>,
    pub(super) collapsed: bool,
}
impl Preparation {
    /// 未知下载总量不生成百分比；检测项按已完成回调显示。
    #[allow(dead_code, reason = "测试保留整数百分比接口，页面使用细粒度比例")]
    pub(super) fn progress(&self) -> Option<u8> {
        if self.stage == PreparationStage::Detecting {
            return Some((self.hardware_events.len() * 25) as u8);
        }
        self.total_bytes
            .filter(|total| *total > 0)
            .map(|total| ((u128::from(self.completed_bytes) * 100) / u128::from(total)) as u8)
    }
    /// 返回细粒度下载百分比，避免大文件早期整数百分比长期显示为 0。
    pub(super) fn progress_ratio(&self) -> Option<f64> {
        let total = self.total_bytes.filter(|total| *total > 0)?;
        let percent = (self.completed_bytes as f64 * 100.0) / total as f64;
        Some(percent.clamp(0.0, 100.0))
    }

    /// 获取已确认的版本快照。
    pub(super) fn variant(&self) -> Option<&ModelVariant> {
        self.model
            .variants
            .iter()
            .find(|v| Some(v.id.as_str()) == self.variant_id.as_deref())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct InitializationRequest {
    pub(super) run_id: u64,
    pub(super) model: ChatModel,
    pub(super) variant: ModelVariant,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PreparedModel {
    pub(super) model: ChatModel,
    pub(super) variant: ModelVariant,
    pub(super) actual_sha256: String,
    pub(super) local_path: String,
    /// 服务端自动部署后返回的真实路由模型标识；旧本地替身为空。
    pub(super) route_model_id: Option<String>,
}
impl PreparedModel {
    /// 校验后端成功凭据，不访问磁盘；真实文件校验属于后端职责。
    pub(super) fn is_valid(&self) -> bool {
        !self.model.id.trim().is_empty()
            && self.model.variants.contains(&self.variant)
            && valid_digest(&self.variant.expected_sha256)
            && self
                .actual_sha256
                .eq_ignore_ascii_case(&self.variant.expected_sha256)
            && !self.local_path.trim().is_empty()
            && !self.local_path.contains('\0')
    }
}
/// 接受 SHA-256 十六进制摘要及显式算法前缀。
pub(super) fn valid_digest(value: &str) -> bool {
    let digest = value.strip_prefix("sha256:").unwrap_or(value);
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ErrorKind {
    Cancelled,
    InvalidParameter,
    NotFound,
    NotConnected,
    AuthenticationFailed,
    InsufficientResources,
    VerificationFailed,
    #[allow(
        dead_code,
        reason = "接口契约要求保留超时错误，本地成功替身不主动产生超时"
    )]
    Timeout,
    #[allow(
        dead_code,
        reason = "接口契约要求保留执行错误，故障只由独立测试替身注入"
    )]
    ExecutionFailed,
    Incomplete,
    ContextBudget,
    InvalidResult,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Operation {
    Search,
    Status,
    Hardware,
    Resolve,
    Initialize(PreparationStage),
    Generate,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChatError {
    pub(super) kind: ErrorKind,
    pub(super) operation: Operation,
    pub(super) reason: String,
}
impl std::fmt::Display for ChatError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.reason)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HistoryMessage {
    pub(super) role: MessageRole,
    pub(super) content: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GenerationRequest {
    pub(super) prepared: PreparedModel,
    pub(super) messages: Vec<HistoryMessage>,
    pub(super) reasoning_effort: ReasoningEffort,
    pub(super) continue_incomplete: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum GenerationEvent {
    Content(String),
    Thinking(String),
    Status(String),
    Notice(String),
    ReplaceContent(String),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum MessageRole {
    User,
    Assistant,
    System,
}

/// 后端可选返回的推理指标；缺失时不补造。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InferenceMetrics {
    pub(super) tokens_per_second: f32,
    pub(super) ttft_ms: u32,
    pub(super) node: String,
    pub(super) cost_usd: f64,
    pub(super) prompt_tokens: u32,
    pub(super) completion_tokens: u32,
}

/// 复用消息列表承载流程卡片，关闭后仍保留结果摘要；对话轮次记录其生成工件身份。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChatMessage {
    pub(super) role: MessageRole,
    pub(super) content: String,
    pub(super) thinking: Option<String>,
    pub(super) thinking_open: bool,
    pub(super) streaming: bool,
    pub(super) copied: bool,
    pub(super) metrics: Option<InferenceMetrics>,
    pub(super) error: Option<ChatError>,
    pub(super) preparation: Option<Preparation>,
    /// 用户/助手轮次所属的模型制品；准备流程卡片没有该身份。
    pub(super) model_identity: Option<ConversationModelIdentity>,
}

/// 完整模型工件身份，用于隔离同一会话内不同模型的上下文。
///
/// # Examples
/// 同一目录模型但 Variant 或 SHA-256 摘要变化时，会话身份也随之变化。
///
/// # Notes
/// 用于显示会话所用模型；历史可保存该非敏感身份摘要，但不保存本地路径或访问凭据。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConversationModelIdentity {
    pub(super) model_id: String,
    pub(super) variant_id: String,
    pub(super) artifact_source: String,
    pub(super) expected_sha256: String,
    pub(super) actual_sha256: String,
}

/// 当前浏览器本地保存的聊天会话记录；具体持久化格式由 Chat 历史快照负责。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChatConversation {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) model_id: Option<String>,
    /// 最近选用的完整模型制品；历史轮次以各自消息上的身份为准。
    pub(super) model_identity: Option<ConversationModelIdentity>,
    pub(super) messages: Vec<ChatMessage>,
}
