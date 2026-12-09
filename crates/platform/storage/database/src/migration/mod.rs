//! Versioned SQL migration runner.
//!
//! Migration files live under `crates/platform/storage/database/migrations/{sqlite,postgres}/`
//! and are embedded at compile time via `include_str!`.
//!
//! Each migration is run exactly once per database.  Applied versions are
//! tracked in the `_schema_migrations` table (created automatically on first
//! run).  All migration SQL is written to be idempotent so that existing
//! databases which pre-date the migration framework are upgraded safely.

mod sqlite_0017;
mod sqlite_0019;
mod sqlite_0021;

use crate::{Database, DatabaseError, Result};
use std::time::{SystemTime, UNIX_EPOCH};

fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A single versioned migration (version identifier + SQL text).
struct Migration {
    version: &'static str,
    sql: &'static str,
}

// ---------------------------------------------------------------------------
// Migration catalogue — SQLite dialect
// ---------------------------------------------------------------------------

// 两种数据库共用标准 DDL；迁移运行器负责版本登记和重复列兼容。
const MODEL_DOWNLOAD_IDENTITY: &str = "ALTER TABLE sys_downloads ADD COLUMN model TEXT;
ALTER TABLE sys_downloads ADD COLUMN source TEXT;
ALTER TABLE sys_downloads ADD COLUMN revision TEXT;
ALTER TABLE sys_downloads ADD COLUMN variant_id TEXT;
ALTER TABLE sys_downloads ADD COLUMN artifact_uri TEXT;
ALTER TABLE sys_downloads ADD COLUMN checksum TEXT;
ALTER TABLE sys_downloads ADD COLUMN actual_sha256 TEXT;
CREATE INDEX IF NOT EXISTS idx_sys_downloads_model_identity ON sys_downloads(model, source, revision, variant_id, checksum);";

const MIGRATIONS_SQLITE: &[Migration] = &[
    Migration {
        version: "0001_initial_schema",
        sql: include_str!("../../migrations/sqlite/0001_initial_schema.sql"),
    },
    Migration {
        version: "0002_alter_channels_add_columns",
        sql: include_str!("../../migrations/sqlite/0002_alter_channels_add_columns.sql"),
    },
    Migration {
        version: "0003_alter_router_logs_add_columns",
        sql: include_str!("../../migrations/sqlite/0003_alter_router_logs_add_columns.sql"),
    },
    Migration {
        version: "0004_alter_router_logs_add_cost_columns",
        sql: include_str!("../../migrations/sqlite/0004_alter_router_logs_add_cost_columns.sql"),
    },
    Migration {
        version: "0005_alter_prices_add_multimodal",
        sql: include_str!("../../migrations/sqlite/0005_alter_prices_add_multimodal.sql"),
    },
    Migration {
        version: "0006_alter_users_add_currency_balance",
        sql: include_str!("../../migrations/sqlite/0006_alter_users_add_currency_balance.sql"),
    },
    Migration {
        version: "0007_alter_tiered_pricing_add_columns",
        sql: include_str!("../../migrations/sqlite/0007_alter_tiered_pricing_add_columns.sql"),
    },
    Migration {
        version: "0008_alter_prices_add_extended",
        sql: include_str!("../../migrations/sqlite/0008_alter_prices_add_extended.sql"),
    },
    Migration {
        version: "0009_router_tables",
        sql: include_str!("../../migrations/sqlite/0009_router_tables.sql"),
    },
    Migration {
        version: "0010_rename_tables",
        sql: include_str!("../../migrations/sqlite/0010_rename_tables.sql"),
    },
    Migration {
        version: "0011_alter_router_mvp_columns",
        sql: include_str!("../../migrations/sqlite/0011_alter_router_mvp_columns.sql"),
    },
    Migration {
        version: "0012_password_reset_and_google_id",
        sql: include_str!("../../migrations/sqlite/0012_password_reset_and_google_id.sql"),
    },
    Migration {
        version: "0013_alter_router_logs_add_cost_status",
        sql: include_str!("../../migrations/sqlite/0013_alter_router_logs_add_cost_status.sql"),
    },
    Migration {
        version: "0014_alter_router_logs_add_error_type",
        sql: include_str!("../../migrations/sqlite/0014_alter_router_logs_add_error_type.sql"),
    },
    Migration {
        version: "0015_monthly_quota",
        sql: include_str!("../../migrations/sqlite/0015_monthly_quota.sql"),
    },
    Migration {
        version: "0016_token_rotation",
        sql: include_str!("../../migrations/sqlite/0016_token_rotation.sql"),
    },
    Migration {
        version: "0017_fix_bool_columns",
        sql: include_str!("../../migrations/sqlite/0017_fix_bool_columns.sql"),
    },
    Migration {
        version: "0018_router_request_logs",
        sql: include_str!("../../migrations/sqlite/0018_router_request_logs.sql"),
    },
    Migration {
        version: "0019_download_stable_identity",
        sql: include_str!("../../migrations/sqlite/0019_download_stable_identity.sql"),
    },
    Migration {
        version: "0020_download_model_identity",
        sql: MODEL_DOWNLOAD_IDENTITY,
    },
    Migration {
        version: "0020_local_model_deployments",
        sql: include_str!("../../migrations/sqlite/0020_local_model_deployments.sql"),
    },
    Migration {
        version: "0021_exquisite_download",
        sql: include_str!("../../migrations/sqlite/0021_exquisite_download.sql"),
    },
];

// ---------------------------------------------------------------------------
// Migration catalogue — PostgreSQL dialect
// ---------------------------------------------------------------------------

const MIGRATIONS_POSTGRES: &[Migration] = &[
    Migration {
        version: "0001_initial_schema",
        sql: include_str!("../../migrations/postgres/0001_initial_schema.sql"),
    },
    Migration {
        version: "0002_alter_channels_add_columns",
        sql: include_str!("../../migrations/postgres/0002_alter_channels_add_columns.sql"),
    },
    Migration {
        version: "0003_alter_router_logs_add_columns",
        sql: include_str!("../../migrations/postgres/0003_alter_router_logs_add_columns.sql"),
    },
    Migration {
        version: "0004_alter_router_logs_add_cost_columns",
        sql: include_str!("../../migrations/postgres/0004_alter_router_logs_add_cost_columns.sql"),
    },
    Migration {
        version: "0005_alter_prices_add_multimodal",
        sql: include_str!("../../migrations/postgres/0005_alter_prices_add_multimodal.sql"),
    },
    Migration {
        version: "0006_alter_users_add_currency_balance",
        sql: include_str!("../../migrations/postgres/0006_alter_users_add_currency_balance.sql"),
    },
    Migration {
        version: "0007_alter_tiered_pricing_add_columns",
        sql: include_str!("../../migrations/postgres/0007_alter_tiered_pricing_add_columns.sql"),
    },
    Migration {
        version: "0008_alter_prices_add_extended",
        sql: include_str!("../../migrations/postgres/0008_alter_prices_add_extended.sql"),
    },
    Migration {
        version: "0009_router_tables",
        sql: include_str!("../../migrations/postgres/0009_router_tables.sql"),
    },
    Migration {
        version: "0010_rename_tables",
        sql: include_str!("../../migrations/postgres/0010_rename_tables.sql"),
    },
    Migration {
        version: "0011_alter_router_mvp_columns",
        sql: include_str!("../../migrations/postgres/0011_alter_router_mvp_columns.sql"),
    },
    Migration {
        version: "0012_password_reset_and_google_id",
        sql: include_str!("../../migrations/postgres/0012_password_reset_and_google_id.sql"),
    },
    Migration {
        version: "0013_alter_router_logs_add_cost_status",
        sql: include_str!("../../migrations/postgres/0013_alter_router_logs_add_cost_status.sql"),
    },
    Migration {
        version: "0014_alter_router_logs_add_error_type",
        sql: include_str!("../../migrations/postgres/0014_alter_router_logs_add_error_type.sql"),
    },
    Migration {
        version: "0015_monthly_quota",
        sql: include_str!("../../migrations/postgres/0015_monthly_quota.sql"),
    },
    Migration {
        version: "0016_token_rotation",
        sql: include_str!("../../migrations/postgres/0016_token_rotation.sql"),
    },
    Migration {
        version: "0017_fix_bool_columns",
        sql: include_str!("../../migrations/postgres/0017_fix_bool_columns.sql"),
    },
    Migration {
        version: "0018_router_request_logs",
        sql: include_str!("../../migrations/postgres/0018_router_request_logs.sql"),
    },
    Migration {
        version: "0019_download_stable_identity",
        sql: include_str!("../../migrations/postgres/0019_download_stable_identity.sql"),
    },
    Migration {
        version: "0020_download_model_identity",
        sql: MODEL_DOWNLOAD_IDENTITY,
    },
    Migration {
        version: "0020_local_model_deployments",
        sql: include_str!("../../migrations/postgres/0020_local_model_deployments.sql"),
    },
    Migration {
        version: "0021_exquisite_download",
        sql: include_str!("../../migrations/postgres/0021_exquisite_download.sql"),
    },
];

/// Convert a migration file into executable statements.
///
/// Full-line SQL comments are removed **before** splitting on semicolons. Doing
/// this in the opposite order is unsafe: a comment such as
/// `-- reserved keyword; quoted in PostgreSQL` becomes two segments, and the
/// second segment no longer starts with `--`, so it is accidentally executed as
/// SQL. Migration 0001 contains exactly that shape.
fn migration_statements(sql: &str) -> Vec<String> {
    let executable_sql = sql
        .lines()
        .filter(|line| !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");

    executable_sql
        .split(';')
        .map(str::trim)
        .filter(|statement| !statement.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

// ---------------------------------------------------------------------------
// Runner
// ---------------------------------------------------------------------------

pub struct MigrationRunner;

impl MigrationRunner {
    /// Apply all pending migrations for the connected database.
    ///
    /// # Idempotency
    /// - `CREATE TABLE IF NOT EXISTS` / `CREATE INDEX IF NOT EXISTS` — safe to
    ///   re-run.
    /// - `ALTER TABLE … ADD COLUMN` on SQLite does not support `IF NOT EXISTS`.
    ///   The runner swallows "duplicate column" and "already exists" errors so
    ///   that upgrading a database which already has the column is a no-op.
    /// - PostgreSQL uses `ADD COLUMN IF NOT EXISTS`, so no errors are expected.
    pub async fn run(db: &Database) -> Result<()> {
        let pool = db.get_connection()?.pool();
        let kind = db.kind();

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS _schema_migrations (\
                version TEXT PRIMARY KEY, \
                applied_at INTEGER NOT NULL\
            )",
        )
        .execute(pool)
        .await?;

        let migrations: &[Migration] = if kind == "postgres" {
            MIGRATIONS_POSTGRES
        } else {
            MIGRATIONS_SQLITE
        };

        for migration in migrations {
            if Self::is_applied(pool, migration.version, &kind).await? {
                continue;
            }

            if migration.version == "0021_exquisite_download" {
                apply_download_migration(pool, migration, &kind).await?;
                continue;
            } else if migration.version == "0017_fix_bool_columns" && kind == "sqlite" {
                sqlite_0017::apply(pool).await?;
            } else if migration.version == "0019_download_stable_identity" && kind == "sqlite" {
                sqlite_0019::apply(pool).await?;
            } else {
                Self::apply_sql(pool, migration).await?;
            }

            Self::mark_applied(pool, migration.version, &kind).await?;
        }

        Ok(())
    }

    async fn is_applied(pool: &sqlx::AnyPool, version: &str, kind: &str) -> Result<bool> {
        let count: i64 = if kind == "postgres" {
            sqlx::query_scalar("SELECT COUNT(*) FROM _schema_migrations WHERE version = $1")
                .bind(version)
                .fetch_one(pool)
                .await?
        } else {
            sqlx::query_scalar("SELECT COUNT(*) FROM _schema_migrations WHERE version = ?")
                .bind(version)
                .fetch_one(pool)
                .await?
        };
        Ok(count > 0)
    }

    /// Execute every SQL statement in the migration file.
    async fn apply_sql(pool: &sqlx::AnyPool, migration: &Migration) -> Result<()> {
        for stmt in migration_statements(migration.sql) {
            if let Err(e) = sqlx::query(&stmt).execute(pool).await {
                let msg = e.to_string().to_lowercase();
                if msg.contains("duplicate column")
                    || msg.contains("already has a column named")
                    || msg.contains("already exists")
                {
                    // Expected: migration was partially or fully applied before
                    // the tracking table existed.
                } else {
                    return Err(DatabaseError::Migration(format!(
                        "migration '{}' failed: {}",
                        migration.version, e
                    )));
                }
            }
        }

        Ok(())
    }

    async fn mark_applied(pool: &sqlx::AnyPool, version: &str, kind: &str) -> Result<()> {
        let now = current_timestamp();
        if kind == "postgres" {
            sqlx::query("INSERT INTO _schema_migrations (version, applied_at) VALUES ($1, $2)")
                .bind(version)
                .bind(now)
                .execute(pool)
                .await?;
        } else {
            sqlx::query("INSERT INTO _schema_migrations (version, applied_at) VALUES (?, ?)")
                .bind(version)
                .bind(now)
                .execute(pool)
                .await?;
        }
        Ok(())
    }
}

// 让下载表 DDL 与版本登记共用失败边界，避免失败迁移被误记为已完成。
#[tracing::instrument(
    skip(pool, migration),
    fields(migration = migration.version, database_kind = kind),
    err
)]
async fn apply_download_migration(
    pool: &sqlx::AnyPool,
    migration: &Migration,
    kind: &str,
) -> Result<()> {
    tracing::info!(
        migration = migration.version,
        database_kind = kind,
        "开始迁移下载任务表"
    );

    apply_download_migration_steps(pool, migration, kind).await?;
    tracing::info!(
        migration = migration.version,
        database_kind = kind,
        "下载任务表迁移完成"
    );
    Ok(())
}

async fn apply_download_migration_steps(
    pool: &sqlx::AnyPool,
    migration: &Migration,
    kind: &str,
) -> Result<()> {
    if kind == "sqlite" {
        sqlite_0021::apply(pool).await?;
    } else {
        MigrationRunner::apply_sql(pool, migration).await?;
    }
    MigrationRunner::mark_applied(pool, migration.version, kind).await
}

#[cfg(test)]
mod tests {
    use super::migration_statements;

    #[test]
    fn comment_semicolons_never_become_executable_sql() {
        let statements = migration_statements(
            "-- group is a reserved keyword; quoted with double-quotes for PostgreSQL.\n\
             CREATE TABLE example (id BIGINT);\n\
             -- another comment; still not SQL\n\
             INSERT INTO example (id) VALUES (1);",
        );

        assert_eq!(
            statements,
            vec![
                "CREATE TABLE example (id BIGINT)".to_string(),
                "INSERT INTO example (id) VALUES (1)".to_string()
            ]
        );
        assert!(statements
            .iter()
            .all(|statement| !statement.contains("double-quotes")));
    }

    #[test]
    fn blank_segments_and_comment_only_files_produce_no_statements() {
        assert!(migration_statements("-- comment; only\n; ;\n-- another").is_empty());
    }
}

#[cfg(test)]
mod local_deployments_tests;
