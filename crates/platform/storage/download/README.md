# 下载管理

`DownloadManager` 管理模型等常规下载任务，通过 `edl` JSON-RPC 提交传输，并用稳定数据库 `task_id` 对外标识任务。本次增加的 Gitee llama.cpp 运行时传输是彼此独立的原生 HTTP 通道。

`start_download(url, dir, verification_required)` 校验 HTTP(S) 来源和目标目录后创建或加入任务，立即返回 `DownloadTaskHandle`。相同规范化来源、目录和文件名的活动任务共享同一 `task_id`；句柄与 `DownloadTaskSnapshot` 均不暴露执行器任务 ID。`verification_required` 为 `true` 时，传输完成后任务进入 `Verifying`，由调用方提交摘要校验结果；普通 `download(url, dir)` 会等待任务并返回现存文件路径。

## 管理器生命周期

`is_executor_running().await` 查询 edl 子进程状态；发现子进程已退出时会回收其句柄，后续查询返回 `false`。调用 `shutdown().await` 会取消并等待监控循环、关闭 JSON-RPC，再终止并回收子进程。重复关闭安全；终止失败时保留子进程句柄，以便再次关闭或查询状态。

```rust,no_run
# async fn example() -> Result<(), burncloud_download::DownloadError> {
let mut manager = burncloud_download::DownloadManager::new().await?;
if manager.is_executor_running().await? {
    manager.shutdown().await?;
}
# Ok(())
# }
```

## 运行时归档下载

- `download_runtime_archive` 只接受服务端 manifest 中四个已登记目标的固定归档身份，并使用固定 Release 标签 `b12757` 生成 Gitee 附件地址；调用方不能提交 URL、commit 或重定向目标。HTTP 重定向只允许 HTTPS Gitee 附件主机上的匹配文件路径，并限制为两跳。
- 下载器使用 `reqwest` response stream 将内容写入运行时下载目录的 `.part` 文件，不启动下载执行器，也不把整个压缩包载入内存。
- 断点 sidecar 只记录固定资源身份、强 ETag 和已同步的连续字节数。只有 Range 起点、Content-Range、实体 ETag、总长度和本地前缀一致时才续传；不一致时先清理旧实体，再从头下载。
- 取消或连接中断时，带强 ETag 的有效连续前缀会同步后保留；无强 ETag 时不保留可恢复断点。下载完成还会重新校验 manifest 字节数和完整 SHA-256，校验通过前不会提升为已验证归档。
- `RuntimeDownloadProgress` 通过 `tokio::sync::watch` 发布；续传时初始值反映已同步前缀，实体变化或校验重试时允许回退到零。
- 运行时下载错误提供稳定 `code()`，供自动部署任务映射为既有错误响应；对外提示不应暴露原始 URL、ETag 或本地绝对路径。

运行时缓存布局、共享准备作业、跨进程安装锁和解压探测由后续部署任务负责。下载器要求调用方传入由服务端缓存管理器解析出的绝对运行时下载目录，不能直接使用 HTTP 请求中的路径。

## 常规下载错误

`DownloadError` 使用独立的执行器错误，并保留数据库、URL、路径、文件名、任务状态、通知与补偿错误；另有两种带来源的错误：

- `Transport(reqwest::Error)`：常规下载 HTTP 请求或响应传输出错。
- `Io(std::io::Error)`：下载文件或断点侧车读写、同步、替换失败。

可用 `std::error::Error::source` 读取底层错误。现有模型下载断点与任务行为保持不变。
