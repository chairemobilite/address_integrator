/// Macro to skip test if integration tests are disabled
#[macro_export]
macro_rules! skip_if_no_integration_tests {
    () => {
        // Only run if RUN_INTEGRATION_TESTS=true
        // The original logic was inverted - it was skipping when RUN_INTEGRATION_TESTS was anything but "true"
        // Now it correctly skips when RUN_INTEGRATION_TESTS is not "true"
        if std::env::var("RUN_INTEGRATION_TESTS")
            .map(|val| val != "true")
            .unwrap_or(true)
        {
            println!("Skipping integration test (set RUN_INTEGRATION_TESTS=true to run)");
            return;
        }
    };
}

/// Helper function to create a database connection pool for tests
/// This creates a new pool each time, avoiding the singleton pattern
/// that can cause issues with tests that close the pool
#[allow(dead_code)]
pub async fn create_test_pool() -> sqlx::Pool<sqlx::Postgres> {
    // Ensure we're in test mode
    std::env::set_var("TEST_MODE", "true");

    // Build connection string for test database
    let host = shared::config::get_env_value("DB_HOST", "localhost");
    let port = shared::config::get_env_value("DB_PORT", "5432");
    let user = shared::config::get_env_value("DB_USER", "postgres");
    let password = shared::config::get_env_value("DB_PASSWORD", "postgres");
    let db_name = shared::config::get_env_value("DB_NAME", "postgres");

    let database_url = format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    );

    println!("🔌 Creating test database pool");
    println!(
        "🔄 Using database URL: {}",
        database_url.replace(&password, "********")
    );

    // Connect to the test database with increased limits for tests
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&database_url)
        .await
        .expect("Failed to create test database connection pool")
}

/// Helper function to create a database connection pool for production use
/// This creates a new pool each time, avoiding the singleton pattern
/// that can cause issues with tests that close the pool
#[allow(dead_code)]
pub async fn create_production_pool() -> sqlx::Pool<sqlx::Postgres> {
    // Build connection string for production database
    let host = shared::config::get_env_value("DB_HOST", "localhost");
    let port = shared::config::get_env_value("DB_PORT", "5432");
    let user = shared::config::get_env_value("DB_USER", "postgres");
    let password = shared::config::get_env_value("DB_PASSWORD", "postgres");
    let db_name = shared::config::get_env_value("DB_NAME", "postgres");

    let database_url = format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    );

    println!("🔌 Creating production database pool");
    println!(
        "🔄 Using database URL: {}",
        database_url.replace(&password, "********")
    );

    // Connect to the production database
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&database_url)
        .await
        .expect("Failed to create production database connection pool")
}
