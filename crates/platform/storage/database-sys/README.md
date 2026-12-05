# 系统数据库门面

`burncloud-database-sys` 提供设置、安装和下载记录的数据库门面。`SysDownload` 以稳定数据库 `id` 标识下载任务，保存来源、目标、进度、统一状态、错误、完成路径与模型工件身份。

下载状态使用 `queued`、`downloading`、`verifying`、`succeeded`、`failed` 和 `cancelled`。执行器的运行期 ID 不属于持久化记录。
