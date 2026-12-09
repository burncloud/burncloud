//! 主服务模型选择、模型解析和下载 HTTP 边界。

use super::{
    model::{
        valid_digest, ChatError, ChatModel, ErrorKind, Gpu, Hardware, InitializationRequest,
        ModelResolution, ModelVariant, Operation, Platform, PreparationEvent, PreparationStage,
        PreparedModel,
    },
    preference::SavedModelPreference,
};
use reqwest::{Client, Url};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::Duration;

const PRESET_CATALOG_COUNT: usize = 388;

/// 模块内部 HTTP 客户端；生产请求主服务，测试可注入本地响应。
#[derive(Clone)]
pub(super) struct CatalogClient {
    client: Client,
    download_client: Client,
    inference_client: Client,
    base: Url,
}

/// 每行均为累计快照，最后一行必须携带完成类型。
#[derive(Clone, Debug, Deserialize)]
pub(super) struct CatalogPage<T> {
    pub(super) items: Vec<T>,
    #[serde(rename = "type")]
    kind: Option<String>,
    pub(super) done: bool,
}

/// 预置项和搜索结果均直接绑定资源，不再二次解析仓库。
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct CatalogModel {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) preset: bool,
    pub(super) model: String,
    pub(super) source: String,
    pub(super) revision: String,
    #[serde(default)]
    pub(super) resource_url: Option<String>,
    #[serde(default)]
    pub(super) hardware: Option<HardwareRequirements>,
    #[serde(default)]
    pub(super) identity_status: Option<IdentityStatus>,
}

/// 服务端预置项身份校验状态。
///
/// # Examples
/// 已核实项反序列化为 `IdentityStatus::Verified`。
///
/// # Notes
/// 待校验身份只允许查看，不得进入下载选择。
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum IdentityStatus {
    /// 仓库身份已核对。
    Verified,
    /// 仓库身份待人工核对，不允许下载。
    PendingValidation,
}

/// 目录接口中的六项硬件配置，保留来源表格的数值及单位。
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct HardwareRequirements {
    pub(super) vram_min: String,
    pub(super) ram_min: String,
    pub(super) disk_min: String,
    pub(super) vram_recommended: String,
    pub(super) ram_recommended: String,
    pub(super) disk_recommended: String,
}

/// 已确认的仓库快照；页面地址不是可部署的模型文件。
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct CatalogVersion {
    pub(super) name: String,
    pub(super) model: String,
    pub(super) revision: String,
    pub(super) source: String,
    pub(super) resource_url: String,
    #[serde(default)]
    pub(super) variants: Vec<ModelVariant>,
    #[serde(skip)]
    pub(super) verified_variants: Vec<VerifiedVariant>,
}

/// 目录查验通过的单个文件；不得把模型级路径交给另一个候选版本部署。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct VerifiedVariant {
    id: String,
    uri: String,
    sha256: String,
    path: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ResolveEnvelope {
    success: bool,
    data: Option<ResolveData>,
    error: Option<RemoteHardwareError>,
}

#[derive(Clone, Debug, Deserialize)]
struct ResolveData {
    status: String,
    model: String,
    hardware: RemoteHardwareSnapshot,
    candidates: Vec<RemoteModelCandidate>,
    reason: Option<RemoteResolveReason>,
}

#[derive(Clone, Debug, Deserialize)]
struct RemoteModelCandidate {
    model_name: String,
    variant_id: String,
    quantization: String,
    min_ram_bytes: u64,
    min_vram_bytes: u64,
    disk_size_bytes: u64,
    runtime: String,
    artifact_uri: String,
    checksum: String,
}

#[derive(Clone, Debug, Deserialize)]
struct RemoteResolveReason {
    code: String,
    message: String,
}

#[derive(Clone, Debug, Deserialize)]
struct HardwareEnvelope {
    success: bool,
    data: Option<RemoteHardwareSnapshot>,
    error: Option<RemoteHardwareError>,
}

#[derive(Clone, Debug, Deserialize)]
struct RemoteHardwareSnapshot {
    platform: String,
    #[serde(rename = "arch")]
    _arch: String,
    cpu: String,
    memory_bytes: u64,
    disk_available_bytes: u64,
    accelerators: Vec<RemoteAccelerator>,
}

#[derive(Clone, Debug, Deserialize)]
struct RemoteAccelerator {
    kind: String,
    name: String,
    memory_bytes: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct RemoteHardwareError {
    code: String,
    message: String,
}

#[derive(Debug, Serialize)]
struct DownloadModelRequest {
    model: String,
    source: String,
    revision: String,
    variant_id: String,
    artifact_uri: String,
    checksum: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct DownloadTaskData {
    task_id: String,
    status: String,
    model: String,
    source: String,
    revision: String,
    variant_id: String,
    completed_bytes: u64,
    total_bytes: Option<u64>,
    download_speed: u64,
    error: Option<RemoteHardwareError>,
    local_path: Option<String>,
    actual_sha256: Option<String>,
}

#[derive(Debug, Serialize)]
struct DeployRequest<'a> {
    model_path: &'a str,
}

#[derive(Serialize)]
struct ContextBudgetRequest<'a, T> {
    messages: &'a [T],
}

#[derive(Deserialize)]
struct ContextBudgetResponse {
    n_ctx: u64,
    input_tokens: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ContextBudget {
    pub(super) n_ctx: usize,
    pub(super) input_tokens: usize,
}

#[derive(Debug, Serialize)]
struct AutoDeployRequest<'a> {
    model: &'a str,
    source: &'a str,
    revision: &'a str,
    variant_id: &'a str,
    checksum: &'a str,
    backend: &'static str,
}

#[derive(Debug, Deserialize)]
struct AutoDeployEnvelope {
    success: bool,
    data: Option<AutoDeployData>,
    error: Option<RemoteHardwareError>,
    #[serde(default)]
    _reused: bool,
}

#[derive(Debug, Deserialize)]
struct AutoDeployData {
    task_id: String,
    status: String,
    model: String,
    source: String,
    revision: String,
    variant_id: String,
    checksum: String,
    ready_to_chat: bool,
    #[serde(default)]
    model_download: Option<AutoDeployProgress>,
    deployment: Option<AutoDeployDeployment>,
    error: Option<RemoteHardwareError>,
}

#[derive(Debug, Deserialize)]
struct AutoDeployProgress {
    actual_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AutoDeployDeployment {
    model_id: String,
    process_ready: bool,
    route_status: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum DeploymentRestore {
    Ready {
        route_model_id: String,
        actual_sha256: String,
        local_path: String,
    },
    NotTracked,
    RetryRequired,
    Cancelled,
    Hold(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct CatalogRestore {
    pub(super) selection: CatalogSelection,
    pub(super) deployment: DeploymentRestore,
}

#[allow(
    clippy::disallowed_types,
    reason = "部署协议不约束事件内容，需要原样持有"
)]
type DeployEvent = serde_json::Value;

#[derive(Debug, Deserialize)]
struct DeployCapacity {
    total_slots: u32,
    free_slots: u32,
    observed_at_unix_ms: u64,
}

#[derive(Debug, Deserialize)]
struct DeploySnapshot {
    model_id: String,
    status: String,
    #[serde(default)]
    route_status: Option<String>,
    #[serde(default)]
    route_attachment_id: Option<i32>,
    #[serde(default)]
    capacity: Option<DeployCapacity>,
    #[serde(rename = "stage", deserialize_with = "required_option")]
    _stage: Option<String>,
    #[serde(rename = "state", deserialize_with = "required_option")]
    _state: Option<String>,
    #[serde(rename = "endpoint", deserialize_with = "required_option")]
    _endpoint: Option<String>,
    #[serde(rename = "pid", deserialize_with = "required_option")]
    _pid: Option<u32>,
    #[serde(
        rename = "last_heartbeat_unix_ms",
        deserialize_with = "required_option"
    )]
    _last_heartbeat_unix_ms: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    error: Option<String>,
    #[serde(rename = "events")]
    _events: Vec<DeployEvent>,
}

#[derive(Debug, Deserialize)]
struct DeployError {
    error: String,
}

fn required_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

const DOWNLOAD_POLL_INTERVAL: Duration = Duration::from_millis(200);

// 容量探测可能在首次 Ready 之后才完成；客户端只做有限的展示状态收敛，不能阻塞
// Node 部署本身，也不能因为查询失败撤销已经提交的部署。
#[allow(dead_code, reason = "旧路由状态兼容测试仍覆盖有限收敛逻辑")]
const ROUTE_STATUS_POLL_INTERVAL: Duration = Duration::from_millis(200);
#[allow(dead_code, reason = "旧路由状态兼容测试仍覆盖有限收敛逻辑")]
const ROUTE_STATUS_POLL_ATTEMPTS: usize = 20;

#[derive(Debug, Deserialize)]
struct DownloadTaskEnvelope {
    success: bool,
    data: Option<DownloadTaskData>,
    error: Option<RemoteHardwareError>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct CatalogSelection {
    pub(super) name: String,
    pub(super) preset: Option<String>,
    pub(super) version: CatalogVersion,
}
impl CatalogSelection {
    /// 来源、仓库和修订号共同决定身份。
    ///
    /// # Examples
    /// 同一仓库的 `main` 与 `master` 是不同选择。
    ///
    /// # Notes
    /// 长度前缀避免分隔符歧义，不使用展示名称作为运行标识。
    pub(super) fn id(&self) -> String {
        let v = &self.version;
        format!(
            "catalog:{}:{}:{}:{}:{}",
            v.source,
            v.model.len(),
            v.model,
            v.revision.len(),
            v.revision
        )
    }
}

/// 目录状态不能替代本客户端经过校验的运行凭据。
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum VersionStatus {
    Available,
    Preparing,
    Developing,
    Downloadable,
}

/// 模型目录对应的本地工件状态。
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum ArtifactStatus {
    #[default]
    NotDownloaded,
    Downloading,
    Verifying,
    Downloaded,
    Failed,
}

#[derive(Clone, Debug, Deserialize)]
struct CatalogStatusVariant {
    #[serde(flatten)]
    variant: ModelVariant,
    #[serde(default)]
    artifact_status: ArtifactStatus,
    #[serde(default)]
    downloaded: bool,
    local_path: Option<String>,
    actual_sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct CatalogStatusResponse {
    status: VersionStatus,
    model: String,
    source: String,
    revision: String,
    resource_url: String,
    downloadable: bool,
    unavailable_reason: Option<UnavailableReason>,
    identity_status: Option<IdentityStatus>,
    #[serde(default)]
    variants: Vec<CatalogStatusVariant>,
    #[serde(default)]
    artifact_status: ArtifactStatus,
    #[serde(default)]
    downloaded: bool,
    local_path: Option<String>,
    actual_sha256: Option<String>,
}

/// 一次模型目录状态检查的远程资源和本地工件快照。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CatalogInspection {
    pub(super) version: CatalogVersion,
    pub(super) remote_status: VersionStatus,
    pub(super) downloadable: bool,
    pub(super) unavailable_reason: Option<UnavailableReason>,
    pub(super) identity_status: Option<IdentityStatus>,
    pub(super) artifact_status: ArtifactStatus,
    pub(super) downloaded: bool,
    pub(super) local_path: Option<String>,
    pub(super) actual_sha256: Option<String>,
}

/// 状态接口解释工件暂不可用的原因。
///
/// # Examples
/// 没有 GGUF 时返回 `no_gguf_artifact` 及可读说明。
///
/// # Notes
/// 可下载响应必须省略该原因；不可下载响应必须提供非空原因。
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct UnavailableReason {
    pub(super) code: String,
    pub(super) message: String,
}

fn valid_deployment_task_id(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
        && value
            .bytes()
            .any(|byte| byte.is_ascii_hexdigit() && byte != b'0')
}

fn checksum_matches(actual: &str, expected: &str) -> bool {
    let actual = actual.strip_prefix("sha256:").unwrap_or(actual);
    let expected = expected.strip_prefix("sha256:").unwrap_or(expected);
    actual.len() == 64
        && expected.len() == 64
        && actual.bytes().all(|byte| byte.is_ascii_hexdigit())
        && expected.bytes().all(|byte| byte.is_ascii_hexdigit())
        && actual.eq_ignore_ascii_case(expected)
}

fn validate_deployment_identity(
    data: &AutoDeployData,
    request: &InitializationRequest,
) -> Result<(), ChatError> {
    let selection = request.model.catalog_selection.as_ref().ok_or_else(|| {
        failure(
            ErrorKind::InvalidParameter,
            Operation::Status,
            "目录部署缺少仓库选择".into(),
        )
    })?;
    if data.model != selection.version.model
        || data.source != selection.version.source
        || data.revision != selection.version.revision
        || data.variant_id != request.variant.id
        || !data
            .checksum
            .eq_ignore_ascii_case(&request.variant.expected_sha256)
    {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Status,
            "部署任务身份与保存的模型制品不匹配".into(),
        ));
    }
    Ok(())
}

impl CatalogClient {
    pub(super) fn inference_http_client(&self) -> &Client {
        &self.inference_client
    }

    pub(super) fn router_url(&self) -> Result<Url, ChatError> {
        self.base.join("/").map_err(|error| {
            failure(
                ErrorKind::InvalidParameter,
                Operation::Generate,
                format!("主服务地址无效：{error}"),
            )
        })
    }

    pub(super) async fn context_budget<T: Serialize>(
        &self,
        model_id: &str,
        messages: &[T],
    ) -> Result<ContextBudget, ChatError> {
        if model_id.trim().is_empty() || messages.is_empty() {
            return Err(context_budget_error());
        }
        let mut url = self
            .base
            .join("/console/api/node/deployments/")
            .map_err(|_| context_budget_error())?;
        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| context_budget_error())?;
            segments
                .pop_if_empty()
                .push(model_id)
                .push("context-budget");
        }
        let response = self
            .client
            .post(url)
            .json(&ContextBudgetRequest { messages })
            .send()
            .await
            .map_err(|_| context_budget_error())?;
        if !response.status().is_success() {
            return Err(context_budget_error());
        }
        let response = response
            .json::<ContextBudgetResponse>()
            .await
            .map_err(|_| context_budget_error())?;
        let n_ctx = usize::try_from(response.n_ctx).map_err(|_| context_budget_error())?;
        let input_tokens =
            usize::try_from(response.input_tokens).map_err(|_| context_budget_error())?;
        if n_ctx == 0 || input_tokens == 0 {
            return Err(context_budget_error());
        }
        Ok(ContextBudget {
            n_ctx,
            input_tokens,
        })
    }

    /// 请求统一主服务，默认跟随 HOST/PORT，可用 BURNCLOUD_SERVER_URL 指向远程主服务。
    ///
    /// # Examples
    /// `BURNCLOUD_SERVER_URL=http://127.0.0.1:3000`。
    ///
    /// # Notes
    /// LiveView 请求发生在 Rust 服务端，桌面请求发生在本机；不管理额外进程。
    pub(super) fn from_env() -> Result<Self, ChatError> {
        let read = |name| match std::env::var(name) {
            Ok(value) => Ok(Some(value)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(error) => Err(failure(
                ErrorKind::InvalidParameter,
                Operation::Search,
                error.to_string(),
            )),
        };
        let base = match read("BURNCLOUD_SERVER_URL")? {
            Some(value) => value,
            None => {
                let host = read("HOST")?.unwrap_or_else(|| "127.0.0.1".into());
                // 主程序对无效 PORT 使用默认端口，这里保持相同规则，避免空端口变成 HTTP 80。
                let port = read("PORT")?
                    .unwrap_or_else(|| burncloud_common::constants::DEFAULT_PORT.to_string())
                    .parse::<u16>()
                    .unwrap_or(burncloud_common::constants::DEFAULT_PORT);
                server_base(&host, port)
            }
        };
        Self::with_timeouts(&base, Duration::from_secs(45), Duration::from_secs(10 * 60))
    }

    /// 构造目录客户端，拒绝非 HTTP 地址、带认证信息的地址和零超时。
    ///
    /// # Examples
    /// 测试可以注入本机随机端口和短超时。
    ///
    /// # Notes
    /// 错误配置明确返回错误，不退回旧版独立服务。
    #[allow(
        dead_code,
        reason = "测试注入短超时客户端；生产环境从 from_env 使用专用下载超时"
    )]
    pub(super) fn new(base: &str, timeout: Duration) -> Result<Self, ChatError> {
        Self::with_timeouts(base, timeout, timeout)
    }

    fn with_timeouts(
        base: &str,
        timeout: Duration,
        download_timeout: Duration,
    ) -> Result<Self, ChatError> {
        let base = Url::parse(base).map_err(|error| {
            failure(
                ErrorKind::InvalidParameter,
                Operation::Search,
                error.to_string(),
            )
        })?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || timeout.is_zero()
            || download_timeout.is_zero()
        {
            return Err(failure(
                ErrorKind::InvalidParameter,
                Operation::Search,
                "主服务地址或超时配置无效".into(),
            ));
        }
        let client = Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|error| transport(error, Operation::Search))?;
        let download_client = Client::builder()
            .timeout(download_timeout)
            // 部署请求可能已产生副作用，不能由传输层重发；下载请求共用该策略。
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt
                    .previous()
                    .first()
                    .is_some_and(|url| url.path() == "/console/api/node/deployments")
                {
                    attempt.stop()
                } else {
                    reqwest::redirect::Policy::limited(10).redirect(attempt)
                }
            }))
            .build()
            .map_err(|error| {
                transport(error, Operation::Initialize(PreparationStage::Downloading))
            })?;
        // 推理流只依赖连接和逐段空闲超时；不能继承目录请求的总时限。
        #[cfg(not(target_arch = "wasm32"))]
        let inference_builder = Client::builder().connect_timeout(Duration::from_secs(10));
        #[cfg(target_arch = "wasm32")]
        let inference_builder = Client::builder();
        let inference_client = inference_builder
            .build()
            .map_err(|error| transport(error, Operation::Generate))?;
        Ok(Self {
            client,
            download_client,
            inference_client,
            base: base.clone(),
        })
    }

    /// 空查询加载预置，非空查询逐行发布累计搜索快照。
    ///
    /// # Examples
    /// 查询 `qwen` 时，先到达的站点结果无需等待其他站点。
    ///
    /// # Notes
    /// EOF 不能代替最终完成行；异常及截断响应明确报错。
    pub(super) async fn models(
        &self,
        query: &str,
        mut publish: impl FnMut(CatalogPage<CatalogModel>),
    ) -> Result<(), ChatError> {
        let query = query.trim();
        if query.is_empty() {
            let items: Vec<CatalogModel> = self
                .get("/api/models/presets", &[], Operation::Search)
                .await?;
            if items.len() != PRESET_CATALOG_COUNT {
                return Err(invalid_search("预置目录条目数量不是 388 项"));
            }
            for (index, model) in items.iter().enumerate() {
                model.validate()?;
                if !model.preset
                    || items[..index]
                        .iter()
                        .any(|previous| previous.id == model.id)
                {
                    return Err(invalid_search("预置目录包含非预置条目或重复标识"));
                }
            }
            publish(CatalogPage {
                items,
                kind: Some("models".into()),
                done: true,
            });
            return Ok(());
        }
        let mut response = self
            .request(
                "/api/models/search",
                &[("q", query.to_string())],
                Operation::Search,
            )
            .await?;
        let mut pending = Vec::new();
        let mut done = false;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| transport(error, Operation::Search))?
        {
            pending.extend_from_slice(&chunk);
            while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                let bytes: Vec<_> = pending.drain(..=end).collect();
                if bytes.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                if done {
                    return Err(invalid_search("完成行后仍包含搜索结果"));
                }
                let snapshot = parse_snapshot(&bytes)?;
                done = snapshot.done;
                publish(snapshot);
            }
        }
        if pending.iter().any(|byte| !byte.is_ascii_whitespace()) {
            if done {
                return Err(invalid_search("完成行后仍包含搜索结果"));
            }
            let snapshot = parse_snapshot(&pending)?;
            done = snapshot.done;
            publish(snapshot);
        }
        if !done {
            return Err(invalid_search("模型搜索响应被截断，缺少完成行"));
        }
        Ok(())
    }

    /// 一次状态查询返回资源与状态，预置项只发送其绑定标识。
    ///
    /// # Examples
    /// `preset=qwen3-8b` 不触发客户端搜索或资源页面探测。
    ///
    /// # Notes
    /// 响应资源必须与选中项一致；下载状态仍不代表存在可部署工件。
    pub(super) async fn inspect(
        &self,
        model: &CatalogModel,
    ) -> Result<CatalogInspection, ChatError> {
        model.validate()?;
        let params = if model.preset {
            vec![("preset", model.id.clone())]
        } else {
            vec![
                ("model", model.model.clone()),
                ("source", model.source.clone()),
                ("revision", model.revision.clone()),
            ]
        };
        let mut result: CatalogStatusResponse = self
            .get("/api/models/status", &params, Operation::Status)
            .await?;
        let (variants, verified_variants) = inspect_status_variants(
            std::mem::take(&mut result.variants),
            &result.model,
            &result.source,
            &result.revision,
        )?;
        validate_catalog_status(model, &result, &variants, &verified_variants)?;
        let version = CatalogVersion {
            name: model.name.clone(),
            model: result.model,
            source: result.source,
            revision: result.revision,
            resource_url: result.resource_url,
            variants,
            verified_variants,
        };
        version.validate()?;
        Ok(CatalogInspection {
            version,
            remote_status: result.status,
            downloadable: result.downloadable,
            unavailable_reason: result.unavailable_reason,
            identity_status: result.identity_status,
            artifact_status: result.artifact_status,
            downloaded: result.downloaded,
            local_path: result.local_path,
            actual_sha256: result.actual_sha256,
        })
    }

    /// 在一次主服务请求中获取硬件快照和全部兼容 Variant。
    pub(super) async fn resolve_model(
        &self,
        selection: &CatalogSelection,
    ) -> Result<ModelResolution, ChatError> {
        selection.version.validate()?;
        if selection
            .preset
            .as_deref()
            .is_some_and(|preset_id| !valid_preset_id(preset_id))
        {
            return Err(failure(
                ErrorKind::InvalidParameter,
                Operation::Resolve,
                "预置模型标识无效".into(),
            ));
        }
        let url = self
            .base
            .join("/api/node/models/resolve")
            .map_err(|error| {
                failure(
                    ErrorKind::InvalidParameter,
                    Operation::Resolve,
                    error.to_string(),
                )
            })?;
        let response = self
            .client
            .post(url)
            .header("Accept", "application/json")
            .json(&ResolveModelRequest {
                model: selection.version.model.clone(),
                source: selection.version.source.clone(),
                revision: selection.version.revision.clone(),
                preset_id: selection.preset.clone(),
            })
            .send()
            .await
            .map_err(|error| transport(error, Operation::Resolve))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| transport(error, Operation::Resolve))?;
        decode_model_resolution_response(status, &body, selection)
    }

    /// 获取主服务 Node 的一次性硬件快照。
    pub(super) async fn inspect_hardware(&self) -> Result<Hardware, ChatError> {
        let response = self
            .request_raw("/api/node/hardware", &[], Operation::Hardware)
            .await?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| transport(error, Operation::Hardware))?;
        let response: HardwareEnvelope = serde_json::from_slice(&body).map_err(|error| {
            failure(
                ErrorKind::InvalidResult,
                Operation::Hardware,
                format!("硬件接口响应格式无效：{error}"),
            )
        })?;
        if !status.is_success() || !response.success {
            let error = response.error.ok_or_else(|| {
                failure(
                    ErrorKind::InvalidResult,
                    Operation::Hardware,
                    "硬件接口失败响应缺少错误信息".into(),
                )
            })?;
            return Err(failure(
                ErrorKind::ExecutionFailed,
                Operation::Hardware,
                format!("{}: {}", error.code, error.message),
            ));
        }

        let snapshot = response.data.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                Operation::Hardware,
                "硬件接口成功响应缺少数据".into(),
            )
        })?;
        snapshot.into_hardware()
    }

    /// 提交并轮询目录模型的异步部署任务。
    ///
    /// # Examples
    ///
    /// 该调用只提交目录身份和摘要，不把本地路径或数据面令牌交给服务端。
    ///
    /// # Notes
    ///
    /// 任务必须返回 `ready_to_chat=true` 和服务端生成的 `model_id`；失败不会回退到
    /// 旧的手动部署接口。
    #[allow(
        clippy::too_many_lines,
        reason = "异步部署轮询必须在同一边界保持任务状态机与响应校验顺序"
    )]
    pub(super) async fn deploy_catalog_model(
        &self,
        request: &InitializationRequest,
        mut task_created: impl FnMut(String),
    ) -> Result<String, ChatError> {
        let selection = request.model.catalog_selection.as_ref().ok_or_else(|| {
            failure(
                ErrorKind::InvalidParameter,
                Operation::Initialize(PreparationStage::Deploying),
                "目录部署缺少仓库选择".into(),
            )
        })?;
        let operation = Operation::Initialize(PreparationStage::Deploying);
        let url = self
            .base
            .join("/api/node/models/deployments")
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        let response = self
            .download_client
            .post(url)
            .header("Accept", "application/json")
            .json(&AutoDeployRequest {
                model: &selection.version.model,
                source: &selection.version.source,
                revision: &selection.version.revision,
                variant_id: &request.variant.id,
                checksum: &request.variant.expected_sha256,
                backend: "auto",
            })
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| transport(error, operation))?;
        let envelope: AutoDeployEnvelope = serde_json::from_slice(&body).map_err(|error| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                format!("异步部署响应格式无效：{error}"),
            )
        })?;
        if !status.is_success() || !envelope.success {
            let reason = envelope
                .error
                .map(|error| error.message)
                .unwrap_or_else(|| format!("异步部署接口返回 HTTP {status}"));
            return Err(failure(ErrorKind::ExecutionFailed, operation, reason));
        }
        let mut data = envelope.data.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                "异步部署成功响应缺少任务数据".into(),
            )
        })?;
        if !valid_deployment_task_id(&data.task_id) {
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "异步部署响应缺少有效任务 ID".into(),
            ));
        }
        validate_deployment_identity(&data, request)?;
        task_created(data.task_id.clone());
        loop {
            if data.status == "succeeded" {
                let actual_sha256 = data
                    .model_download
                    .as_ref()
                    .and_then(|progress| progress.actual_sha256.as_deref());
                if !data.ready_to_chat
                    || actual_sha256.is_none_or(|actual| {
                        !checksum_matches(actual, &request.variant.expected_sha256)
                    })
                    || data.deployment.as_ref().is_none_or(|deployment| {
                        !deployment.process_ready
                            || deployment.route_status.as_deref() != Some("routable")
                    })
                {
                    return Err(failure(
                        ErrorKind::ExecutionFailed,
                        Operation::Initialize(PreparationStage::HealthChecking),
                        "部署任务已结束但模型当前不可对话或工件摘要不匹配".into(),
                    ));
                }
                return data
                    .deployment
                    .map(|deployment| deployment.model_id)
                    .filter(|model_id| !model_id.trim().is_empty())
                    .ok_or_else(|| {
                        failure(
                            ErrorKind::InvalidResult,
                            Operation::Initialize(PreparationStage::Reporting),
                            "部署成功响应缺少真实路由模型 ID".into(),
                        )
                    });
            }
            if matches!(data.status.as_str(), "failed" | "cancelled" | "interrupted") {
                let reason = data
                    .error
                    .map(|error| error.message)
                    .unwrap_or_else(|| format!("异步部署任务状态为 {}", data.status));
                return Err(failure(ErrorKind::ExecutionFailed, operation, reason));
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            data = self.get_deployment_task(&data.task_id).await?;
            validate_deployment_identity(&data, request)?;
        }
    }

    /// 重新核对已保存的目录身份和部署任务，不使用偏好中的运行凭据。
    #[allow(
        clippy::too_many_lines,
        reason = "启动恢复需要在同一边界核对目录、任务身份与实时进程状态"
    )]
    pub(super) async fn restore_catalog_model(
        &self,
        preference: &SavedModelPreference,
    ) -> Result<CatalogRestore, ChatError> {
        if !preference.is_valid() {
            return Err(failure(
                ErrorKind::InvalidParameter,
                Operation::Status,
                "本机模型偏好无效".into(),
            ));
        }
        let preset = preference.preset_id.is_some();
        let catalog_model = CatalogModel {
            id: preference.preset_id.clone().unwrap_or_else(|| {
                preference
                    .model
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_ascii_lowercase()
            }),
            name: preference.name.clone(),
            preset,
            model: preference.model.clone(),
            source: preference.source.clone(),
            revision: preference.revision.clone(),
            resource_url: None,
            hardware: preset.then(|| HardwareRequirements {
                vram_min: "1G".into(),
                ram_min: "1G".into(),
                disk_min: "1G".into(),
                vram_recommended: "1G".into(),
                ram_recommended: "1G".into(),
                disk_recommended: "1G".into(),
            }),
            identity_status: preset.then_some(IdentityStatus::Verified),
        };
        let inspection = self.inspect(&catalog_model).await?;
        let has_saved_variant = preference.variant_id.is_some() && preference.checksum.is_some();
        let exact_variant = has_saved_variant
            .then(|| {
                inspection
                    .version
                    .variants
                    .iter()
                    .find(|current| preference.matches_variant(current))
            })
            .flatten()
            .cloned();
        let selection = CatalogSelection {
            name: preference.name.clone(),
            preset: preference.preset_id.clone(),
            version: inspection.version,
        };
        let Some(variant) = exact_variant else {
            return Ok(CatalogRestore {
                selection,
                deployment: if has_saved_variant {
                    DeploymentRestore::Hold(
                        "模型目录中的 Variant 或 SHA-256 已变化，请重新选择模型。".into(),
                    )
                } else {
                    DeploymentRestore::NotTracked
                },
            });
        };
        if preference.user_cancelled {
            return Ok(CatalogRestore {
                selection,
                deployment: DeploymentRestore::Cancelled,
            });
        }
        let Some(task_id) = preference.deployment_task_id.as_deref() else {
            return Ok(CatalogRestore {
                selection,
                deployment: DeploymentRestore::NotTracked,
            });
        };
        let mut data = match self.get_deployment_task(task_id).await {
            Ok(data) => data,
            Err(error) if error.kind == ErrorKind::NotFound => {
                return Ok(CatalogRestore {
                    selection,
                    deployment: DeploymentRestore::RetryRequired,
                });
            }
            Err(error) => return Err(error),
        };
        let request = InitializationRequest {
            run_id: 0,
            model: ChatModel {
                id: selection.id(),
                name: selection.name.clone(),
                description: format!("{} · {}", selection.version.model, selection.version.source),
                updated_at: None,
                variants: selection.version.variants.clone(),
                catalog_selection: Some(selection.clone()),
            },
            variant: variant.clone(),
        };
        validate_deployment_identity(&data, &request)?;
        for _ in 0..60 {
            if !matches!(data.status.as_str(), "queued" | "running") {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            data = match self.get_deployment_task(task_id).await {
                Ok(data) => data,
                Err(error) if error.kind == ErrorKind::NotFound => {
                    return Ok(CatalogRestore {
                        selection,
                        deployment: DeploymentRestore::RetryRequired,
                    });
                }
                Err(error) => return Err(error),
            };
            validate_deployment_identity(&data, &request)?;
        }
        let deployment = match data.status.as_str() {
            "queued" | "running" => DeploymentRestore::Hold(
                "部署任务仍在运行，暂时无法确认结果；请稍后重试状态查询。".into(),
            ),
            "cancelled" => DeploymentRestore::Cancelled,
            "failed" | "interrupted"
                if data.deployment.as_ref().is_some_and(|deployment| {
                    deployment.route_status.as_deref() == Some("saturated")
                }) =>
            {
                DeploymentRestore::Hold(
                    "部署任务报告路由容量已满；未自动重新部署，请稍后重试。".into(),
                )
            }
            "failed" | "interrupted" => DeploymentRestore::RetryRequired,
            "succeeded" if data.ready_to_chat => {
                let actual = data
                    .model_download
                    .as_ref()
                    .and_then(|progress| progress.actual_sha256.clone());
                let local_path = selection
                    .version
                    .verified_path(&variant)
                    .map(str::to_string);
                let route = data.deployment.as_ref().filter(|deployment| {
                    deployment.process_ready
                        && !deployment.model_id.trim().is_empty()
                        && deployment.route_status.as_deref() == Some("routable")
                });
                match (actual, local_path, route) {
                    (Some(actual), Some(local_path), Some(route))
                        if checksum_matches(&actual, &variant.expected_sha256) =>
                    {
                        let actual_sha256 = format!(
                            "sha256:{}",
                            actual.strip_prefix("sha256:").unwrap_or(&actual)
                        );
                        DeploymentRestore::Ready {
                            route_model_id: route.model_id.clone(),
                            actual_sha256,
                            local_path,
                        }
                    }
                    _ => DeploymentRestore::Hold(
                        "部署结果与当前已校验工件不一致，未自动重新部署。".into(),
                    ),
                }
            }
            "succeeded" => match data.deployment.as_ref() {
                Some(deployment) if deployment.route_status.as_deref() == Some("saturated") => {
                    DeploymentRestore::Hold(
                        "模型进程仍在运行，但路由容量已满；未自动重新部署，请稍后重试。".into(),
                    )
                }
                Some(deployment)
                    if matches!(
                        deployment.route_status.as_deref(),
                        None | Some("lost" | "detached" | "failed")
                    ) =>
                {
                    DeploymentRestore::RetryRequired
                }
                _ => DeploymentRestore::Hold(
                    "部署状态尚不能确认模型进程和路由可用，未自动重新部署。".into(),
                ),
            },
            _ => DeploymentRestore::Hold("部署任务返回了未知状态，请重试状态查询。".into()),
        };
        Ok(CatalogRestore {
            selection,
            deployment,
        })
    }

    async fn get_deployment_task(&self, task_id: &str) -> Result<AutoDeployData, ChatError> {
        let operation = Operation::Status;
        if !valid_deployment_task_id(task_id) {
            return Err(failure(
                ErrorKind::InvalidParameter,
                operation,
                "本机模型偏好中的部署任务 ID 无效".into(),
            ));
        }
        let mut url = self
            .base
            .join("/api/node/models/deployments/")
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        url.path_segments_mut()
            .map_err(|_| {
                failure(
                    ErrorKind::InvalidParameter,
                    operation,
                    "部署任务 URL 无效".into(),
                )
            })?
            .pop_if_empty()
            .push(task_id);
        let response = self
            .client
            .get(url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| transport(error, operation))?;
        let envelope: AutoDeployEnvelope = serde_json::from_slice(&body).map_err(|error| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                format!("部署任务状态响应格式无效：{error}"),
            )
        })?;
        if !status.is_success() || !envelope.success {
            let missing = status == reqwest::StatusCode::NOT_FOUND
                && envelope
                    .error
                    .as_ref()
                    .is_some_and(|error| error.code == "deployment_task_not_found");
            if missing {
                return Err(failure(
                    ErrorKind::NotFound,
                    operation,
                    "已保存的部署任务不存在".into(),
                ));
            }
            let reason = envelope
                .error
                .map(|error| error.message)
                .unwrap_or_else(|| format!("部署任务状态接口返回 HTTP {status}"));
            return Err(failure(ErrorKind::ExecutionFailed, operation, reason));
        }
        let data = envelope.data.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                "部署任务状态响应缺少任务数据".into(),
            )
        })?;
        if data.task_id != task_id {
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "部署任务 ID 与查询请求不一致".into(),
            ));
        }
        Ok(data)
    }

    /// 使用已校验的原始模型路径请求一次部署。
    ///
    /// # Examples
    /// 已下载的模型路径可直接传入，不会由客户端裁剪或替换。
    ///
    /// # Notes
    /// 仅接受完整的终态快照；部署可能在超时后继续，不自动重试或跟随重定向。
    #[allow(dead_code, reason = "下一项后端衔接任务将调用部署边界")]
    pub(super) async fn deploy_model(&self, model_path: &str) -> Result<(), ChatError> {
        let operation = Operation::Initialize(PreparationStage::Deploying);
        if model_path.is_empty() || model_path.contains('\0') {
            return Err(failure(
                ErrorKind::InvalidParameter,
                operation,
                "模型路径无效".into(),
            ));
        }
        let url = self
            .base
            .join("/console/api/node/deployments")
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        let response = self
            .download_client
            .post(url)
            .header("Accept", "application/json")
            .json(&DeployRequest { model_path })
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        let status = response.status();
        if status != reqwest::StatusCode::OK {
            let reason = match response.bytes().await {
                Ok(body) => serde_json::from_slice::<DeployError>(&body)
                    .ok()
                    .map(|error| error.error)
                    .filter(|error| !error.trim().is_empty())
                    .unwrap_or_else(|| format!("部署接口返回 HTTP {status}")),
                Err(error) => format!("部署接口返回 HTTP {status}，读取错误信息失败：{error}"),
            };
            return Err(failure(ErrorKind::ExecutionFailed, operation, reason));
        }
        let body = response
            .bytes()
            .await
            .map_err(|error| transport(error, operation))?;
        let snapshot: DeploySnapshot = serde_json::from_slice(&body).map_err(|error| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                format!("部署响应格式无效：{error}"),
            )
        })?;
        if snapshot.model_id.trim().is_empty() {
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "部署响应模型 ID 为空".into(),
            ));
        }
        let _route_status = snapshot.route_status.as_deref();
        let _route_attachment_id = snapshot.route_attachment_id;
        let _capacity = snapshot.capacity.as_ref().map(|capacity| {
            (
                capacity.total_slots,
                capacity.free_slots,
                capacity.observed_at_unix_ms,
            )
        });
        match snapshot.status.as_str() {
            "ready" => Ok(()),
            "failed" | "unhealthy" => {
                let operation = if snapshot.status == "unhealthy" {
                    Operation::Initialize(PreparationStage::HealthChecking)
                } else {
                    operation
                };
                let reason = snapshot
                    .error
                    .filter(|error| !error.trim().is_empty())
                    .unwrap_or_else(|| format!("模型部署结果为 {}", snapshot.status));
                Err(failure(ErrorKind::ExecutionFailed, operation, reason))
            }
            _ => Err(failure(
                ErrorKind::InvalidResult,
                operation,
                format!("部署响应状态无效：{}", snapshot.status),
            )),
        }
    }

    /// 查询已提交部署对应的 Router 准入状态。
    #[allow(dead_code, reason = "保留旧控制台部署兼容测试边界")]
    pub(super) async fn deployment_route_status(
        &self,
        model_id: &str,
    ) -> Result<String, ChatError> {
        let operation = Operation::Initialize(PreparationStage::Reporting);
        if model_id.trim().is_empty() || model_id.contains('\0') {
            return Err(failure(
                ErrorKind::InvalidParameter,
                operation,
                "模型 ID 无效".into(),
            ));
        }
        let mut url = self
            .base
            .join("/console/api/node/deployments/")
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        url.path_segments_mut()
            .map_err(|_| {
                failure(
                    ErrorKind::InvalidParameter,
                    operation,
                    "模型 ID URL 无效".into(),
                )
            })?
            .pop_if_empty()
            .push(model_id);
        let response = self
            .client
            .get(url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| transport(error, operation))?;
        if !status.is_success() {
            let reason = serde_json::from_slice::<DeployError>(&body)
                .ok()
                .map(|error| error.error)
                .filter(|error| !error.trim().is_empty())
                .unwrap_or_else(|| format!("部署状态接口返回 HTTP {status}"));
            return Err(failure(ErrorKind::ExecutionFailed, operation, reason));
        }
        let snapshot: DeploySnapshot = serde_json::from_slice(&body).map_err(|error| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                format!("部署状态响应格式无效：{error}"),
            )
        })?;
        if snapshot.model_id != model_id {
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "部署状态响应模型 ID 与请求不一致".into(),
            ));
        }
        let route_status = snapshot.route_status.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                "部署状态响应缺少 Router 状态".into(),
            )
        })?;
        if !matches!(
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
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "部署状态响应包含未知 Router 状态".into(),
            ));
        }
        Ok(route_status)
    }

    /// 在部署完成后有限等待 Router 准入状态收敛。
    ///
    /// # Examples
    /// 首次容量探测暂不可用时，方法会继续查询，直到得到稳定状态或达到等待上限。
    ///
    /// # Notes
    /// 该方法只查询状态，不会停止、重启或撤销 Node 部署；查询失败由调用方按“状态未知”处理。
    #[allow(dead_code, reason = "保留旧控制台部署兼容测试边界")]
    pub(super) async fn poll_deployment_route_status(
        &self,
        model_id: &str,
    ) -> Result<String, ChatError> {
        let mut last_status = None;
        for attempt in 0..ROUTE_STATUS_POLL_ATTEMPTS {
            let status = match self.deployment_route_status(model_id).await {
                Ok(status) => status,
                Err(_error) if last_status.is_some() => {
                    // 已经拿到过合法状态时，后续一次查询失败不能把已提交部署
                    // 误报成失败；保留最近一次 fail-closed 状态供页面展示。
                    if let Some(status) = last_status.take() {
                        return Ok(status);
                    }
                    return Ok("unroutable".to_string());
                }
                Err(error) => return Err(error),
            };
            if status != "unroutable" || attempt + 1 == ROUTE_STATUS_POLL_ATTEMPTS {
                return Ok(status);
            }
            last_status = Some(status);
            tokio::time::sleep(ROUTE_STATUS_POLL_INTERVAL).await;
        }
        Err(failure(
            ErrorKind::InvalidResult,
            Operation::Initialize(PreparationStage::Reporting),
            "Router 状态轮询未返回结果".into(),
        ))
    }

    async fn create_download_task(
        &self,
        request: &InitializationRequest,
    ) -> Result<DownloadTaskData, ChatError> {
        let operation = Operation::Initialize(PreparationStage::Downloading);
        let payload = download_request_payload(request, operation)?;
        let url = self
            .base
            .join("/api/node/models/download")
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        let response = self
            .download_client
            .post(url)
            .header("Accept", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        decode_download_task(response, operation).await
    }

    async fn get_download_task(&self, task_id: &str) -> Result<DownloadTaskData, ChatError> {
        let operation = Operation::Initialize(PreparationStage::Downloading);
        if !valid_task_id(task_id) {
            return Err(failure(
                ErrorKind::InvalidParameter,
                operation,
                "下载任务 ID 无效".into(),
            ));
        }
        let path = format!("/api/node/models/download/{task_id}");
        let url = self
            .base
            .join(&path)
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        let response = self
            .download_client
            .get(url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        decode_download_task(response, operation).await
    }

    /// 请求 Node 取消下载任务，并只接受服务端返回的 `cancelled` 快照。
    ///
    /// # Examples
    ///
    /// 页面取消初始化时传入创建任务接口返回的十进制 `task_id`，成功后再停止本地轮询 Future。
    ///
    /// # Notes
    ///
    /// 方法不把 HTTP 成功状态伪装成取消成功；任务仍在运行、已完成或响应快照非法都会返回
    /// `ChatError`。任务 ID 只用于 URL 路径，不接受空值、负数或超出 `i64` 范围的输入。
    pub(super) async fn cancel_download_task(&self, task_id: &str) -> Result<(), ChatError> {
        let operation = Operation::Initialize(PreparationStage::Downloading);
        if !valid_task_id(task_id) {
            return Err(failure(
                ErrorKind::InvalidParameter,
                operation,
                "下载任务 ID 无效".into(),
            ));
        }
        let path = format!("/api/node/models/download/{task_id}");
        let url = self
            .base
            .join(&path)
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        let response = self
            .download_client
            .delete(url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|error| transport(error, operation))?;
        let data = decode_download_task(response, operation).await?;
        validate_download_task_shape(&data)?;
        if data.task_id != task_id {
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "取消接口返回了不匹配的任务快照".into(),
            ));
        }
        if data.status != "cancelled" {
            return Err(failure(
                ErrorKind::InvalidResult,
                operation,
                "取消接口没有返回 cancelled 任务快照".into(),
            ));
        }
        Ok(())
    }

    async fn poll_download_task(
        &self,
        task_id: &str,
        expected: &InitializationRequest,
        callback: &mut impl FnMut(PreparationEvent),
        downloaded_emitted: &mut bool,
    ) -> Result<DownloadTaskData, ChatError> {
        loop {
            let data = self.get_download_task(task_id).await?;
            let data = map_download_task(data, expected)?;
            if data.task_id != task_id {
                return Err(failure(
                    ErrorKind::InvalidResult,
                    Operation::Initialize(PreparationStage::Downloading),
                    "轮询返回了其他下载任务".into(),
                ));
            }
            match data.status.as_str() {
                "queued" | "downloading" => {
                    callback(PreparationEvent::DownloadProgress {
                        completed: data.completed_bytes,
                        total: data.total_bytes,
                    });
                }
                "verifying" => {
                    emit_downloaded(callback, downloaded_emitted);
                }
                "succeeded" => {
                    emit_downloaded(callback, downloaded_emitted);
                    return Ok(data);
                }
                "failed" | "cancelled" => return Ok(data),
                _ => unreachable!("map_download_task 已校验任务状态"),
            }
            tokio::time::sleep(DOWNLOAD_POLL_INTERVAL).await;
        }
    }

    /// 在 Node 主服务上创建并轮询已确认的目录工件下载任务。
    ///
    /// # Examples
    ///
    /// 目录解析成功后，将当前选中的版本快照交给此方法即可复用服务端下载器。
    ///
    /// # Notes
    ///
    /// 方法只在 Node 任务进入 `succeeded` 后交付成功凭据；过程进度和摘要校验阶段通过
    /// `PreparationEvent` 回调交给客户端状态机。返回的路径属于 Node 主机，不是客户端本地路径。
    pub(super) async fn download_model(
        &self,
        request: &InitializationRequest,
        callback: impl FnMut(PreparationEvent),
    ) -> Result<PreparedModel, ChatError> {
        let operation = Operation::Initialize(PreparationStage::Downloading);
        let mut callback = callback;
        if let Some(path) = request
            .model
            .catalog_selection
            .as_ref()
            .and_then(|s| s.version.verified_path(&request.variant))
        {
            let prepared = PreparedModel {
                route_model_id: None,
                model: request.model.clone(),
                variant: request.variant.clone(),
                actual_sha256: request.variant.expected_sha256.clone(),
                local_path: path.into(),
            };
            if !prepared.is_valid() {
                return Err(failure(
                    ErrorKind::InvalidResult,
                    operation,
                    "本地工件与选中变体不匹配".into(),
                ));
            }
            callback(PreparationEvent::Downloaded);
            callback(PreparationEvent::Verified {
                expected: prepared.actual_sha256.clone(),
                actual: prepared.actual_sha256.clone(),
                path: prepared.local_path.clone(),
            });
            return Ok(prepared);
        }
        let initial = self.create_download_task(request).await?;
        let initial = map_download_task(initial, request)?;
        callback(PreparationEvent::DownloadTaskCreated {
            task_id: initial.task_id.clone(),
        });
        let mut downloaded_emitted = false;
        let data = match initial.status.as_str() {
            "queued" | "downloading" => {
                callback(PreparationEvent::DownloadProgress {
                    completed: initial.completed_bytes,
                    total: initial.total_bytes,
                });
                self.poll_download_task(
                    &initial.task_id,
                    request,
                    &mut callback,
                    &mut downloaded_emitted,
                )
                .await?
            }
            "verifying" => {
                emit_downloaded(&mut callback, &mut downloaded_emitted);
                self.poll_download_task(
                    &initial.task_id,
                    request,
                    &mut callback,
                    &mut downloaded_emitted,
                )
                .await?
            }
            "succeeded" => {
                emit_downloaded(&mut callback, &mut downloaded_emitted);
                initial
            }
            "failed" | "cancelled" => {
                return Err(download_task_terminal_error(&initial, operation))
            }
            _ => unreachable!("map_download_task 已校验任务状态"),
        };
        if data.status != "succeeded" {
            return Err(download_task_terminal_error(&data, operation));
        }
        let actual_sha256 = data.actual_sha256.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                Operation::Initialize(PreparationStage::Verifying),
                "模型下载成功响应缺少实际摘要".into(),
            )
        })?;
        let local_path = data.local_path.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                Operation::Initialize(PreparationStage::Verifying),
                "模型下载成功响应缺少 Node 文件路径".into(),
            )
        })?;
        if !actual_sha256.eq_ignore_ascii_case(&request.variant.expected_sha256) {
            return Err(failure(
                ErrorKind::VerificationFailed,
                Operation::Initialize(PreparationStage::Verifying),
                "服务端返回的模型摘要与预期不一致".into(),
            ));
        }

        callback(PreparationEvent::Verified {
            expected: request.variant.expected_sha256.clone(),
            actual: actual_sha256.clone(),
            path: local_path.clone(),
        });
        Ok(PreparedModel {
            route_model_id: None,
            model: request.model.clone(),
            variant: request.variant.clone(),
            actual_sha256,
            local_path,
        })
    }

    async fn request(
        &self,
        path: &str,
        query: &[(&str, String)],
        operation: Operation,
    ) -> Result<reqwest::Response, ChatError> {
        self.request_raw(path, query, operation)
            .await?
            .error_for_status()
            .map_err(|error| transport(error, operation))
    }

    async fn request_raw(
        &self,
        path: &str,
        query: &[(&str, String)],
        operation: Operation,
    ) -> Result<reqwest::Response, ChatError> {
        let url = self
            .base
            .join(path)
            .map_err(|error| failure(ErrorKind::InvalidParameter, operation, error.to_string()))?;
        self.client
            .get(url)
            .query(query)
            .header("Accept", "application/json, application/x-ndjson")
            .send()
            .await
            .map_err(|error| transport(error, operation))
    }
    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        operation: Operation,
    ) -> Result<T, ChatError> {
        self.request(path, query, operation)
            .await?
            .json()
            .await
            .map_err(|error| transport(error, operation))
    }
}

#[derive(Debug, Serialize)]
struct ResolveModelRequest {
    model: String,
    source: String,
    revision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preset_id: Option<String>,
}

fn decode_model_resolution_response(
    status: reqwest::StatusCode,
    body: &[u8],
    selection: &CatalogSelection,
) -> Result<ModelResolution, ChatError> {
    let envelope: ResolveEnvelope = serde_json::from_slice(body).map_err(|error| {
        failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            format!("模型解析接口响应格式无效：{error}"),
        )
    })?;
    if !status.is_success() || !envelope.success {
        let error = envelope.error.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                Operation::Resolve,
                "模型解析失败响应缺少错误信息".into(),
            )
        })?;
        return Err(remote_error(error, Operation::Resolve));
    }
    let data = envelope.data.ok_or_else(|| {
        failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            "模型解析成功响应缺少数据".into(),
        )
    })?;
    let model = selection.version.model.as_str();
    if data.model != model || !matches!(data.status.as_str(), "resolved" | "unsupported") {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            "模型解析响应与请求不一致".into(),
        ));
    }
    let hardware = data.hardware.into_hardware()?;
    let model_name = data.model.clone();
    let variants = data
        .candidates
        .into_iter()
        .map(|candidate| {
            if candidate.model_name != model_name {
                return Err(failure(
                    ErrorKind::InvalidResult,
                    Operation::Resolve,
                    "模型解析候选版本与请求模型不一致".into(),
                ));
            }
            candidate.into_variant(
                &selection.version.source,
                model,
                &selection.version.revision,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let reason = data
        .reason
        .map(|reason| format!("{}: {}", reason.code, reason.message));
    if data.status == "resolved" && variants.is_empty() {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            "模型解析成功响应没有候选版本".into(),
        ));
    }
    if data.status == "resolved" && reason.is_some() {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            "模型解析成功响应包含不支持原因".into(),
        ));
    }
    if data.status == "unsupported" && !variants.is_empty() {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            "模型解析不支持响应包含候选版本".into(),
        ));
    }
    if data.status == "unsupported" && reason.is_none() {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Resolve,
            "模型解析不支持响应缺少原因".into(),
        ));
    }
    Ok(ModelResolution {
        hardware,
        variants,
        reason,
    })
}

impl RemoteHardwareSnapshot {
    fn into_hardware(self) -> Result<Hardware, ChatError> {
        let platform = match self.platform.as_str() {
            "linux" => Some(Platform::Linux),
            "macos" => Some(Platform::MacOs),
            "windows" => Some(Platform::Windows),
            "other" => Some(Platform::Other),
            _ => {
                return Err(failure(
                    ErrorKind::InvalidResult,
                    Operation::Hardware,
                    "硬件接口返回了未知平台".into(),
                ));
            }
        };
        if self.cpu.trim().is_empty()
            || self._arch.trim().is_empty()
            || self.memory_bytes == 0
            || self.disk_available_bytes == 0
        {
            return Err(failure(
                ErrorKind::InvalidResult,
                Operation::Hardware,
                "硬件接口返回了空的平台或 CPU 信息".into(),
            ));
        }

        let gpus = self
            .accelerators
            .into_iter()
            .map(RemoteAccelerator::into_gpu)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Hardware {
            platform,
            cpu: Some(self.cpu),
            gpus: Some(gpus),
            ram_bytes: Some(self.memory_bytes),
            disk_bytes: Some(self.disk_available_bytes),
        })
    }
}

impl RemoteModelCandidate {
    fn into_variant(
        self,
        source: &str,
        model: &str,
        revision: &str,
    ) -> Result<ModelVariant, ChatError> {
        if self.model_name.trim().is_empty()
            || self.variant_id.trim().is_empty()
            || self.quantization.trim().is_empty()
            || self.runtime.trim().is_empty()
            || !valid_artifact_url(&self.artifact_uri, model, source, revision)
            || !valid_digest(&self.checksum)
            || self.min_ram_bytes == 0
            || self.disk_size_bytes == 0
        {
            return Err(failure(
                ErrorKind::InvalidResult,
                Operation::Resolve,
                "模型解析返回了无效候选版本".into(),
            ));
        }
        Ok(ModelVariant {
            id: self.variant_id,
            quantization: self.quantization,
            runtime: self.runtime,
            artifact_source: self.artifact_uri,
            expected_sha256: self.checksum,
            ram_bytes: self.min_ram_bytes,
            vram_bytes: self.min_vram_bytes,
            disk_bytes: self.disk_size_bytes,
            file_size_bytes: None,
        })
    }
}

impl RemoteAccelerator {
    fn into_gpu(self) -> Result<Gpu, ChatError> {
        let kind = match self.kind.as_str() {
            "nvidia" | "amd" | "intel" | "apple" | "other" => self.kind,
            _ => {
                return Err(failure(
                    ErrorKind::InvalidResult,
                    Operation::Hardware,
                    "硬件接口返回了未知加速器类型".into(),
                ));
            }
        };
        if self.name.trim().is_empty() {
            return Err(failure(
                ErrorKind::InvalidResult,
                Operation::Hardware,
                "硬件接口返回了空加速器名称".into(),
            ));
        }
        Ok(Gpu {
            name: format!("{kind}: {}", self.name),
            available_bytes: self.memory_bytes,
        })
    }
}

fn server_base(host: &str, port: u16) -> String {
    let host = match host {
        "0.0.0.0" => "127.0.0.1".to_string(),
        "::" | "[::]" => "[::1]".to_string(),
        value if value.contains(':') && !value.starts_with('[') => format!("[{value}]"),
        value => value.to_string(),
    };
    format!("http://{host}:{port}")
}

fn remote_error(error: RemoteHardwareError, operation: Operation) -> ChatError {
    let kind = match error.code.as_str() {
        "invalid_model" => ErrorKind::InvalidParameter,
        "model_repository_not_found" => ErrorKind::NotFound,
        "model_repository_unavailable" => ErrorKind::Timeout,
        "unsupported_platform" | "hardware_probe_failed" => ErrorKind::ExecutionFailed,
        "manifest_invalid" | "model_resolution_failed" => ErrorKind::InvalidResult,
        _ => ErrorKind::InvalidResult,
    };
    failure(
        kind,
        operation,
        format!("{}: {}", error.code, error.message),
    )
}

fn invalid_search(reason: &str) -> ChatError {
    failure(ErrorKind::InvalidResult, Operation::Search, reason.into())
}

fn parse_snapshot(bytes: &[u8]) -> Result<CatalogPage<CatalogModel>, ChatError> {
    let snapshot: CatalogPage<CatalogModel> =
        serde_json::from_slice(bytes).map_err(|error| invalid_search(&error.to_string()))?;
    let valid = match (snapshot.done, snapshot.kind.as_deref()) {
        (false, None) => true,
        (true, Some("models")) => !snapshot.items.is_empty(),
        (true, Some("failed" | "unavailable")) => snapshot.items.is_empty(),
        _ => false,
    };
    if !valid {
        return Err(invalid_search("模型搜索快照类型无效"));
    }
    for (index, model) in snapshot.items.iter().enumerate() {
        model.validate()?;
        if model.preset
            || snapshot.items[..index]
                .iter()
                .any(|previous| previous.id == model.id)
        {
            return Err(invalid_search("模型搜索快照含预置项或重复标识"));
        }
    }
    Ok(snapshot)
}

fn inspect_status_variants(
    entries: Vec<CatalogStatusVariant>,
    model: &str,
    source: &str,
    revision: &str,
) -> Result<(Vec<ModelVariant>, Vec<VerifiedVariant>), ChatError> {
    let mut variants = Vec::new();
    let mut verified_variants = Vec::new();
    for entry in entries {
        let valid_variant = entry.variant.file_size_bytes.is_some_and(|size| size > 0)
            && !entry.variant.id.trim().is_empty()
            && !entry.variant.quantization.trim().is_empty()
            && !entry.variant.runtime.trim().is_empty()
            && valid_artifact_url(&entry.variant.artifact_source, model, source, revision)
            && valid_digest(&entry.variant.expected_sha256)
            && entry.variant.ram_bytes > 0
            && entry.variant.disk_bytes > 0;
        if !valid_variant
            || variants
                .iter()
                .any(|variant: &ModelVariant| variant.id == entry.variant.id)
        {
            return Err(failure(
                ErrorKind::InvalidResult,
                Operation::Status,
                "状态响应包含无效或重复的工件变体".into(),
            ));
        }
        if entry.downloaded != (entry.artifact_status == ArtifactStatus::Downloaded)
            || (entry.downloaded
                && entry
                    .local_path
                    .as_deref()
                    .is_none_or(|path| path.trim().is_empty() || path.contains('\0')))
            || (entry.downloaded
                && entry.actual_sha256.as_deref().is_none_or(|sha| {
                    !valid_digest(sha) || !sha.eq_ignore_ascii_case(&entry.variant.expected_sha256)
                }))
            || (!entry.downloaded && (entry.local_path.is_some() || entry.actual_sha256.is_some()))
        {
            return Err(failure(
                ErrorKind::InvalidResult,
                Operation::Status,
                "状态响应包含不完整或不匹配的本地工件凭据".into(),
            ));
        }
        if entry.downloaded {
            let (path, sha256) = entry.local_path.zip(entry.actual_sha256).ok_or_else(|| {
                failure(
                    ErrorKind::InvalidResult,
                    Operation::Status,
                    "已下载变体缺少有效的工件凭据".into(),
                )
            })?;
            verified_variants.push(VerifiedVariant {
                id: entry.variant.id.clone(),
                uri: entry.variant.artifact_source.clone(),
                sha256,
                path,
            });
        }
        variants.push(entry.variant);
    }
    Ok((variants, verified_variants))
}

fn validate_catalog_status(
    model: &CatalogModel,
    result: &CatalogStatusResponse,
    variants: &[ModelVariant],
    verified_variants: &[VerifiedVariant],
) -> Result<(), ChatError> {
    let has_verified_variants = !verified_variants.is_empty();
    let top_receipt_matches = result
        .local_path
        .as_deref()
        .zip(result.actual_sha256.as_deref())
        .is_some_and(|(path, sha)| {
            verified_variants
                .iter()
                .any(|verified| verified.path == path && verified.sha256.eq_ignore_ascii_case(sha))
        });
    let invalid = result.model != model.model
        || result.source != model.source
        || result.revision != model.revision
        || result.identity_status != model.identity_status
        || (result.downloadable && result.unavailable_reason.is_some())
        || (!result.downloadable
            && result.unavailable_reason.as_ref().is_none_or(|reason| {
                reason.code.trim().is_empty() || reason.message.trim().is_empty()
            }))
        || (result.downloadable && variants.is_empty())
        || (result.identity_status == Some(IdentityStatus::PendingValidation)
            && (result.downloadable || !variants.is_empty()))
        || result.downloaded != (result.artifact_status == ArtifactStatus::Downloaded)
        || result.downloaded != has_verified_variants
        || (result.downloaded
            && (result
                .local_path
                .as_deref()
                .is_none_or(|path| path.trim().is_empty() || path.contains('\0'))
                || result
                    .actual_sha256
                    .as_deref()
                    .is_none_or(|digest| !valid_digest(digest))
                || !top_receipt_matches))
        || (!result.downloaded && (result.local_path.is_some() || result.actual_sha256.is_some()))
        || result
            .actual_sha256
            .as_deref()
            .is_some_and(|digest| !valid_digest(digest));
    if invalid {
        return Err(failure(
            ErrorKind::InvalidResult,
            Operation::Status,
            "状态响应与选中资源不一致".into(),
        ));
    }
    Ok(())
}

fn valid_preset_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !matches!(id, "." | "..")
        && id.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
        && id
            .split_once("-row-")
            .is_none_or(|(_, row)| !row.is_empty() && row.bytes().all(|byte| byte.is_ascii_digit()))
}

fn valid_resource(model: &str, source: &str, revision: &str) -> bool {
    let safe = |part: &str| {
        !part.is_empty()
            && part.len() <= 128
            && !matches!(part, "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    matches!(source, "modelscope" | "hf-mirror" | "huggingface")
        && safe(revision)
        && model
            .split_once('/')
            .is_some_and(|(org, name)| safe(org) && safe(name))
}

impl CatalogModel {
    /// 在 HTTP 响应边界验证展示项及其资源绑定。
    ///
    /// # Examples
    /// 无来源、含路径跳转的仓库或非 HTTP(S) 链接必须拒收。
    ///
    /// # Notes
    /// 重复预置仓库以原表行号区分；搜索项仍严格使用仓库短名作为标识。
    pub(super) fn validate(&self) -> Result<(), ChatError> {
        let id_matches_model = self
            .model
            .rsplit('/')
            .next()
            .is_some_and(|name| name.to_ascii_lowercase() == self.id);
        let preset_id_valid = valid_preset_id(&self.id);
        let link_valid = self.resource_url.as_ref().is_none_or(|link| {
            Url::parse(link).is_ok_and(|url| {
                matches!(url.scheme(), "http" | "https")
                    && url.host_str().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
            })
        });
        let hardware_valid = self.hardware.as_ref().is_some_and(|hardware| {
            [
                &hardware.vram_min,
                &hardware.ram_min,
                &hardware.disk_min,
                &hardware.vram_recommended,
                &hardware.ram_recommended,
                &hardware.disk_recommended,
            ]
            .into_iter()
            .all(|value| {
                value.strip_suffix('G').is_some_and(|number| {
                    !number.is_empty()
                        && number
                            .bytes()
                            .all(|byte| byte.is_ascii_digit() || byte == b'.')
                        && number.bytes().filter(|byte| *byte == b'.').count() <= 1
                        && number
                            .parse::<f64>()
                            .is_ok_and(|parsed| parsed.is_finite() && parsed > 0.0)
                })
            })
        });
        if self.name.trim().is_empty()
            || !valid_resource(&self.model, &self.source, &self.revision)
            || (self.preset && !preset_id_valid)
            || (!self.preset && !id_matches_model)
            || (self.preset && (self.identity_status.is_none() || !hardware_valid))
            || (!self.preset && (self.identity_status.is_some() || self.hardware.is_some()))
            || !link_valid
        {
            return Err(invalid_search("模型目录条目无效或资源不完整"));
        }
        Ok(())
    }
}

impl CatalogVersion {
    /// 只复用同一仓库修订下 ID、URI、摘要同时匹配的已校验工件。
    pub(super) fn verified_path(&self, variant: &ModelVariant) -> Option<&str> {
        self.verified_variants
            .iter()
            .find(|r| {
                r.id == variant.id
                    && r.uri == variant.artifact_source
                    && r.sha256.eq_ignore_ascii_case(&variant.expected_sha256)
            })
            .map(|r| r.path.as_str())
    }

    /// 验证仓库快照可交接，且资源页面为 HTTP(S) 地址。
    ///
    /// # Examples
    /// 无效来源、空修订号或非 HTTP 页面均拒绝交接。
    ///
    /// # Notes
    /// 校验页面并不意味着它是模型文件。
    pub(super) fn validate(&self) -> Result<(), ChatError> {
        let url_ok = Url::parse(&self.resource_url).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        });
        let variants_valid = self.variants.iter().all(|variant| {
            !variant.id.trim().is_empty()
                && !variant.quantization.trim().is_empty()
                && !variant.runtime.trim().is_empty()
                && valid_digest(&variant.expected_sha256)
                && variant.file_size_bytes.is_none_or(|size| size > 0)
                && variant.ram_bytes > 0
                && variant.disk_bytes > 0
                && valid_artifact_url(
                    &variant.artifact_source,
                    &self.model,
                    &self.source,
                    &self.revision,
                )
        });
        if self.name.trim().is_empty()
            || !valid_resource(&self.model, &self.source, &self.revision)
            || !url_ok
            || !variants_valid
        {
            return Err(failure(
                ErrorKind::InvalidResult,
                Operation::Status,
                "目录资源信息无效或不完整".into(),
            ));
        }
        Ok(())
    }
}

fn valid_artifact_url(value: &str, model: &str, source: &str, revision: &str) -> bool {
    let Some((owner, name)) = model.split_once('/') else {
        return false;
    };
    let (host, prefix): (&str, Vec<&str>) = match source {
        "modelscope" => (
            "modelscope.cn",
            vec!["models", owner, name, "resolve", revision],
        ),
        "hf-mirror" => ("hf-mirror.com", vec![owner, name, "resolve", revision]),
        "huggingface" => ("huggingface.co", vec![owner, name, "resolve", revision]),
        _ => return false,
    };
    Url::parse(value).is_ok_and(|url| {
        if url.scheme() != "https"
            || url.host_str() != Some(host)
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return false;
        }
        let Some(segments) = url.path_segments() else {
            return false;
        };
        let segments = segments.collect::<Vec<_>>();
        segments.len() > prefix.len()
            && segments[..prefix.len()] == prefix
            && segments[prefix.len()..]
                .iter()
                .all(|segment| !segment.is_empty() && !matches!(*segment, "." | ".."))
            && segments
                .last()
                .is_some_and(|file| file.to_ascii_lowercase().ends_with(".gguf"))
    })
}

impl<T> CatalogPage<T> {
    /// 仅完成且没有结果时显示空列表或失败说明。
    ///
    /// # Examples
    /// `unavailable` 显示没有匹配模型，而非模拟预置。
    ///
    /// # Notes
    /// 部分来源失败不掩盖已成功返回的结果。
    pub(super) fn feedback(&self) -> Option<String> {
        if !self.done || !self.items.is_empty() {
            return None;
        }
        match self.kind.as_deref() {
            Some("failed") => Some("模型搜索失败，请重试".into()),
            Some("unavailable") => Some("没有找到匹配模型".into()),
            _ => None,
        }
    }
}

fn download_request_payload(
    request: &InitializationRequest,
    operation: Operation,
) -> Result<DownloadModelRequest, ChatError> {
    let selection = request.model.catalog_selection.as_ref().ok_or_else(|| {
        failure(
            ErrorKind::InvalidParameter,
            operation,
            "目录模型缺少仓库选择快照".into(),
        )
    })?;
    selection.version.validate().map_err(|error| ChatError {
        kind: error.kind,
        operation,
        reason: error.reason,
    })?;
    if !valid_digest(&request.variant.expected_sha256)
        || request.variant.artifact_source.trim().is_empty()
    {
        return Err(failure(
            ErrorKind::InvalidParameter,
            operation,
            "目录模型工件凭据无效".into(),
        ));
    }
    Ok(DownloadModelRequest {
        model: selection.version.model.clone(),
        source: selection.version.source.clone(),
        revision: selection.version.revision.clone(),
        variant_id: request.variant.id.clone(),
        artifact_uri: request.variant.artifact_source.clone(),
        checksum: request.variant.expected_sha256.clone(),
    })
}

async fn decode_download_task(
    response: reqwest::Response,
    operation: Operation,
) -> Result<DownloadTaskData, ChatError> {
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|error| transport(error, operation))?;
    let envelope: DownloadTaskEnvelope = serde_json::from_slice(&body).map_err(|error| {
        failure(
            ErrorKind::InvalidResult,
            operation,
            format!("模型下载任务响应格式无效：{error}"),
        )
    })?;
    if !status.is_success() || !envelope.success {
        let error = envelope.error.ok_or_else(|| {
            failure(
                ErrorKind::InvalidResult,
                operation,
                "模型下载失败响应缺少错误信息".into(),
            )
        })?;
        return Err(download_error(error));
    }
    envelope.data.ok_or_else(|| {
        failure(
            ErrorKind::InvalidResult,
            operation,
            "模型下载成功响应缺少任务数据".into(),
        )
    })
}

fn valid_task_id(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<i64>().is_ok()
}

fn validate_download_task_shape(data: &DownloadTaskData) -> Result<(), ChatError> {
    let operation = if data.status == "verifying" || data.status == "succeeded" {
        Operation::Initialize(PreparationStage::Verifying)
    } else {
        Operation::Initialize(PreparationStage::Downloading)
    };
    if !valid_task_id(&data.task_id)
        || !matches!(
            data.status.as_str(),
            "queued" | "downloading" | "verifying" | "succeeded" | "failed" | "cancelled"
        )
        || data.model.trim().is_empty()
        || data.source.trim().is_empty()
        || data.revision.trim().is_empty()
        || data.variant_id.trim().is_empty()
        || data
            .total_bytes
            .is_some_and(|total| total == 0 || data.completed_bytes > total)
        || data
            .local_path
            .as_deref()
            .is_some_and(|path| path.trim().is_empty() || path.contains('\0'))
        || data
            .actual_sha256
            .as_deref()
            .is_some_and(|digest| !valid_digest(digest))
        || (data.status == "succeeded"
            && (data.local_path.is_none() || data.actual_sha256.is_none()))
        || (data.status == "failed"
            && data.error.as_ref().is_none_or(|error| {
                error.code.trim().is_empty() || error.message.trim().is_empty()
            }))
    {
        return Err(failure(
            ErrorKind::InvalidResult,
            operation,
            "模型下载任务响应字段无效".into(),
        ));
    }
    Ok(())
}

fn map_download_task(
    data: DownloadTaskData,
    request: &InitializationRequest,
) -> Result<DownloadTaskData, ChatError> {
    validate_download_task_shape(&data)?;
    let operation = if data.status == "verifying" || data.status == "succeeded" {
        Operation::Initialize(PreparationStage::Verifying)
    } else {
        Operation::Initialize(PreparationStage::Downloading)
    };
    let selection = request.model.catalog_selection.as_ref().ok_or_else(|| {
        failure(
            ErrorKind::InvalidParameter,
            operation,
            "目录模型缺少仓库选择快照".into(),
        )
    })?;
    if data.model != selection.version.model
        || data.source != selection.version.source
        || data.revision != selection.version.revision
        || data.variant_id != request.variant.id
    {
        return Err(failure(
            ErrorKind::InvalidResult,
            operation,
            "模型下载任务身份与当前选择不一致".into(),
        ));
    }
    Ok(data)
}

fn download_task_terminal_error(data: &DownloadTaskData, operation: Operation) -> ChatError {
    if data.status == "cancelled" {
        return failure(ErrorKind::Cancelled, operation, "模型下载任务已取消".into());
    }
    let error = data.error.clone().unwrap_or_else(|| RemoteHardwareError {
        code: "download_failed".into(),
        message: "模型文件下载失败".into(),
    });
    let mut mapped = download_error(error);
    if matches!(mapped.operation, Operation::Initialize(_)) {
        mapped.operation = operation;
    }
    mapped
}

fn emit_downloaded(callback: &mut impl FnMut(PreparationEvent), emitted: &mut bool) {
    if !*emitted {
        callback(PreparationEvent::Downloaded);
        *emitted = true;
    }
}

fn download_error(error: RemoteHardwareError) -> ChatError {
    let operation = if error.code == "checksum_mismatch" || error.code == "download_storage_failed"
    {
        Operation::Initialize(PreparationStage::Verifying)
    } else {
        Operation::Initialize(PreparationStage::Downloading)
    };
    let kind = match error.code.as_str() {
        "invalid_download_request" => ErrorKind::InvalidParameter,
        "checksum_mismatch" => ErrorKind::VerificationFailed,
        "download_service_unavailable"
        | "download_failed"
        | "download_task_not_found"
        | "download_task_not_cancellable" => ErrorKind::ExecutionFailed,
        "download_storage_failed" => ErrorKind::VerificationFailed,
        _ => ErrorKind::InvalidResult,
    };
    failure(
        kind,
        operation,
        format!("{}: {}", error.code, error.message),
    )
}

fn failure(kind: ErrorKind, operation: Operation, reason: String) -> ChatError {
    ChatError {
        kind,
        operation,
        reason,
    }
}

fn context_budget_error() -> ChatError {
    failure(
        ErrorKind::ContextBudget,
        Operation::Generate,
        "无法读取模型上下文窗口或计算当前消息 token 数；草稿已保留，请稍后重试。".into(),
    )
}

fn transport(error: reqwest::Error, operation: Operation) -> ChatError {
    let kind = if error.is_timeout() {
        ErrorKind::Timeout
    } else if error.is_decode() {
        ErrorKind::InvalidResult
    } else {
        ErrorKind::NotConnected
    };
    failure(
        kind,
        operation,
        format!("模型服务请求失败，请确认服务已启动后重试：{error}"),
    )
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
