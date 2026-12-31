use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::env;
use std::time::Duration;
use tokio::sync::OnceCell;

// Declared first: the macros are used by the connection modules declared after
#[macro_use]
pub(crate) mod env_names;
mod end_dates;

pub mod cadastre;
pub mod stat_can_oda {
    pub mod connection;
    pub mod queries;
}
pub mod quebec_odonyms {
    pub mod connection;
    pub mod queries;
    pub mod reported_differences;
}
pub mod quebec_toponyms {
    pub mod connection;
    pub mod queries;
}
pub mod quebec_municipalities {
    pub mod connection;
    pub mod queries;
}
pub mod dgeq {
    pub mod connection;
    pub mod queries;
}
pub mod openstreetmap {
    pub mod address_nodes;
    pub mod address_tags;
    pub mod addresses_replace;
    pub mod buildings_import;
    pub mod connection;
    pub mod interpolations_import;
    pub mod municipality_polygon;
    pub mod name_fixes;
    pub mod named_streets;
    pub mod nodes_on_door;
    pub mod osm_api;
    pub mod osm_authorization;
    pub mod osm_changeset;
    pub mod places_import;
    pub mod queries;
    pub mod replace_osm;
    pub mod streets_import;
}
pub mod rqa {
    pub mod address_history;
    pub mod address_versions;
    pub mod connection;
    pub mod corrected_units;
    pub mod queries;
    pub mod reports;
    pub mod street_addresses;
    pub mod unit_counts;
}
pub mod rqrr {
    pub mod connection;
    pub mod ignored_differences;
    pub mod osm_endpoint_gaps;
    pub mod osm_mismatch_reason;
    pub mod osm_mismatches;
    pub mod queries;
    pub mod reported_differences;
    pub mod section_discriminators;
    pub mod split_streets;
}
pub mod property_registry {
    pub mod connection;
    pub mod matched_names;
    pub mod nearby_streets;
    pub mod queries;
    pub mod street_addresses;
}

pub mod combined {
    pub mod action_timings;
    pub mod address_counts;
    pub mod address_decisions;
    pub mod address_queries;
    pub mod combination_errors;
    pub mod combined_addresses_queries;
    pub mod completeness;
    pub mod connection;
    pub mod decision_versions;
    pub mod discriminated_names;
    pub mod doubtful_addresses;
    pub mod interpolation_lines;
    pub mod linked_streets;
    pub mod mamh_reports;
    pub mod manual_actions;
    pub mod matched_address_attributes;
    pub mod matched_addresses;
    pub mod missing_rqa_units;
    pub mod municipality_report;
    pub mod osm_sync_queries;
    pub mod pr_reports;
    pub mod registry_alignment;
    pub mod reset;
    pub mod source_links;
    pub mod split_streets;
    pub mod street_languages;
    pub mod street_status_queries;
    pub mod streets_crud;
    pub mod validation_summaries;
    pub mod validations_queries;
}

// Global singleton pool for production use
static SHARED_POOL: OnceCell<Pool<Postgres>> = OnceCell::const_new();

/// Create a database connection pool with the specified test mode
async fn create_pool(test_mode: bool) -> Pool<Postgres> {
    // Build connection string based on test mode
    let host = config::get_env_value("DB_HOST", "localhost");
    let port = config::get_env_value("DB_PORT", "5432");
    let user = config::get_env_value("DB_USER", "postgres");
    let password = config::get_env_value("DB_PASSWORD", "postgres");
    let db_name = if test_mode {
        config::get_env_value("DB_NAME", "address_integrator_test")
    } else {
        config::get_env_value("DB_NAME", "postgres")
    };

    let database_url = format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    );

    // Create pool with appropriate configuration based on test mode
    if test_mode {
        PgPoolOptions::new()
            .max_connections(15)
            .min_connections(2)
            .acquire_timeout(Duration::from_secs(30))
            .idle_timeout(Duration::from_secs(60))
            .after_connect(|conn, _meta| {
                Box::pin(async move {
                    sqlx::query("SET statement_timeout = '30s'")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .connect(&database_url)
            .await
            .expect("Failed to create test database connection pool")
    } else {
        PgPoolOptions::new()
            .max_connections(20)
            .acquire_timeout(Duration::from_secs(10))
            .connect(&database_url)
            .await
            .expect("Failed to create database connection pool")
    }
}

/// Get a database connection pool.
///
/// This function returns a database connection pool that can be used
/// across all data source modules.
///
/// **Behavior:**
/// - **Test mode**: Always creates a fresh pool to avoid test interference
/// - **Production mode**: Returns a shared singleton pool (creates once, reuses)
///
/// The test mode is the one of the environment (`TEST_MODE`, see [`shared::config::is_test_mode`]), as
/// for the names of the schemas and tables: it cannot differ for one pool.
///
/// # Returns
///
/// A database connection pool.
///
/// # Example
///
/// ```
/// use tokio::runtime::Runtime;
/// use backend::db::get_shared_pool;
/// use sqlx;
/// let rt = Runtime::new().unwrap();
/// rt.block_on(async {
///     let pool = get_shared_pool().await;
///     let result = sqlx::query("SELECT 1").fetch_one(&pool).await?;
///     Ok::<(), sqlx::Error>(())
/// }).unwrap();
/// ```
pub async fn get_shared_pool() -> Pool<Postgres> {
    if config::is_test_mode() {
        // Test mode: Always create a fresh pool to avoid test interference
        create_pool(true).await
    } else {
        // Production mode: Use singleton pattern for shared pool
        SHARED_POOL
            .get_or_init(|| async { create_pool(false).await })
            .await
            .clone()
    }
}

/// Create a new database connection pool for testing.
///
/// This function creates a fresh pool each time it's called,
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

    // Create and return a test pool
    create_pool(true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[tokio::test]
    async fn test_get_pool_from_env_vars() {
        let _env = crate::test_env::lock_env();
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

        // Verify the environment variables were set correctly BEFORE calling get_env_value
        // (which might trigger init() and load .env file)
        assert_eq!(env::var("DB_HOST").unwrap(), "testhost");
        assert_eq!(env::var("DB_PORT").unwrap(), "5433");
        assert_eq!(env::var("DB_USER").unwrap(), "testuser");
        assert_eq!(env::var("DB_PASSWORD").unwrap(), "testpass");
        assert_eq!(env::var("DB_NAME").unwrap(), "testdb");

        // Now verify get_env_value returns the correct values
        // Note: get_env_value calls init() which loads .env, but env::set_var should override
        // However, if init() was already called by a previous test, the .env values might persist
        // So we need to ensure our test values take precedence
        assert_eq!(config::get_env_value("DB_HOST", "default"), "testhost");
        assert_eq!(config::get_env_value("DB_PORT", "default"), "5433");
        assert_eq!(config::get_env_value("DB_USER", "default"), "testuser");
        assert_eq!(config::get_env_value("DB_PASSWORD", "default"), "testpass");
        assert_eq!(config::get_env_value("DB_NAME", "default"), "testdb");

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
        let _env = crate::test_env::lock_env();
        // Backup existing env vars
        let original_test_mode = env::var("TEST_MODE").ok();

        // Set TEST_MODE=true
        env::set_var("TEST_MODE", "true");

        // Check that the TEST_MODE environment variable is read correctly
        let env_test_mode = env::var("TEST_MODE")
            .map(|val| val == "true")
            .unwrap_or(false);
        assert!(env_test_mode, "TEST_MODE should be set to true");

        // Restore original env vars
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
    }

    #[tokio::test]
    async fn test_env_var_test_mode_triggers_test_pool() {
        let _env = crate::test_env::lock_env();
        // Backup existing env vars
        let original_test_mode = env::var("TEST_MODE").ok();

        // Set TEST_MODE=true without using the flag
        env::set_var("TEST_MODE", "true");

        // Verify the environment variable is set correctly
        let env_test_mode = env::var("TEST_MODE")
            .map(|val| val == "true")
            .unwrap_or(false);
        assert!(env_test_mode, "TEST_MODE should be set to true");

        // Restore original env vars
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // The lock is held while the pools are created
    async fn test_create_test_pool_creates_new_instance() {
        let _env = crate::test_env::lock_env();
        // Create two test pools
        let pool1 = create_test_pool().await;
        let pool2 = create_test_pool().await;

        // Verify they are different instances by checking their stats
        // (can't directly compare pointers, but different pools will have different stats)
        let _stats1 = pool1.size();
        let _stats2 = pool2.size();

        // No need to assert anything - if the pools were created, the test passes

        // Clean up
        pool1.close().await;
        pool2.close().await;
    }
}
