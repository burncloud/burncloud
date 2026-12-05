# 系统数据库门面

`burncloud-database-sys` 提供设置、安装和下载记录的数据库门面。`SysDownload` 以稳定数据库 `id` 标识下载任务，保存来源、目标、进度、统一状态、错误、完成路径与模型工件身份。

下载状态使用 `queued`、`downloading`、`verifying`、`succeeded`、`failed` 和 `cancelled`。执行器的运行期 ID 不属于持久化记录。

`DownloadDB::insert_task(url, download_dir, filename)` 创建 `queued` 记录并返回稳定 `task_id`。后续进度、完成、失败、取消和摘要校验写入均以该 ID 定位；状态更新受当前状态约束，终态不能被迟到的进度覆盖。
