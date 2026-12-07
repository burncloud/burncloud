use async_trait::async_trait;

use crate::{
    AcceleratorKind, AcceleratorProfile, ArtifactPreparation, ArtifactPrepareError,
    ArtifactVerificationStatus, Digest, HardwareProbe, HardwareProbeError, HardwareProfile,
    HealthError, HealthProbe, PreparedArtifact, PreparedRuntime, ProcessError, ProcessHandle,
    ProcessManager, ProcessPlan, ProcessSpec, ReadinessError, ReadinessProbe, ReadinessTarget,
    RuntimeAdapter, RuntimeAdapterError, RuntimePrepareError, RuntimePreparer, RuntimeRequest,
};
use url::Url;

/// 为组合根和部署流程提供确定性的本机硬件伪实现。
///
/// 该类型只用于隔离测试和示例，不读取真实系统资源；真实部署必须使用
/// [crate::SystemHardwareProbe]，以避免把伪硬件能力当成现场验收结果。
#[derive(Debug, Clone)]
pub struct FakeHardwareProbe {
    profile: HardwareProfile,
}

impl Default for FakeHardwareProbe {
    /// 创建一份固定的硬件描述，保证旧部署流程的组合测试仍可编译运行。
    fn default() -> Self {
        Self {
            profile: HardwareProfile {
                cpu: "Fake CPU".to_owned(),
                memory_bytes: 64 * 1024 * 1024 * 1024,
                disk_available_bytes: 512 * 1024 * 1024 * 1024,
                accelerators: vec![AcceleratorProfile {
                    kind: AcceleratorKind::Other,
                    name: "Fake Accelerator".to_owned(),
                    memory_bytes: Some(24 * 1024 * 1024 * 1024),
                }],
            },
        }
    }
}

impl FakeHardwareProbe {
    /// 使用调用方提供的硬件描述创建伪探测器。
    pub fn new(profile: HardwareProfile) -> Self {
        Self { profile }
    }
}

#[async_trait]
impl HardwareProbe for FakeHardwareProbe {
    /// 返回预先配置的快照，不访问本机设备或文件系统。
    async fn inspect(&self) -> Result<HardwareProfile, HardwareProbeError> {
        Ok(self.profile.clone())
    }
}

/// 提供固定格式回执的工件准备伪实现，不下载文件、不执行文件 I/O。
///
/// # 示例
///
/// ```no_run
/// use burncloud_node_runtime::{ArtifactPreparation, Digest, FakeArtifactPreparer};
/// use url::Url;
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let preparer = FakeArtifactPreparer;
/// let artifact = preparer
///     .prepare(
///         Url::parse("https://modelscope.cn/models/example/resolve/main/model.gguf")?,
///         Digest::parse(
///             "sha256:0000000000000000000000000000000000000000000000000000000000000000",
///         )?,
///     )
///     .await?;
/// assert!(artifact.is_verified());
/// # Ok(())
/// # }
/// ```
///
/// # 注意
///
/// 伪回执不代表文件存在，也不执行摘要验证。
#[derive(Debug, Clone, Default)]
pub struct FakeArtifactPreparer;

#[async_trait]
impl ArtifactPreparation for FakeArtifactPreparer {
    /// 根据工件来源构造确定性的本地伪工件回执。
    async fn prepare(
        &self,
        url: Url,
        _expected_digest: Digest,
    ) -> Result<PreparedArtifact, ArtifactPrepareError> {
        let source = url.to_string();
        // 将来源转换为文件名片段，避免伪回执路径包含平台路径分隔符。
        let local_path = std::env::temp_dir()
            .join("burncloud")
            .join("fake")
            .join("artifacts")
            .join(source.replace(['/', '\\', ':'], "_"));
        PreparedArtifact::new(local_path, ArtifactVerificationStatus::Verified)
            .map_err(|error| ArtifactPrepareError::PrepareFailed(error.to_string()))
    }
}

/// Deterministic fake runtime preparer. It never downloads llama.cpp or any
/// other runtime; it only proves the runtime preparation contract can be wired.
#[derive(Debug, Clone, Default)]
pub struct FakeRuntimePreparer;

#[async_trait]
impl RuntimePreparer for FakeRuntimePreparer {
    fn supported_runtimes(&self) -> Vec<String> {
        vec!["llama.cpp".into()]
    }

    /// 返回固定格式的伪运行时可执行文件路径。
    async fn prepare(
        &self,
        request: RuntimeRequest,
    ) -> Result<PreparedRuntime, RuntimePrepareError> {
        Ok(PreparedRuntime {
            executable: format!("/fake/runtime/{}/server", request.runtime),
        })
    }
}

/// Deterministic fake runtime adapter. It owns fake launch details so the
/// application orchestrator never invents process arguments or endpoints.
#[derive(Debug, Clone, Default)]
pub struct FakeRuntimeAdapter;

#[async_trait]
impl RuntimeAdapter for FakeRuntimeAdapter {
    /// 根据伪运行时和工件生成固定的进程及就绪检查计划。
    async fn plan(
        &self,
        runtime: &PreparedRuntime,
        artifact: &PreparedArtifact,
    ) -> Result<ProcessPlan, RuntimeAdapterError> {
        Ok(ProcessPlan {
            process: ProcessSpec {
                program: runtime.executable.clone(),
                args: vec![artifact.local_path().to_string_lossy().into_owned()],
            },
            readiness: ReadinessTarget {
                endpoint: "http://127.0.0.1:39122/health".into(),
            },
            local_endpoint: "http://127.0.0.1:39122".into(),
        })
    }
}

/// Deterministic fake process manager. It never spawns an OS process.
#[derive(Debug, Clone)]
pub struct FakeProcessManager {
    pid: u32,
}

impl Default for FakeProcessManager {
    /// 创建使用固定进程标识的伪进程管理器。
    fn default() -> Self {
        Self { pid: 42 }
    }
}

impl FakeProcessManager {
    /// 使用指定进程标识创建伪进程管理器。
    pub fn new(pid: u32) -> Self {
        Self { pid }
    }
}

#[async_trait]
impl ProcessManager for FakeProcessManager {
    /// 返回固定进程句柄，不启动操作系统进程。
    async fn start(&self, _spec: ProcessSpec) -> Result<ProcessHandle, ProcessError> {
        Ok(ProcessHandle { pid: self.pid })
    }

    /// 忽略停止请求，不操作操作系统进程。
    async fn stop(&self, _handle: ProcessHandle) -> Result<(), ProcessError> {
        Ok(())
    }
}

/// Deterministic fake readiness probe. It performs no network request.
#[derive(Debug, Clone, Default)]
pub struct FakeReadinessProbe;

#[async_trait]
impl ReadinessProbe for FakeReadinessProbe {
    /// 立即返回成功，不发送网络请求。
    async fn wait_ready(&self, _target: ReadinessTarget) -> Result<(), ReadinessError> {
        Ok(())
    }
}

/// Deterministic fake health probe. It performs no network request.
#[derive(Debug, Clone, Default)]
pub struct FakeHealthProbe;

#[async_trait]
impl HealthProbe for FakeHealthProbe {
    /// 返回固定的健康结果，不发送网络请求。
    async fn is_healthy(&self, _target: ReadinessTarget) -> Result<bool, HealthError> {
        Ok(true)
    }
}
