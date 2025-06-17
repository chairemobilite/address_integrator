use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::env;
use std::time::Duration;

/// Get test database connection pool
/// Sets TEST_MODE=true to ensure all database connections use test configuration
pub async fn get_test_pool() -> Pool<Postgres> {
    // Ensure TEST_MODE is set for this test session
    env::set_var("TEST_MODE", "true");

    let database_url = {
        let host = config::get_env_value("DB_HOST", "localhost");
        let port = config::get_env_value("DB_PORT", "5432");
        let user = config::get_env_value("DB_USER", "postgres");
        let password = config::get_env_value("DB_PASSWORD", "");
        let db_name = config::get_env_value("DB_NAME", "address_integrator_test");

        format!(
            "postgres://{}:{}@{}:{}/{}",
            user, password, host, port, db_name
        )
    };

    // Note: We intentionally leave TEST_MODE=true set for the duration of integration tests
    // This will be cleaned up when the test process ends

    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&database_url)
        .await
        .expect("Failed to connect to test database")
}

/// Macro to skip test if integration tests are disabled
#[macro_export]
macro_rules! skip_if_no_integration_tests {
    () => {
        if shared::config::get_env_value("RUN_INTEGRATION_TESTS", "false") != "true" {
            println!("Skipping integration test - set RUN_INTEGRATION_TESTS=true to enable");
            return;
        }
    };
}
