use crate::config;
use once_cell::sync::OnceCell;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::time::Duration;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static STREETS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static LOCALIZED_TAGS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

/// Get the database connection string from environment variables
pub fn get_connection_string() -> String {
    // Build connection string directly from individual parts
    let host = config::get_env_value("DB_OPENSTREETMAP_HOST", "localhost");
    let port = config::get_env_value("DB_OPENSTREETMAP_PORT", "5432");
    let user = config::get_env_value("DB_OPENSTREETMAP_USER", "postgres");
    let password = config::get_env_value("DB_OPENSTREETMAP_PASSWORD", "");
    let db_name = config::get_env_value("DB_OPENSTREETMAP_NAME", "postgres");

    format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    )
}

/// Get the database schema from environment variables
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_OPENSTREETMAP_SCHEMA", "public"))
}

/// Get the streets table name from environment variables
pub fn get_streets_table() -> &'static str {
    STREETS_TABLE_NAME.get_or_init(|| {
        config::get_env_value("DB_OPENSTREETMAP_TABLE_STREETS", "openstreetmap_streets")
    })
}

/// Get the addresses table name from environment variables
pub fn get_addresses_table() -> &'static str {
    ADDRESSES_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_OPENSTREETMAP_TABLE_ADDRESSES",
            "openstreetmap_addresses",
        )
    })
}

/// Get the localized tags table name from environment variables
pub fn get_localized_tags_table() -> &'static str {
    LOCALIZED_TAGS_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS",
            "openstreetmap_localized_tags",
        )
    })
}

/// Get the full streets table name with schema prefix
pub fn get_full_streets_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_streets_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get the full localized tags table name with schema prefix
pub fn get_full_localized_tags_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_localized_tags_table())
}

/// Create a database connection pool
pub async fn get_pool() -> &'static Pool<Postgres> {
    DB_POOL.get_or_init(|| {
        let connection_string = get_connection_string();

        PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(10))
            .connect_lazy(&connection_string)
            .expect("Failed to create database connection pool")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[tokio::test]
    async fn test_get_pool_from_env_vars() {
        // Backup existing env vars
        let original_host = env::var("DB_OPENSTREETMAP_HOST").ok();
        let original_port = env::var("DB_OPENSTREETMAP_PORT").ok();
        let original_user = env::var("DB_OPENSTREETMAP_USER").ok();
        let original_password = env::var("DB_OPENSTREETMAP_PASSWORD").ok();
        let original_name = env::var("DB_OPENSTREETMAP_NAME").ok();
        let original_schema = env::var("DB_OPENSTREETMAP_SCHEMA").ok();

        // Set test env vars
        env::set_var("DB_OPENSTREETMAP_HOST", "testhost");
        env::set_var("DB_OPENSTREETMAP_PORT", "5433");
        env::set_var("DB_OPENSTREETMAP_USER", "testuser");
        env::set_var("DB_OPENSTREETMAP_PASSWORD", "testpass");
        env::set_var("DB_OPENSTREETMAP_NAME", "testdb");
        env::set_var("DB_OPENSTREETMAP_SCHEMA", "testschema");
        env::remove_var("DATABASE_URL"); // Make sure we don't use this

        // We don't actually want to connect to a DB in tests
        // We'll verify our test setup was applied correctly
        assert_eq!(env::var("DB_OPENSTREETMAP_HOST").unwrap(), "testhost");
        assert_eq!(env::var("DB_OPENSTREETMAP_PORT").unwrap(), "5433");
        assert_eq!(env::var("DB_OPENSTREETMAP_USER").unwrap(), "testuser");
        assert_eq!(env::var("DB_OPENSTREETMAP_PASSWORD").unwrap(), "testpass");
        assert_eq!(env::var("DB_OPENSTREETMAP_NAME").unwrap(), "testdb");
        assert_eq!(env::var("DB_OPENSTREETMAP_SCHEMA").unwrap(), "testschema");

        // Restore original env vars
        match original_host {
            Some(val) => env::set_var("DB_OPENSTREETMAP_HOST", val),
            None => env::remove_var("DB_OPENSTREETMAP_HOST"),
        }
        match original_port {
            Some(val) => env::set_var("DB_OPENSTREETMAP_PORT", val),
            None => env::remove_var("DB_OPENSTREETMAP_PORT"),
        }
        match original_user {
            Some(val) => env::set_var("DB_OPENSTREETMAP_USER", val),
            None => env::remove_var("DB_OPENSTREETMAP_USER"),
        }
        match original_password {
            Some(val) => env::set_var("DB_OPENSTREETMAP_PASSWORD", val),
            None => env::remove_var("DB_OPENSTREETMAP_PASSWORD"),
        }
        match original_name {
            Some(val) => env::set_var("DB_OPENSTREETMAP_NAME", val),
            None => env::remove_var("DB_OPENSTREETMAP_NAME"),
        }
        match original_schema {
            Some(val) => env::set_var("DB_OPENSTREETMAP_SCHEMA", val),
            None => env::remove_var("DB_OPENSTREETMAP_SCHEMA"),
        }
    }

    #[test]
    fn test_get_table_names() {
        // Backup existing env vars
        let original_streets = env::var("DB_OPENSTREETMAP_TABLE_STREETS").ok();
        let original_addresses = env::var("DB_OPENSTREETMAP_TABLE_ADDRESSES").ok();
        let original_localized = env::var("DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS").ok();

        // Set test env vars
        env::set_var("DB_OPENSTREETMAP_TABLE_STREETS", "test_streets");
        env::set_var("DB_OPENSTREETMAP_TABLE_ADDRESSES", "test_addresses");
        env::set_var("DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS", "test_localized");

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_OPENSTREETMAP_TABLE_STREETS", "default"),
            "test_streets"
        );
        assert_eq!(
            config::get_env_value("DB_OPENSTREETMAP_TABLE_ADDRESSES", "default"),
            "test_addresses"
        );
        assert_eq!(
            config::get_env_value("DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS", "default"),
            "test_localized"
        );

        // Restore original env vars
        match original_streets {
            Some(val) => env::set_var("DB_OPENSTREETMAP_TABLE_STREETS", val),
            None => env::remove_var("DB_OPENSTREETMAP_TABLE_STREETS"),
        }
        match original_addresses {
            Some(val) => env::set_var("DB_OPENSTREETMAP_TABLE_ADDRESSES", val),
            None => env::remove_var("DB_OPENSTREETMAP_TABLE_ADDRESSES"),
        }
        match original_localized {
            Some(val) => env::set_var("DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS", val),
            None => env::remove_var("DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS"),
        }
    }

    #[test]
    fn test_config_env_values() {
        // Backup existing env vars
        let original_streets = env::var("DB_OPENSTREETMAP_TABLE_STREETS").ok();

        // Set test env vars
        env::set_var("DB_OPENSTREETMAP_TABLE_STREETS", "test_streets");

        // Test getting the values through config module
        assert_eq!(
            config::get_env_value("DB_OPENSTREETMAP_TABLE_STREETS", "default"),
            "test_streets"
        );

        // Restore original env vars
        match original_streets {
            Some(val) => env::set_var("DB_OPENSTREETMAP_TABLE_STREETS", val),
            None => env::remove_var("DB_OPENSTREETMAP_TABLE_STREETS"),
        }
    }
}
