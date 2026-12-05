-- 将旧 URI 数组中的首个 HTTP(S) 来源提取为稳定 url 字段。
UPDATE sys_downloads
SET url = COALESCE(
        NULLIF(BTRIM(url), ''),
        NULLIF(substring(uris FROM '"(https?://[^"]+)"'), ''),
        CASE
            WHEN BTRIM(uris) LIKE 'http://%' OR BTRIM(uris) LIKE 'https://%'
                THEN BTRIM(uris)
            ELSE ''
        END
    ),
    download_dir = COALESCE(download_dir, ''),
    filename = COALESCE(filename, '');

-- 未完成执行器任务不能跨重启恢复；摘要待验证记录仍可由 Node 重新校验。
UPDATE sys_downloads
SET status = CASE lower(BTRIM(status))
        WHEN 'pending' THEN 'queued'
        WHEN 'queued' THEN 'queued'
        WHEN 'active' THEN 'failed'
        WHEN 'waiting' THEN 'failed'
        WHEN 'paused' THEN 'failed'
        WHEN 'downloading' THEN 'failed'
        WHEN 'verifying' THEN 'verifying'
        WHEN 'completed' THEN CASE
            WHEN checksum IS NULL OR BTRIM(checksum) = '' THEN 'succeeded'
            WHEN actual_sha256 = checksum THEN 'succeeded'
            WHEN actual_sha256 IS NULL THEN 'verifying'
            ELSE 'failed'
        END
        WHEN 'complete' THEN CASE
            WHEN checksum IS NULL OR BTRIM(checksum) = '' THEN 'succeeded'
            WHEN actual_sha256 = checksum THEN 'succeeded'
            WHEN actual_sha256 IS NULL THEN 'verifying'
            ELSE 'failed'
        END
        WHEN 'succeeded' THEN 'succeeded'
        WHEN 'failed' THEN 'failed'
        WHEN 'error' THEN 'failed'
        WHEN 'cancelled' THEN 'cancelled'
        WHEN 'canceled' THEN 'cancelled'
        WHEN 'removed' THEN 'cancelled'
        ELSE 'failed'
    END,
    error = CASE
        WHEN lower(BTRIM(status)) IN ('active', 'waiting', 'paused', 'downloading') THEN
            concat_ws('；', NULLIF(error, ''), '任务在迁移时尚未完成；迁移后不会自动恢复')
        WHEN lower(BTRIM(status)) IN ('completed', 'complete')
             AND checksum IS NOT NULL AND BTRIM(checksum) <> ''
             AND actual_sha256 IS NOT NULL AND actual_sha256 <> checksum THEN
            concat_ws('；', NULLIF(error, ''), '历史下载摘要不匹配')
        WHEN lower(BTRIM(status)) NOT IN (
            'pending', 'queued', 'active', 'waiting', 'paused', 'downloading',
            'verifying', 'completed', 'complete', 'succeeded', 'failed', 'error',
            'cancelled', 'canceled', 'removed'
        ) THEN concat_ws('；', NULLIF(error, ''), '无法识别旧下载状态')
        ELSE error
    END;

DROP INDEX IF EXISTS idx_sys_downloads_gid;
ALTER TABLE sys_downloads DROP COLUMN IF EXISTS gid;
ALTER TABLE sys_downloads DROP COLUMN IF EXISTS uris;
ALTER TABLE sys_downloads DROP COLUMN IF EXISTS connections;
ALTER TABLE sys_downloads DROP COLUMN IF EXISTS split;

ALTER TABLE sys_downloads ALTER COLUMN url SET NOT NULL;
ALTER TABLE sys_downloads ALTER COLUMN download_dir SET NOT NULL;
ALTER TABLE sys_downloads ALTER COLUMN filename SET NOT NULL;
ALTER TABLE sys_downloads ADD CONSTRAINT sys_downloads_status_check
    CHECK (status IN ('queued', 'downloading', 'verifying', 'succeeded', 'failed', 'cancelled'));
CREATE INDEX IF NOT EXISTS idx_sys_downloads_status ON sys_downloads(status);
CREATE INDEX IF NOT EXISTS idx_sys_downloads_created_at ON sys_downloads(created_at);
CREATE INDEX IF NOT EXISTS idx_sys_downloads_model_identity
    ON sys_downloads(model, source, revision, variant_id, checksum);
