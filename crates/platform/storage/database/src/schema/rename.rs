//! Table rename data migrations.
//!
//! Copies rows from legacy table names into the new canonical names created by
//! migration `0010_rename_tables`, then drops the old tables.
//!
//! ## Rename order (conflict-safe)
//!
//! ```text
//! Step 1:  user_roles          → user_role_bindings   (frees name for step 2)
//! Step 2:  roles               → user_roles
//! Step 3:  users               → user_accounts
//! Step 4:  recharges           → user_recharges        (child FK to users dropped)
//! Step 5:  channels            → channel_providers
//! Step 6:  abilities           → channel_abilities
//! Step 7:  tokens              → user_api_keys
//! Step 8:  prices              → billing_prices
//! Step 9:  protocol_configs    → channel_protocol_configs
//! Step 10: tiered_pricing      → billing_tiered_prices
//! Step 11: exchange_rates      → billing_exchange_rates
//! Step 12: video_tasks         → router_video_tasks
//! Step 13: setting             → sys_settings
//! Step 14: downloads           → sys_downloads
//! Step 15: installations       → sys_installations
//! ```
//!
//! Steps 1–2 free the name `user_roles` before step 2 claims it.
//! Step 4 (recharges) is placed before step 3's DROP so that in PostgreSQL
//! the FK `recharges.user_id → users.id` is removed before `users` is dropped.
//!
//! ## Fresh install handling
//!
//! On fresh installs, `0010_rename_tables.sql` creates tables with canonical names
//! (e.g., `user_roles` for role definitions). The rename logic must detect this to
//! avoid dropping newly created tables. The detection works by checking if the
//! source and destination tables have no shared columns — if so, they are different
//! table types (e.g., new `user_roles` role table vs `user_role_bindings` binding table),
//! indicating the source was created by 0010, not a legacy table needing migration.

use crate::Result;
use sqlx::{AnyPool, Row};

/// Run all table rename data migrations in conflict-safe order.
pub(super) async fn migrate_table_renames(pool: &AnyPool, kind: &str) -> Result<()> {
    // Step 1–3: user_ domain — must follow the conflict-safe ordering above.
    copy_and_drop(pool, kind, "user_roles", "user_role_bindings").await?;
    copy_and_drop(pool, kind, "roles", "user_roles").await?;
    // Recharges (step 4) comes *before* users (step 3) to avoid a FK violation
    // in PostgreSQL when dropping `users` while `recharges.user_id` still
    // references it.
    copy_and_drop(pool, kind, "recharges", "user_recharges").await?;
    copy_and_drop(pool, kind, "users", "user_accounts").await?;

    // Steps 5–15: remaining tables (no inter-table name conflicts).
    copy_and_drop(pool, kind, "channels", "channel_providers").await?;
    copy_and_drop(pool, kind, "abilities", "channel_abilities").await?;
    copy_and_drop(pool, kind, "tokens", "user_api_keys").await?;
    copy_and_drop(pool, kind, "prices", "billing_prices").await?;
    copy_and_drop(pool, kind, "protocol_configs", "channel_protocol_configs").await?;
    copy_and_drop(pool, kind, "tiered_pricing", "billing_tiered_prices").await?;
    copy_and_drop(pool, kind, "exchange_rates", "billing_exchange_rates").await?;
    copy_and_drop(pool, kind, "video_tasks", "router_video_tasks").await?;
    copy_and_drop(pool, kind, "setting", "sys_settings").await?;
    copy_legacy_downloads_and_drop(pool, kind).await?;
    copy_and_drop(pool, kind, "installations", "sys_installations").await?;

    Ok(())
}

/// Copy all rows from `old_table` into `new_table`, then drop `old_table`.
///
/// The function is a no-op when:
/// - `old_table` does not exist (migration already completed or never needed).
/// - `new_table` already contains rows (copy already ran; skip to avoid
///   duplicates, but still drop the old table if it remains).
/// - **Fresh install detection**: if `old_table` and `new_table` have no shared
///   columns, they are different table types (e.g., new `user_roles` role table
///   vs `user_role_bindings` binding table), indicating a fresh install where
///   `old_table` was created by 0010_rename_tables.sql, not a legacy table.
///
/// ## Column mismatch handling
///
/// Later migrations (e.g. `0011`) may add columns to the new table after it is
/// created by `0010_rename_tables`. Using `INSERT INTO new SELECT * FROM old`
/// would fail with a column-count mismatch in that situation and silently lose
/// the old rows. Instead, we introspect both tables, intersect their column
/// lists, and build an explicit `INSERT INTO new (cols) SELECT cols FROM old`.
///
/// The DROP uses `CASCADE` on PostgreSQL to release any FK constraints that
/// still point at the old table name.
async fn copy_and_drop(pool: &AnyPool, kind: &str, old_table: &str, new_table: &str) -> Result<()> {
    if !table_exists(pool, kind, old_table).await {
        return Ok(());
    }

    let old_cols = column_names(pool, kind, old_table).await;
    let new_cols = column_names(pool, kind, new_table).await;
    let shared = shared_columns(&old_cols, &new_cols);

    if shared.is_empty() {
        tracing::info!(
            "[Rename] Skipping {old_table} → {new_table}: no shared columns indicates fresh install (table created by 0010, not legacy)"
        );
        return Ok(());
    }

    copy_rows_if_destination_empty(pool, old_table, new_table, &shared).await?;
    drop_legacy_table(pool, kind, old_table).await?;
    Ok(())
}

async fn copy_legacy_downloads_and_drop(pool: &AnyPool, kind: &str) -> Result<()> {
    const OLD_TABLE: &str = "downloads";
    const NEW_TABLE: &str = "sys_downloads";

    if !table_exists(pool, kind, OLD_TABLE).await {
        return Ok(());
    }

    let old_columns = column_names(pool, kind, OLD_TABLE).await;
    let new_columns = column_names(pool, kind, NEW_TABLE).await;
    if shared_columns(&old_columns, &new_columns).is_empty() {
        tracing::info!(
            "[Rename] Skipping {OLD_TABLE} → {NEW_TABLE}: no shared columns indicates fresh install"
        );
        return Ok(());
    }

    copy_download_rows_if_destination_empty(pool, kind, &old_columns, &new_columns).await?;
    drop_legacy_table(pool, kind, OLD_TABLE).await?;
    Ok(())
}

async fn copy_download_rows_if_destination_empty(
    pool: &AnyPool,
    kind: &str,
    old_columns: &[String],
    new_columns: &[String],
) -> Result<()> {
    let new_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sys_downloads")
        .fetch_one(pool)
        .await?;
    if new_count != 0 {
        return Ok(());
    }

    let (target_columns, select_expressions) =
        download_copy_projection(kind, old_columns, new_columns);
    tracing::info!("[Rename] Migrating data: downloads → sys_downloads");
    let sql = format!(
        "INSERT INTO sys_downloads ({}) SELECT {} FROM downloads",
        target_columns
            .iter()
            .map(|column| quote_ident(column))
            .collect::<Vec<_>>()
            .join(", "),
        select_expressions.join(", ")
    );
    sqlx::query(&sql).execute(pool).await?;
    Ok(())
}

fn download_copy_projection(
    kind: &str,
    old_columns: &[String],
    new_columns: &[String],
) -> (Vec<String>, Vec<String>) {
    let shared = shared_columns(old_columns, new_columns);
    let mut target_columns = Vec::new();
    let mut select_expressions = Vec::new();
    let url_expression = download_url_expression(kind, old_columns);
    let status_expression = download_status_expression(old_columns);
    let error_expression = download_error_expression(old_columns);

    for column in &shared {
        let source = quote_ident(column);
        let expression = match column.to_ascii_lowercase().as_str() {
            "url" => url_expression.clone(),
            "status" => status_expression.clone(),
            "error" => error_expression.clone(),
            "download_dir" | "filename" => format!("COALESCE({source}, '')"),
            _ => source,
        };
        push_download_column(
            &mut target_columns,
            &mut select_expressions,
            column,
            expression,
        );
    }

    for (column, expression) in [
        ("url", url_expression),
        ("status", status_expression),
        ("error", error_expression),
        (
            "download_dir",
            if column_exists(old_columns, "download_dir") {
                format!("COALESCE({}, '')", quote_ident("download_dir"))
            } else {
                "''".to_owned()
            },
        ),
        (
            "filename",
            if column_exists(old_columns, "filename") {
                format!("COALESCE({}, '')", quote_ident("filename"))
            } else {
                "''".to_owned()
            },
        ),
    ] {
        if column_exists(new_columns, column) {
            push_download_column(
                &mut target_columns,
                &mut select_expressions,
                column,
                expression,
            );
        }
    }

    (target_columns, select_expressions)
}

fn download_url_expression(kind: &str, old_columns: &[String]) -> String {
    let uri_expression = if column_exists(old_columns, "uris") {
        let uris = quote_ident("uris");
        if kind == "postgres" {
            format!(
                "COALESCE(NULLIF(substring({uris} FROM '\"(https?://[^\"]+)\"'), ''), \
                 CASE WHEN lower(BTRIM({uris})) LIKE 'http://%' \
                 OR lower(BTRIM({uris})) LIKE 'https://%' \
                 THEN BTRIM({uris}) ELSE '' END)"
            )
        } else {
            format!(
                "CASE WHEN json_valid({uris}) THEN COALESCE(\
                 (SELECT TRIM(value) FROM json_each({uris}) \
                 WHERE lower(TRIM(value)) LIKE 'http://%' \
                 OR lower(TRIM(value)) LIKE 'https://%' LIMIT 1), '') \
                 WHEN lower(TRIM({uris})) LIKE 'http://%' \
                 OR lower(TRIM({uris})) LIKE 'https://%' THEN TRIM({uris}) ELSE '' END"
            )
        }
    } else {
        "''".to_owned()
    };

    if column_exists(old_columns, "url") {
        format!(
            "COALESCE(NULLIF(TRIM({}), ''), {uri_expression})",
            quote_ident("url")
        )
    } else {
        uri_expression
    }
}

fn download_status_expression(old_columns: &[String]) -> String {
    if !column_exists(old_columns, "status") {
        return "'failed'".to_owned();
    }

    let status = quote_ident("status");
    let completed_status = if column_exists(old_columns, "checksum") {
        let checksum = quote_ident("checksum");
        if column_exists(old_columns, "actual_sha256") {
            let actual = quote_ident("actual_sha256");
            format!(
                "CASE WHEN {checksum} IS NULL OR TRIM({checksum}) = '' THEN 'succeeded' \
                 WHEN {actual} IS NULL THEN 'verifying' \
                 WHEN {actual} = {checksum} THEN 'succeeded' ELSE 'failed' END"
            )
        } else {
            "'verifying'".to_owned()
        }
    } else {
        "'succeeded'".to_owned()
    };

    format!(
        "CASE lower(TRIM({status})) \
         WHEN 'pending' THEN 'queued' \
         WHEN 'queued' THEN 'queued' \
         WHEN 'active' THEN 'failed' \
         WHEN 'waiting' THEN 'failed' \
         WHEN 'paused' THEN 'failed' \
         WHEN 'downloading' THEN 'failed' \
         WHEN 'verifying' THEN 'verifying' \
         WHEN 'completed' THEN {completed_status} \
         WHEN 'complete' THEN {completed_status} \
         WHEN 'succeeded' THEN 'succeeded' \
         WHEN 'failed' THEN 'failed' \
         WHEN 'error' THEN 'failed' \
         WHEN 'cancelled' THEN 'cancelled' \
         WHEN 'canceled' THEN 'cancelled' \
         WHEN 'removed' THEN 'cancelled' \
         ELSE 'failed' END"
    )
}

fn download_error_expression(old_columns: &[String]) -> String {
    if !column_exists(old_columns, "status") {
        return if column_exists(old_columns, "error") {
            quote_ident("error")
        } else {
            "NULL".to_owned()
        };
    }

    let status = quote_ident("status");
    let old_error = if column_exists(old_columns, "error") {
        format!("COALESCE(NULLIF({}, '') || '；', '')", quote_ident("error"))
    } else {
        "''".to_owned()
    };
    let unfinished =
        format!("lower(TRIM({status})) IN ('active', 'waiting', 'paused', 'downloading')");
    let mismatch =
        if column_exists(old_columns, "checksum") && column_exists(old_columns, "actual_sha256") {
            let checksum = quote_ident("checksum");
            let actual = quote_ident("actual_sha256");
            format!(
                "lower(TRIM({status})) IN ('completed', 'complete') \
             AND {checksum} IS NOT NULL AND TRIM({checksum}) <> '' \
             AND {actual} IS NOT NULL AND {actual} <> {checksum}"
            )
        } else {
            "FALSE".to_owned()
        };
    let known_status = "('pending', 'queued', 'active', 'waiting', 'paused', \
        'downloading', 'verifying', 'completed', 'complete', 'succeeded', \
        'failed', 'error', 'cancelled', 'canceled', 'removed')";
    let unknown = format!("lower(TRIM({status})) NOT IN {known_status}");

    format!(
        "CASE WHEN {unfinished} THEN {old_error} || \
         '任务在迁移时尚未完成；迁移后不会自动恢复' \
         WHEN {mismatch} THEN {old_error} || '历史下载摘要不匹配' \
         WHEN {unknown} THEN {old_error} || '无法识别旧下载状态' \
         ELSE {} END",
        if column_exists(old_columns, "error") {
            quote_ident("error")
        } else {
            "NULL".to_owned()
        }
    )
}

fn push_download_column(
    target_columns: &mut Vec<String>,
    select_expressions: &mut Vec<String>,
    column: &str,
    expression: String,
) {
    if target_columns
        .iter()
        .any(|target| target.eq_ignore_ascii_case(column))
    {
        return;
    }
    target_columns.push(column.to_owned());
    select_expressions.push(expression);
}

fn column_exists(columns: &[String], name: &str) -> bool {
    columns
        .iter()
        .any(|column| column.eq_ignore_ascii_case(name))
}

fn shared_columns(old_cols: &[String], new_cols: &[String]) -> Vec<String> {
    old_cols
        .iter()
        .filter(|column| {
            new_cols
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(column))
        })
        .cloned()
        .collect()
}

async fn copy_rows_if_destination_empty(
    pool: &AnyPool,
    old_table: &str,
    new_table: &str,
    shared: &[String],
) -> Result<()> {
    let new_count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {new_table}"))
        .fetch_one(pool)
        .await?;

    if new_count != 0 {
        return Ok(());
    }

    tracing::info!("[Rename] Migrating data: {old_table} → {new_table}");
    let col_list = shared
        .iter()
        .map(|column| quote_ident(column))
        .collect::<Vec<_>>()
        .join(", ");
    let insert_sql =
        format!("INSERT INTO {new_table} ({col_list}) SELECT {col_list} FROM {old_table}");
    sqlx::query(&insert_sql).execute(pool).await?;
    Ok(())
}

async fn drop_legacy_table(pool: &AnyPool, kind: &str, old_table: &str) -> Result<()> {
    let drop_sql = if kind == "postgres" {
        format!("DROP TABLE IF EXISTS {old_table} CASCADE")
    } else {
        format!("DROP TABLE IF EXISTS {old_table}")
    };
    sqlx::query(&drop_sql).execute(pool).await?;
    Ok(())
}

/// Returns `true` if `table_name` exists in the connected database.
async fn table_exists(pool: &AnyPool, kind: &str, table_name: &str) -> bool {
    let count: i64 = if kind == "sqlite" {
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
            .bind(table_name)
            .fetch_one(pool)
            .await
            .unwrap_or(0)
    } else {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.tables \
             WHERE table_schema = 'public' AND table_name = $1",
        )
        .bind(table_name)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    };
    count > 0
}

/// Return the column names of `table_name`, in declaration order.
///
/// Returns an empty vector on error so the caller can decide to skip.
async fn column_names(pool: &AnyPool, kind: &str, table_name: &str) -> Vec<String> {
    if kind == "sqlite" {
        // `PRAGMA table_info` returns rows with columns (cid, name, type,
        // notnull, dflt_value, pk). SQLite does not allow binding the table
        // name, so splice it in after stripping any quoting characters to
        // prevent injection.
        let safe = table_name.replace(['"', '\'', '`', ';'], "");
        let rows = match sqlx::query(&format!("PRAGMA table_info({safe})"))
            .fetch_all(pool)
            .await
        {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        rows.into_iter()
            .filter_map(|row| row.try_get::<String, _>("name").ok())
            .collect()
    } else {
        sqlx::query_scalar(
            "SELECT column_name FROM information_schema.columns \
             WHERE table_schema = 'public' AND table_name = $1 \
             ORDER BY ordinal_position",
        )
        .bind(table_name)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }
}

/// Quote a column identifier for use in `INSERT INTO … (cols) SELECT cols FROM …`.
/// Uses double quotes (ANSI standard); both SQLite and PostgreSQL accept them.
fn quote_ident(ident: &str) -> String {
    let escaped = ident.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn copy_failure_preserves_legacy_table() {
        let outcome = verify_copy_failure_preserves_legacy_table().await;
        assert!(outcome.is_ok(), "{outcome:?}");
    }

    async fn verify_copy_failure_preserves_legacy_table() -> TestResult {
        sqlx::any::install_default_drivers();
        let pool = sqlx::any::AnyPoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;

        sqlx::query("CREATE TABLE legacy_items (id INTEGER PRIMARY KEY)")
            .execute(&pool)
            .await?;
        sqlx::query(
            "CREATE TABLE canonical_items (id INTEGER PRIMARY KEY, required_value TEXT NOT NULL)",
        )
        .execute(&pool)
        .await?;
        sqlx::query("INSERT INTO legacy_items (id) VALUES (1)")
            .execute(&pool)
            .await?;

        if copy_and_drop(&pool, "sqlite", "legacy_items", "canonical_items")
            .await
            .is_ok()
        {
            return Err(std::io::Error::other(
                "copy must fail when the destination has an unsatisfied NOT NULL column",
            )
            .into());
        }

        let legacy_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='legacy_items'",
        )
        .fetch_one(&pool)
        .await?;
        if legacy_count != 1 {
            return Err(std::io::Error::other(
                "legacy table must be preserved when copying rows fails",
            )
            .into());
        }

        pool.close().await;
        Ok(())
    }
}
