# 803 实现模型下载取消接口幂等行为

## 修改的信息

- 核对现有 `cancel_download_task` 流程：任务状态已为 `cancelled` 时跳过再次取消，读取并返回当前任务快照。
- 确认成功、失败或取消请求正在处理的任务仍返回既有 `409 download_task_not_cancellable`；非法 ID、任务不存在和存储错误的映射未变。
- 现有代码已满足本任务要求，无需新增业务实现。

## 修改的文件与文件内位置

- `crates/interfaces/server/src/api/model_download.rs`：`cancel_download_task`、`cancelled_task_response`、`request_task_cancellation`。
- `crates/interfaces/server/src/api/model_download_tests.rs`：`cancelling_an_already_cancelled_task_returns_idempotent_decision`。

## 检查结果

- 验收：重复取消已取消任务会返回 `200` 与当前 `cancelled` 快照；原错误码、状态码、路由和客户端消息保持不变。静态核对通过。
- 现有单元回归用例确认已取消状态不会再次进入取消操作，并保持 `cancel_requested == false`；本阶段未运行测试。
- 关键日志检查：本任务未修改关键 Rust 实现；现有错误分支保留错误日志，未记录敏感信息。
