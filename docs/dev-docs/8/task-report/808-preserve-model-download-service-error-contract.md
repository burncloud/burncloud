# 808 保留模型下载服务错误契约并记录启动诊断

## 修改的信息

- 将模型下载创建接口的管理器初始化失败日志改为结构化 `Debug` 错误字段，以保留嵌套 EDL 定位、进程启动或 RPC 就绪错误详情。
- 保持 HTTP 503、`download_service_unavailable` 及客户端稳定消息不变；成功提交仍返回现有 `202 Accepted` 任务快照。

## 修改的文件与文件内位置

- `crates/interfaces/server/src/api/model_download.rs`：`create_download_task` 中 `DownloadManager::with_database` 初始化失败分支。

## 检查结果

- 验收：详细启动错误写入服务端日志；HTTP 状态、错误码、消息与初始任务响应行为保持不变。静态核对通过。
- `cargo check --tests -p burncloud-server`：通过，服务端测试目标已编译；未运行测试。
- 关键日志检查：使用 `tracing::error!` 记录完整错误链与初始化上下文；未记录下载令牌或签名 URL。
