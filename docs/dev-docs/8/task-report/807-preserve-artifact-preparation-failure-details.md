# 807 保留工件准备错误语义并记录 EDL 失败原因

## 修改的信息

- 核对管理器初始化失败路径：`acquire_manager` 以 `tracing::error!` 记录底层 `DownloadError` 的 Debug 错误链，并继续返回 `ArtifactPrepareError::PrepareFailed`。
- 核对准备器现有并发引用计数、最后一个请求关闭管理器、摘要不匹配清理及最多一次重试行为；失败回执使用空路径。
- 现有实现已满足本任务要求，无需修改准备器接线或公开签名。

## 修改的文件与文件内位置

- `crates/platform/node/src/preparation/artifact_preparer.rs`：`ArtifactPreparer::prepare`、`acquire_manager`、`release_manager`、`build_receipt`、摘要失败清理与重试逻辑。
- `crates/platform/node/tests/support/artifact_preparer_error_handling.rs`：失败回执路径清空及清理回归用例。

## 检查结果

- 验收：初始化底层原因留在日志中，公开错误语义仍为 `PrepareFailed`；管理器生命周期与摘要校验流程保持不变。静态核对通过。
- `cargo check --tests -p burncloud-node-runtime`：通过，测试目标已编译；未运行测试。
- 关键日志检查：管理器启动失败记录完整错误链；未记录 URL、令牌或其他敏感信息。
