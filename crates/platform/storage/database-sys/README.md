# 系统数据库门面

`burncloud-database-sys` 提供设置、安装和下载记录的数据库门面。`SysDownload` 以稳定数据库 `id` 标识下载任务，保存来源、目标、进度、统一状态、错误、完成路径与模型工件身份。

下载状态使用 `queued`、`downloading`、`verifying`、`succeeded`、`failed` 和 `cancelled`。执行器的运行期 ID 不属于持久化记录。

`DownloadDB::insert_task(url, download_dir, filename)` 创建 `queued` 记录并返回稳定 `task_id`。后续进度、完成、失败、取消和摘要校验写入均以该 ID 定位；状态更新受当前状态约束，终态不能被迟到的进度覆盖。

运行期重试被执行器接受后，`update_task_retry_count` 会在活动状态下按顺序持久化重试次数。下载表不再提供按执行器 GID 查询、更新或删除的旧入口。

`find_model_artifact` 按完整仓库与工件身份查找最新记录；`model_downloads` 只返回具有非空变体、工件 URI 和摘要的记录；`list` 支持六种统一状态过滤。三个查询均按 `created_at` 倒序，并在时间相同时按稳定 ID 倒序。
