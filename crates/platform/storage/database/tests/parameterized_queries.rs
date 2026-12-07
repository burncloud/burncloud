use burncloud_database::{create_database_with_url, sqlite_url, Database};
use sqlx::{ConnectOptions, Executor, Row};
use std::{error::Error, io, str::FromStr, time::SystemTime};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

async fn exercise_parameterized_queries(database: &Database) -> TestResult {
    database
        .execute_query(
            "CREATE TABLE parameterized_probe (id TEXT PRIMARY KEY, value TEXT NOT NULL)",
        )
        .await?;

    for (id, value) in [("1", "first"), ("2", "second")] {
        let result = database
            .execute_query_with_params(
                "INSERT INTO parameterized_probe (id, value) VALUES (?, ?)",
                vec![id.to_string(), value.to_string()],
            )
            .await?;
        assert_eq!(result.rows_affected(), 1);
    }

    let rows = database
        .query_with_params(
            "SELECT value FROM parameterized_probe WHERE id = ?",
            vec!["1".to_string()],
        )
        .await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].try_get::<String, _>("value")?, "first");

    let optional = database
        .fetch_optional_with_params::<(String,)>(
            "SELECT value FROM parameterized_probe WHERE id = ?",
            vec!["2".to_string()],
        )
        .await?;
    assert_eq!(optional, Some(("second".to_string(),)));

    let values = database
        .fetch_all_with_params::<(String,)>(
            "SELECT value FROM parameterized_probe WHERE id >= ? ORDER BY id",
            vec!["1".to_string()],
        )
        .await?;
    assert_eq!(
        values,
        vec![("first".to_string(),), ("second".to_string(),)]
    );
    Ok(())
}

#[tokio::test]
async fn sqlite_parameterized_query_methods_bind_values() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("parameterized.sqlite");
    let url = sqlite_url(
        &path.to_string_lossy().replace('\\', "/"),
        cfg!(windows),
        true,
    );
    let database = create_database_with_url(&url).await?;
    exercise_parameterized_queries(&database).await?;
    database.close().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "需要 BURNCLOUD_TEST_POSTGRES_URL 和建库权限；创建并删除独立测试库"]
async fn postgres_parameterized_query_methods_bind_values() -> TestResult {
    let url = std::env::var("BURNCLOUD_TEST_POSTGRES_URL")?;
    let options = sqlx::postgres::PgConnectOptions::from_str(&url)?;
    let name = format!(
        "bc_parameters_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_nanos()
    );
    let mut admin = options.connect().await?;
    admin
        .execute(format!("CREATE DATABASE {name}").as_str())
        .await?;

    let target = options.database(&name).to_url_lossy().to_string();
    let database_result: TestResult = async {
        let database = create_database_with_url(&target).await?;
        let test_result = exercise_parameterized_queries(&database).await;
        let close_result = database.close().await;
        match (test_result, close_result) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) => Err(error),
            (Ok(()), Err(error)) => Err(error.into()),
            (Err(error), Err(close_error)) => Err(io::Error::other(format!(
                "parameterized query test failed: {error}; database close failed: {close_error}"
            ))
            .into()),
        }
    }
    .await;
    let cleanup_result = admin
        .execute(format!("DROP DATABASE {name} WITH (FORCE)").as_str())
        .await;

    match (database_result, cleanup_result) {
        (Ok(()), Ok(_)) => Ok(()),
        (Err(error), Ok(_)) => Err(error),
        (Ok(()), Err(error)) => Err(error.into()),
        (Err(error), Err(cleanup_error)) => Err(io::Error::other(format!(
            "parameterized query test failed: {error}; database cleanup failed: {cleanup_error}"
        ))
        .into()),
    }
}
