//! 默认本地替身；目录、设备、路径、摘要、回复与延迟仅在这里生成。

use super::{
    catalog::{CatalogClient, CatalogRestore, CatalogSelection},
    inference::generate_via_router,
    model::{
        valid_digest, ChatError, ChatModel, ErrorKind, GenerationEvent, GenerationRequest, Gpu,
        Hardware, HardwareEvent, InferenceMetrics, InitializationRequest, MessageRole,
        ModelResolution, ModelVariant, Operation, Platform, PreparationEvent, PreparationStage,
        PreparedModel, GIB,
    },
    preference::SavedModelPreference,
};
use std::{future::Future, pin::Pin};

/// 单线程界面使用标准库 boxed future；不要求替身引入执行器依赖。
pub(super) type BackendFuture<T> = Pin<Box<dyn Future<Output = Result<T, ChatError>>>>;
/// 回调按调用顺序同步交付，取消 future 后不得再主动交付。
pub(super) type Callback<T> = Box<dyn FnMut(T)>;
/// 聊天模块内部替换边界，不对客户端其他模块公开。
///
/// # Examples
/// 页面持有一个本地实例；测试以相同五个方法注入可控结果。
///
/// # Notes
/// 初始化成功必须包含完整阶段凭据，生成指标可以缺省。丢弃 future 表示取消请求。
pub(super) trait ChatBackend {
    /// 接受空关键词；返回持有的名称、ID、描述、可选更新时间和版本快照。
    #[allow(
        dead_code,
        reason = "保留现有五方法后端契约，目录选择已改用 HTTP，工件测试仍使用此方法"
    )]
    fn search(&self, keyword: String) -> BackendFuture<Vec<ChatModel>>;
    /// 查询本客户端可用的版本凭据；未知 ID 和空 ID 返回结构化错误。
    fn model_status(&self, model_id: String) -> BackendFuture<Vec<PreparedModel>>;
    /// 回调报告已完成项，最终资源快照与回调一致；未知量保留为 None。
    fn detect_hardware(&self, callback: Callback<HardwareEvent>) -> BackendFuture<Hardware>;
    /// 在同一次后端调用中检测硬件并解析兼容 Variant；旧替身默认只提供硬件快照。
    fn resolve_model(
        &self,
        _model: String,
        callback: Callback<HardwareEvent>,
    ) -> BackendFuture<ModelResolution> {
        let future = self.detect_hardware(callback);
        Box::pin(async move {
            let hardware = future.await?;
            Ok(ModelResolution {
                hardware,
                variants: Vec::new(),
                reason: None,
            })
        })
    }
    /// 解析前端确认的外部仓库模型；默认替身仅回传硬件快照。
    fn resolve_catalog_model(
        &self,
        _selection: CatalogSelection,
        callback: Callback<HardwareEvent>,
    ) -> BackendFuture<ModelResolution> {
        self.resolve_model(String::new(), callback)
    }
    /// 仅接受用户已确认版本；目录模型回调下载和校验后停在文件已就绪，本地替身继续完成后续模拟阶段。
    fn initialize(
        &self,
        request: InitializationRequest,
        callback: Callback<PreparationEvent>,
    ) -> BackendFuture<PreparedModel>;
    /// 取消远端模型下载任务；本地替身默认返回连接错误，不伪装取消成功。
    ///
    /// # Examples
    ///
    /// 页面只在 `Preparation` 已记录 Node 任务 ID 后调用此边界。
    ///
    /// # Notes
    ///
    /// 调用方必须在此 future 完成后再停止本地初始化 future，以避免远端下载遗留。
    fn cancel_download_task(&self, task_id: String) -> BackendFuture<()> {
        Box::pin(async move {
            if task_id.trim().is_empty() {
                Err(error(
                    ErrorKind::InvalidParameter,
                    Operation::Initialize(PreparationStage::Downloading),
                    "下载任务 ID 不能为空",
                ))
            } else {
                Err(error(
                    ErrorKind::NotConnected,
                    Operation::Initialize(PreparationStage::Downloading),
                    "当前后端没有可取消的远端下载任务",
                ))
            }
        })
    }
    /// 请求部署已校验的目录模型路径；默认替身不伪装部署成功。
    ///
    /// # Examples
    /// 仅目录模型的已验证下载结果可传入此边界。
    ///
    /// # Notes
    /// 本地替身返回未连接错误，调用者不能将其当作部署成功。
    #[allow(dead_code, reason = "页面协调任务将调用此部署边界")]
    fn deploy_model(&self, model_path: String) -> BackendFuture<()> {
        Box::pin(async move {
            let operation = Operation::Initialize(PreparationStage::Deploying);
            if model_path.is_empty() || model_path.contains('\0') {
                Err(error(
                    ErrorKind::InvalidParameter,
                    operation,
                    "模型路径无效",
                ))
            } else {
                Err(error(
                    ErrorKind::NotConnected,
                    operation,
                    "当前后端未连接部署服务",
                ))
            }
        })
    }
    /// 传入实际用户/助手历史及推理强度；流式回调正文和思考，指标可缺省。
    /// 部署后查询 Router 准入状态；默认替身只报告部署完成，不伪造本机路由状态。
    #[allow(
        dead_code,
        reason = "保留旧控制台部署兼容边界，目录页面已迁移到异步部署任务"
    )]
    fn deploy_model_with_route(&self, model_path: String) -> BackendFuture<Option<String>> {
        let future = self.deploy_model(model_path);
        Box::pin(async move { future.await.map(|()| None) })
    }
    /// 通过服务端异步部署目录模型，并返回真实部署凭据。
    fn deploy_catalog_model(
        &self,
        request: InitializationRequest,
        prepared: PreparedModel,
        _task_created: Callback<String>,
    ) -> BackendFuture<PreparedModel> {
        let _ = request;
        let model_path = prepared.local_path.clone();
        let deployment = self.deploy_model_with_route(model_path);
        Box::pin(async move { deployment.await.map(|_| prepared) })
    }

    /// 查询本机目录身份及已保存部署任务的当前状态。
    fn restore_catalog_model(
        &self,
        _preference: SavedModelPreference,
    ) -> BackendFuture<CatalogRestore> {
        Box::pin(async {
            Err(error(
                ErrorKind::NotConnected,
                Operation::Status,
                "当前后端不支持恢复本机目录模型",
            ))
        })
    }

    fn generate(
        &self,
        request: GenerationRequest,
        callback: Callback<GenerationEvent>,
    ) -> BackendFuture<Option<InferenceMetrics>>;
}
/// 默认替身不执行网络、探测、下载、文件校验或推理。
#[derive(Default)]
pub(super) struct LocalBackend;

pub(super) const LOCAL_DIGEST: &str =
    "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn local_model(id: &str, description: &str, date: &str) -> ChatModel {
    let large = id == "qwen3.6-max";
    let versions = if large {
        vec![("q8", "Q8_0", 96, 48, 256)]
    } else {
        vec![("q4", "Q4_K_M", 8, 0, 4), ("q8", "Q8_0", 16, 8, 8)]
    };
    ChatModel {
        id: id.into(),
        name: id.into(),
        description: description.into(),
        updated_at: Some(date.into()),
        catalog_selection: None,
        variants: versions
            .into_iter()
            .map(|(id, quantization, ram, vram, disk)| ModelVariant {
                id: id.into(),
                quantization: quantization.into(),
                runtime: "local-placeholder".into(),
                artifact_source: "local-fixture://catalog".into(),
                expected_sha256: LOCAL_DIGEST.into(),
                ram_bytes: ram * GIB,
                vram_bytes: vram * GIB,
                disk_bytes: disk * GIB,
                file_size_bytes: None,
            })
            .collect(),
    }
}
fn catalog() -> Vec<ChatModel> {
    vec![
        local_model(
            "qwen3.6-max",
            "需要较高的内存、显存和磁盘资源。",
            "2026-10-24",
        ),
        local_model("qwen3:0.6b", "轻量对话与快速体验。", "2026-10-23"),
        local_model("qwen3:1.7b", "中文问答与日常助手。", "2026-10-23"),
        local_model("qwen3:4b", "本地对话与文本摘要。", "2026-10-22"),
        local_model("qwen3:8b", "通用对话与多语言任务。", "2026-10-21"),
        local_model("qwen3:14b", "长文本理解与知识问答。", "2026-10-20"),
        local_model("qwen3:30b", "多步骤任务与内容生成。", "2026-10-19"),
        local_model("qwen3:32b", "复杂指令与文本分析。", "2026-10-18"),
        local_model("qwen2.5:0.5b", "低资源对话体验。", "2026-10-17"),
        local_model("qwen2.5:3b", "短文本摘要与分类。", "2026-10-16"),
        local_model("qwen2.5:7b", "中文写作与通用问答。", "2026-10-15"),
        local_model("qwen2.5-coder:7b", "代码编写与解释。", "2026-10-14"),
        local_model("deepseek-r1:1.5b", "推理流程与分段回复体验。", "2026-10-13"),
        local_model("llama3.2:1b", "轻量对话与日常问答。", "2026-10-12"),
    ]
}
fn current_platform() -> Platform {
    if cfg!(all(feature = "desktop", target_os = "macos")) {
        Platform::MacOs
    } else if cfg!(all(feature = "desktop", target_os = "linux")) {
        Platform::Linux
    } else {
        Platform::Windows
    }
}
fn hardware(platform: Platform) -> Hardware {
    let (cpu, gpu) = match platform {
        Platform::Windows => ("x64 CPU · 8 核", "独立 GPU"),
        Platform::MacOs => ("Apple CPU · 8 核", "Apple GPU"),
        Platform::Linux => ("x64 CPU · 8 核", "Linux GPU"),
        Platform::Other => ("Unknown CPU", "Unknown GPU"),
    };
    Hardware {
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
fn example_path(platform: Platform, model: &str, variant: &str) -> String {
    let name = model.replace(':', "-");
    match platform {
        Platform::Windows => format!(r"C:\BurnCloud\models\{name}-{variant}.gguf"),
        Platform::MacOs => format!("/Users/user/BurnCloud/models/{name}-{variant}.gguf"),
        Platform::Linux => format!("/home/user/BurnCloud/models/{name}-{variant}.gguf"),
        Platform::Other => format!("/tmp/BurnCloud/models/{name}-{variant}.gguf"),
    }
}
fn error(kind: ErrorKind, operation: Operation, reason: &str) -> ChatError {
    ChatError {
        kind,
        operation,
        reason: reason.into(),
    }
}
async fn pause() {
    tokio::time::sleep(std::time::Duration::from_millis(180)).await;
}

/// 生产页面使用主服务硬件与目录下载接口；本地占位模型继续复用本地模拟实现。
pub(super) struct HttpBackend {
    local: LocalBackend,
    hardware_client: Result<CatalogClient, ChatError>,
    api_token: Option<String>,
}

impl Default for HttpBackend {
    fn default() -> Self {
        let hardware_client = CatalogClient::from_env().map_err(|error| ChatError {
            kind: error.kind,
            operation: Operation::Hardware,
            reason: error.reason,
        });
        Self {
            local: LocalBackend,
            hardware_client,
            api_token: api_token_from_environment(),
        }
    }
}

impl ChatBackend for HttpBackend {
    fn search(&self, keyword: String) -> BackendFuture<Vec<ChatModel>> {
        self.local.search(keyword)
    }

    fn model_status(&self, model_id: String) -> BackendFuture<Vec<PreparedModel>> {
        self.local.model_status(model_id)
    }

    fn detect_hardware(&self, mut callback: Callback<HardwareEvent>) -> BackendFuture<Hardware> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let hardware = hardware_client?.inspect_hardware().await?;
            emit_hardware_events(&mut callback, &hardware);
            Ok(hardware)
        })
    }

    fn resolve_model(
        &self,
        model: String,
        callback: Callback<HardwareEvent>,
    ) -> BackendFuture<ModelResolution> {
        // 只有外部目录选择才调用服务端模型解析；旧的本地替身模型继续复用本地硬件流程。
        self.local.resolve_model(model, callback)
    }

    fn resolve_catalog_model(
        &self,
        selection: CatalogSelection,
        mut callback: Callback<HardwareEvent>,
    ) -> BackendFuture<ModelResolution> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let result = hardware_client?.resolve_model(&selection).await?;
            emit_hardware_events(&mut callback, &result.hardware);
            Ok(result)
        })
    }

    fn initialize(
        &self,
        request: InitializationRequest,
        callback: Callback<PreparationEvent>,
    ) -> BackendFuture<PreparedModel> {
        if request.model.catalog_selection.is_some() {
            let hardware_client = self.hardware_client.clone();
            Box::pin(async move {
                let client = hardware_client.map_err(|error| ChatError {
                    kind: error.kind,
                    operation: Operation::Initialize(PreparationStage::Downloading),
                    reason: error.reason,
                })?;
                client.download_model(&request, callback).await
            })
        } else {
            self.local.initialize(request, callback)
        }
    }

    fn cancel_download_task(&self, task_id: String) -> BackendFuture<()> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let client = hardware_client.map_err(|error| ChatError {
                kind: error.kind,
                operation: Operation::Initialize(PreparationStage::Downloading),
                reason: error.reason,
            })?;
            client.cancel_download_task(&task_id).await
        })
    }
    fn deploy_model(&self, model_path: String) -> BackendFuture<()> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let client = hardware_client.map_err(|error| ChatError {
                kind: error.kind,
                operation: Operation::Initialize(PreparationStage::Deploying),
                reason: error.reason,
            })?;
            client.deploy_model(&model_path).await
        })
    }
    fn deploy_model_with_route(&self, model_path: String) -> BackendFuture<Option<String>> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let client = hardware_client.map_err(|error| ChatError {
                kind: error.kind,
                operation: Operation::Initialize(PreparationStage::Deploying),
                reason: error.reason,
            })?;
            client.deploy_model(&model_path).await?;
            let model_id = std::path::Path::new(&model_path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|stem| !stem.is_empty())
                .ok_or_else(|| ChatError {
                    kind: ErrorKind::InvalidParameter,
                    operation: Operation::Initialize(PreparationStage::Reporting),
                    reason: "模型路径没有有效的模型 ID".into(),
                })?;
            match client.poll_deployment_route_status(model_id).await {
                Ok(status) => Ok(Some(status)),
                Err(error) => {
                    tracing::warn!(%error, "deployment succeeded but Router status query failed");
                    Ok(None)
                }
            }
        })
    }
    fn deploy_catalog_model(
        &self,
        request: InitializationRequest,
        prepared: PreparedModel,
        mut task_created: Callback<String>,
    ) -> BackendFuture<PreparedModel> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let client = hardware_client.map_err(|error| ChatError {
                kind: error.kind,
                operation: Operation::Initialize(PreparationStage::Deploying),
                reason: error.reason,
            })?;
            let route_model_id = client
                .deploy_catalog_model(&request, &mut task_created)
                .await?;
            let inferred_model_id = std::path::Path::new(&prepared.local_path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|stem| !stem.is_empty())
                .ok_or_else(|| ChatError {
                    kind: ErrorKind::InvalidResult,
                    operation: Operation::Initialize(PreparationStage::Reporting),
                    reason: "下载结果没有可核对的模型标识".into(),
                })?;
            if inferred_model_id.trim().is_empty() {
                return Err(ChatError {
                    kind: ErrorKind::InvalidResult,
                    operation: Operation::Initialize(PreparationStage::Reporting),
                    reason: "下载结果没有可核对的模型标识".into(),
                });
            }
            let mut prepared = prepared;
            prepared.route_model_id = Some(route_model_id);
            Ok(prepared)
        })
    }

    fn restore_catalog_model(
        &self,
        preference: SavedModelPreference,
    ) -> BackendFuture<CatalogRestore> {
        let hardware_client = self.hardware_client.clone();
        Box::pin(async move {
            let client = hardware_client.map_err(|error| ChatError {
                kind: error.kind,
                operation: Operation::Status,
                reason: error.reason,
            })?;
            client.restore_catalog_model(&preference).await
        })
    }

    fn generate(
        &self,
        request: GenerationRequest,
        callback: Callback<GenerationEvent>,
    ) -> BackendFuture<Option<InferenceMetrics>> {
        if request.prepared.model.catalog_selection.is_none() {
            return self.local.generate(request, callback);
        }
        let hardware_client = self.hardware_client.clone();
        let api_token = self.api_token.clone();
        Box::pin(async move {
            let client = hardware_client.map_err(|error| ChatError {
                kind: error.kind,
                operation: Operation::Generate,
                reason: error.reason,
            })?;
            let token = api_token.ok_or_else(|| {
                error(
                    ErrorKind::NotConnected,
                    Operation::Generate,
                    "未配置 BurnCloud 数据面 Token，请设置 BURNCLOUD_API_TOKEN",
                )
            })?;
            generate_via_router(&client, request, &token, callback).await
        })
    }
}

fn api_token_from_environment() -> Option<String> {
    if let Some(value) = std::env::var("BURNCLOUD_API_TOKEN")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        return Some(value);
    }

    let configured = std::env::var("BURNCLOUD_SERVER_URL").ok();
    let local_server = match configured.as_deref() {
        None => true,
        Some(value) => reqwest::Url::parse(value)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .is_some_and(|host| matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1")),
    };
    local_server.then(|| "sk-burncloud-demo".to_string())
}
fn emit_hardware_events(callback: &mut Callback<HardwareEvent>, hardware: &Hardware) {
    for event in [
        HardwareEvent::Cpu(hardware.cpu.clone().unwrap_or_default()),
        HardwareEvent::Gpus(hardware.gpus.clone().unwrap_or_default()),
        HardwareEvent::Memory(hardware.ram_bytes),
        HardwareEvent::Disk(hardware.disk_bytes),
    ] {
        callback(event);
    }
}

impl ChatBackend for LocalBackend {
    fn search(&self, keyword: String) -> BackendFuture<Vec<ChatModel>> {
        Box::pin(async move {
            let query = keyword.trim().to_lowercase();
            Ok(catalog()
                .into_iter()
                .filter(|model| {
                    [&model.id, &model.name, &model.description]
                        .into_iter()
                        .any(|value| value.to_lowercase().contains(&query))
                })
                .collect())
        })
    }
    fn model_status(&self, model_id: String) -> BackendFuture<Vec<PreparedModel>> {
        Box::pin(async move {
            if model_id.trim().is_empty() {
                return Err(error(
                    ErrorKind::InvalidParameter,
                    Operation::Status,
                    "模型 ID 不能为空",
                ));
            }
            let model = catalog()
                .into_iter()
                .find(|model| model.id == model_id)
                .ok_or_else(|| error(ErrorKind::NotFound, Operation::Status, "未找到模型"))?;
            if model.id != "llama3.2:1b" {
                return Ok(Vec::new());
            }
            let variant = model.variants[0].clone();
            Ok(vec![PreparedModel {
                route_model_id: None,
                local_path: example_path(current_platform(), &model.id, &variant.id),
                model,
                variant,
                actual_sha256: LOCAL_DIGEST.into(),
            }])
        })
    }
    fn detect_hardware(&self, mut callback: Callback<HardwareEvent>) -> BackendFuture<Hardware> {
        Box::pin(async move {
            let result = hardware(current_platform());
            for event in [
                HardwareEvent::Cpu(result.cpu.clone().unwrap_or_default()),
                HardwareEvent::Gpus(result.gpus.clone().unwrap_or_default()),
                HardwareEvent::Memory(result.ram_bytes),
                HardwareEvent::Disk(result.disk_bytes),
            ] {
                pause().await;
                callback(event);
            }
            Ok(result)
        })
    }
    fn initialize(
        &self,
        request: InitializationRequest,
        mut callback: Callback<PreparationEvent>,
    ) -> BackendFuture<PreparedModel> {
        Box::pin(async move {
            let operation = Operation::Initialize(PreparationStage::Downloading);
            if request.run_id == 0
                || request.model.id.trim().is_empty()
                || !request.model.variants.contains(&request.variant)
                || !valid_digest(&request.variant.expected_sha256)
            {
                return Err(error(
                    ErrorKind::InvalidParameter,
                    operation,
                    "初始化快照或摘要无效",
                ));
            }
            let known = catalog()
                .into_iter()
                .find(|model| model.id == request.model.id);
            if known.as_ref() != Some(&request.model) {
                return Err(error(
                    ErrorKind::NotConnected,
                    operation,
                    "尚未接入该工件来源或运行后端",
                ));
            }
            if !request.variant.fits(&hardware(current_platform())) {
                return Err(error(
                    ErrorKind::InsufficientResources,
                    operation,
                    "硬件资源不足",
                ));
            }
            let total = request.variant.disk_bytes;
            for step in 1..=5 {
                pause().await;
                callback(PreparationEvent::DownloadProgress {
                    completed: total / 5 * step + if step == 5 { total % 5 } else { 0 },
                    total: Some(total),
                });
            }
            callback(PreparationEvent::Downloaded);
            let result = PreparedModel {
                route_model_id: None,
                local_path: example_path(
                    current_platform(),
                    &request.model.id,
                    &request.variant.id,
                ),
                actual_sha256: request.variant.expected_sha256.clone(),
                model: request.model,
                variant: request.variant,
            };
            for event in [
                PreparationEvent::Verified {
                    expected: result.variant.expected_sha256.clone(),
                    actual: result.actual_sha256.clone(),
                    path: result.local_path.clone(),
                },
                PreparationEvent::PackageLoaded,
                PreparationEvent::Deployed,
                PreparationEvent::Healthy,
                PreparationEvent::Reported,
            ] {
                pause().await;
                callback(event);
            }
            Ok(result)
        })
    }
    fn generate(
        &self,
        request: GenerationRequest,
        mut callback: Callback<GenerationEvent>,
    ) -> BackendFuture<Option<InferenceMetrics>> {
        Box::pin(async move {
            if !request.prepared.is_valid()
                || !request.messages.last().is_some_and(|message| {
                    message.role == MessageRole::User && !message.content.trim().is_empty()
                })
                || request
                    .messages
                    .iter()
                    .any(|message| message.role == MessageRole::System)
            {
                return Err(error(
                    ErrorKind::InvalidParameter,
                    Operation::Generate,
                    "缺少就绪版本或会话消息",
                ));
            }
            if !catalog().iter().any(|model| {
                model.id == request.prepared.model.id
                    && model.variants.contains(&request.prepared.variant)
            }) {
                return Err(error(
                    ErrorKind::NotConnected,
                    Operation::Generate,
                    "尚未接入该模型版本的推理后端",
                ));
            }
            callback(GenerationEvent::Thinking("正在组织回复内容。".into()));
            for segment in SIMULATED_REPLY_SEGMENTS {
                pause().await;
                callback(GenerationEvent::Content(segment.into()));
            }
            Ok(Some(InferenceMetrics {
                tokens_per_second: 128.4,
                ttft_ms: 41,
                node: "本地节点".into(),
                cost_usd: 0.00014,
                prompt_tokens: 42,
                completion_tokens: 184,
            }))
        })
    }
}

pub(super) const SIMULATED_REPLY_SEGMENTS: [&str; 4] = [
    "你可以在输入框旁搜索并选择模型。",
    "

模型初始化包含硬件检测、量化版本选择、下载、校验和部署。",
    "

初始化完成后可继续对话；如果中途失败，原消息会保留在输入框中。",
    "

本次客户端会话内会保留模型就绪状态，重新启动后会重置。",
];

#[cfg(test)]
#[path = "local_backend_tests.rs"]
mod tests;
