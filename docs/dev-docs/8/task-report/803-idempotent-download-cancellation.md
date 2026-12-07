# 803 任务报告：模型下载取消接口幂等行为

## 修改的信息

- `cancel_download_task` 现在处理 `request_task_cancellation` 返回的 `AlreadyCancelled`：跳过再次取消，读取当前任务快照并以 HTTP 200 返回。
- 抽取 `cancelled_task_response` 统一处理取消后的快照响应，保留任务不存在时的 404 和快照读取失败时的既有存储错误响应。
- 保留成功、失败和另一取消请求进行中的错误映射；新增一条只记录任务 ID 的幂等取消 `debug` 日志。
- 新增单元回归用例，确认已取消任务会得到 `AlreadyCancelled` 判定且任务状态不变。

## 修改的文件与文件内位置

- `crates/interfaces/server/src/api/model_download.rs`
  - `cancel_download_task`：第 294 行起，分流已取消任务与实际取消请求。
  - `cancelled_task_response`：第 346 行起，读取并映射取消后的任务快照。
- `crates/interfaces/server/src/api/model_download_tests.rs`
  - `cancelling_an_already_cancelled_task_returns_idempotent_decision`：第 341 行起，覆盖已取消状态的幂等判定。

## 检查结果

- 验收：已取消任务走 `AlreadyCancelled` 分支，直接读取并返回 `cancelled` 快照；该分支不再调用底层取消操作。
- 验收：非法 ID、任务不存在、成功/失败任务、并发取消及存储错误仍沿用既有验证和错误映射；未修改路由、错误码或客户端消息。
- 检查：`cargo fmt --manifest-path crates/interfaces/server/Cargo.toml -- --check` 通过。
- 检查：`cargo check -p burncloud-server` 通过。
- 检查：`cargo clippy -p burncloud-server --all-targets` 通过，包含新增测试代码的静态编译。
- 检查：`git diff --check` 通过。
- 测试：未运行测试；implementer 阶段禁止执行测试。
- 日志检查：新增结构化 `debug` 日志记录任务 ID，不记录敏感信息；原有失败日志与错误上下文保持不变。
