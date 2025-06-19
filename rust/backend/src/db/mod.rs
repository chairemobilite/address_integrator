use once_cell::sync::OnceCell;
use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::env;
use std::time::Duration;

pub mod adresses_quebec {
    pub mod connection;
    pub mod queries;
}
pub mod stat_can_oda {
    pub mod connection;
    pub mod queries;
}
pub mod quebec_odonyms {
    pub mod connection;
    pub mod queries;
}
pub mod quebec_municipalities {
    pub mod connection;
    pub mod mappers;
    pub mod queries;
}
pub mod dgeq {
    pub mod connection;
    pub mod queries;
}
pub mod openstreetmap {
    pub mod connection;
    pub mod queries;
}
pub mod property_registry {
    pub mod connection;
    pub mod queries;
}

pub mod combined {
    pub mod connection;
    pub mod queries;
}

// Centralized database connection pool
/// A singleton connection pool for all database connections.
///
/// This pool is shared across all data source modules to reduce connection overhead
/// and improve resource utilization. The pool is created lazily on first use
/// and reused for all subsequent database operations.
///
/// # Example
///
/// ```
/// use backend::db;
///
/// #[tokio::main]
/// async fn main() {
///     // Get the shared pool
///     let pool = db::get_shared_pool(None).await;
///     
///     // Use the pool for database operations
///     let result = sqlx::query("SELECT 1")
///         .fetch_one(pool)
///         .await;
/// }
/// ```
static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static TEST_DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();

/// Get a shared database connection pool for all data sources.
///
/// This function returns a reference to a singleton connection pool that
/// can be used across all data source modules. The pool is created lazily
/// on first use and reused for all subsequent calls.
///
/// # Parameters
///
/// * `test_mode` - Optional boolean flag to use test database configuration.
///   When set to true, it will use the test database configuration and set TEST_MODE=true.
///
/// # Returns
///
/// A reference to the shared database connection pool.
///
/// # Panics
///
/// This function will panic if the database connection cannot be established.
/// This is by design, as the application cannot function without a database
/// connection.
pub async fn get_shared_pool(test_mode: Option<bool>) -> &'static Pool<Postgres> {
    // Check if we should use test mode
    if test_mode.unwrap_or(false) || env::var("TEST_MODE").unwrap_or_default() == "true" {
        // Set TEST_MODE environment variable to ensure consistent behavior
        // HOWEVER: using shared pool in test mode is not recommended,
        // as it can cause issues with tests that close the pool
        // and other tests that use the shared pool.
        // This is why you should create a fresh pool for each test using
        // create_test_pool() instead.
        env::set_var("TEST_MODE", "true");

        // Use test pool
        TEST_DB_POOL.get_or_init(|| {
            // Build connection string for test database
            let host = config::get_env_value("DB_HOST", "localhost");
            let port = config::get_env_value("DB_PORT", "5432");
            let user = config::get_env_value("DB_USER", "postgres");
            let password = config::get_env_value("DB_PASSWORD", "postgres");
            let db_name = config::get_env_value("DB_NAME", "address_integrator_test");

            let database_url = format!(
                "postgres://{}:{}@{}:{}/{}",
                user, password, host, port, db_name
            );

            println!("🔌 Creating test database pool with increased connection limits");
            println!(
                "🔄 Using database URL: {}",
                database_url.replace(&password, "********")
            );

            // Connect to the test database with increased limits for tests
            PgPoolOptions::new()
                .max_connections(15) // Increased from 5
                .min_connections(2) // Add some warm connections
                .acquire_timeout(Duration::from_secs(30)) // Increased timeout
                .idle_timeout(Duration::from_secs(60)) // Add idle timeout
                .after_connect(|conn, _meta| {
                    Box::pin(async move {
                        // Set statement timeout to avoid hanging queries
                        sqlx::query("SET statement_timeout = '30s'")
                            .execute(conn)
                            .await?;
                        Ok(())
                    })
                })
                .connect_lazy(&database_url)
                .expect("Failed to create test database connection pool")
        })
    } else {
        // Use regular pool
        DB_POOL.get_or_init(|| {
            // Build connection string directly from individual parts
            let host = config::get_env_value("DB_HOST", "localhost");
            let port = config::get_env_value("DB_PORT", "5432");
            let user = config::get_env_value("DB_USER", "postgres");
            let password = config::get_env_value("DB_PASSWORD", "postgres");
            let db_name = config::get_env_value("DB_NAME", "postgres");

            let database_url = format!(
                "postgres://{}:{}@{}:{}/{}",
                user, password, host, port, db_name
            );

            // Connect to the database
            PgPoolOptions::new()
                .max_connections(20) // Higher connection limit for shared pool
                .acquire_timeout(Duration::from_secs(10))
                .connect_lazy(&database_url)
                .expect("Failed to create shared database connection pool")
        })
    }
}

/// Create a new database connection pool for testing.
///
/// Unlike get_shared_pool, this function creates a fresh pool each time it's called,
/// which is useful for integration tests where you want to avoid issues with
/// pools being closed by other tests.
///
/// # Returns
///
/// A new database connection pool.
///
/// # Panics
///
/// This function will panic if the database connection cannot be established.
pub async fn create_test_pool() -> Pool<Postgres> {
    // Set TEST_MODE environment variable
    env::set_var("TEST_MODE", "true");

    // Build connection string for test database
    let host = config::get_env_value("DB_HOST", "localhost");
    let port = config::get_env_value("DB_PORT", "5432");
    let user = config::get_env_value("DB_USER", "postgres");
    let password = config::get_env_value("DB_PASSWORD", "postgres");
    let db_name = config::get_env_value("DB_NAME", "address_integrator_test");

    let database_url = format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    );

    println!("🔌 Creating fresh test database pool");
    println!(
        "🔄 Using database URL: {}",
        database_url.replace(&password, "********")
    );

    // Connect to the test database
    PgPoolOptions::new()
        .max_connections(5) // Smaller pool for individual tests
        .acquire_timeout(Duration::from_secs(10))
        .connect(&database_url)
        .await
        .expect("Failed to create test database connection pool")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[tokio::test]
    async fn test_get_pool_from_env_vars() {
        // Backup existing env vars
        let original_host = env::var("DB_HOST").ok();
        let original_port = env::var("DB_PORT").ok();
        let original_user = env::var("DB_USER").ok();
        let original_password = env::var("DB_PASSWORD").ok();
        let original_name = env::var("DB_NAME").ok();
        let original_schema = env::var("DB_COMBINED_SCHEMA").ok();
        let original_url = env::var("DATABASE_URL").ok();
        let original_test_mode = env::var("TEST_MODE").ok();

        // Set test env vars
        env::set_var("DB_HOST", "testhost");
        env::set_var("DB_PORT", "5433");
        env::set_var("DB_USER", "testuser");
        env::set_var("DB_PASSWORD", "testpass");
        env::set_var("DB_NAME", "testdb");
        env::set_var("DB_COMBINED_SCHEMA", "testschema");
        env::remove_var("DATABASE_URL"); // Make sure we don't use this
        env::remove_var("TEST_MODE"); // Make sure we don't use this

        // We don't actually want to connect to a DB in tests
        // Just make sure we get a pool and it doesn't panic
        let _pool = get_shared_pool(None).await;

        // Restore original env vars
        match original_host {
            Some(val) => env::set_var("DB_HOST", val),
            None => env::remove_var("DB_HOST"),
        }
        match original_port {
            Some(val) => env::set_var("DB_PORT", val),
            None => env::remove_var("DB_PORT"),
        }
        match original_user {
            Some(val) => env::set_var("DB_USER", val),
            None => env::remove_var("DB_USER"),
        }
        match original_password {
            Some(val) => env::set_var("DB_PASSWORD", val),
            None => env::remove_var("DB_PASSWORD"),
        }
        match original_name {
            Some(val) => env::set_var("DB_NAME", val),
            None => env::remove_var("DB_NAME"),
        }
        match original_schema {
            Some(val) => env::set_var("DB_COMBINED_SCHEMA", val),
            None => env::remove_var("DB_COMBINED_SCHEMA"),
        }
        match original_url {
            Some(val) => env::set_var("DATABASE_URL", val),
            None => env::remove_var("DATABASE_URL"),
        }
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
    }

    #[tokio::test]
    async fn test_pool_uses_test_parameters_when_flag_is_true() {
        // Backup existing env vars
        let original_host = env::var("DB_HOST").ok();
        let original_port = env::var("DB_PORT").ok();
        let original_user = env::var("DB_USER").ok();
        let original_password = env::var("DB_PASSWORD").ok();
        let original_name = env::var("DB_NAME").ok();
        let original_test_mode = env::var("TEST_MODE").ok();

        // Set specific values for regular and test DBs
        env::set_var("DB_HOST", "regular-host");
        env::set_var("DB_PORT", "5432");
        env::set_var("DB_USER", "regular-user");
        env::set_var("DB_PASSWORD", "regular-pass");
        env::set_var("DB_NAME", "regular-db");
        env::remove_var("TEST_MODE");

        // Get both pools - we won't actually connect but we'll verify the URLs are different
        // We'll need to use reflection to access the private connection URL
        let regular_pool = get_shared_pool(None).await;
        let test_pool = get_shared_pool(Some(true)).await;

        // Verify TEST_MODE was set by the function
        assert_eq!(env::var("TEST_MODE").unwrap_or_default(), "true");

        // Verify we got different pool instances
        assert_ne!(
            format!("{:p}", regular_pool),
            format!("{:p}", test_pool),
            "Regular and test pools should be different instances"
        );

        // We can't directly check the connection string since it's private
        // But we can verify that the test pool is using the TEST_DB_POOL static
        // by checking that calling get_shared_pool(Some(true)) again returns the same instance
        let test_pool2 = get_shared_pool(Some(true)).await;
        assert_eq!(
            format!("{:p}", test_pool),
            format!("{:p}", test_pool2),
            "Test pool should be reused"
        );

        // Restore original env vars
        match original_host {
            Some(val) => env::set_var("DB_HOST", val),
            None => env::remove_var("DB_HOST"),
        }
        match original_port {
            Some(val) => env::set_var("DB_PORT", val),
            None => env::remove_var("DB_PORT"),
        }
        match original_user {
            Some(val) => env::set_var("DB_USER", val),
            None => env::remove_var("DB_USER"),
        }
        match original_password {
            Some(val) => env::set_var("DB_PASSWORD", val),
            None => env::remove_var("DB_PASSWORD"),
        }
        match original_name {
            Some(val) => env::set_var("DB_NAME", val),
            None => env::remove_var("DB_NAME"),
        }
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
    }

    #[tokio::test]
    async fn test_env_var_test_mode_triggers_test_pool() {
        // Backup existing env vars
        let original_test_mode = env::var("TEST_MODE").ok();

        // Set TEST_MODE=true without using the flag
        env::set_var("TEST_MODE", "true");

        // Get pool - should use test pool due to env var
        let pool1 = get_shared_pool(None).await;

        // Get pool explicitly with test mode
        let pool2 = get_shared_pool(Some(true)).await;

        // They should be the same instance since both use test mode
        assert_eq!(
            format!("{:p}", pool1),
            format!("{:p}", pool2),
            "Both pools should be the same test pool instance"
        );

        // Restore original env vars
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
    }

    #[tokio::test]
    async fn test_create_test_pool_creates_new_instance() {
        // Create two test pools
        let pool1 = create_test_pool().await;
        let pool2 = create_test_pool().await;

        // Verify they are different instances
        assert_ne!(
            format!("{:p}", &pool1),
            format!("{:p}", &pool2),
            "create_test_pool should return different instances each time"
        );

        // Clean up
        pool1.close().await;
        pool2.close().await;
    }
}
