use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::time::Duration;

/// Get test database connection pool
/// Uses separate environment variables for test database configuration
pub async fn get_test_pool() -> Pool<Postgres> {
    let database_url = {
        let host = config::get_env_value("TEST_DB_HOST", "localhost");
        let port = config::get_env_value("TEST_DB_PORT", "5432");
        let user = config::get_env_value("TEST_DB_USER", "postgres");
        let password = config::get_env_value("TEST_DB_PASSWORD", "");
        let db_name = config::get_env_value("TEST_DB_NAME", "address_integrator_test");

        format!(
            "postgres://{}:{}@{}:{}/{}",
            user, password, host, port, db_name
        )
    };

    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&database_url)
        .await
        .expect("Failed to connect to test database")
}

/// Check if integration tests should run
/// This allows skipping integration tests when no test database is available
pub fn should_run_integration_tests() -> bool {
    config::get_env_value("RUN_INTEGRATION_TESTS", "false") == "true"
}

/// Macro to skip test if integration tests are disabled
#[macro_export]
macro_rules! skip_if_no_integration_tests {
    () => {
        if !common::should_run_integration_tests() {
            println!("Skipping integration test - set RUN_INTEGRATION_TESTS=true to enable");
            return;
        }
    };
}
