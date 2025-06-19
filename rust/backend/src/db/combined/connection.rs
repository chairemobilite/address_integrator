use once_cell::sync::OnceCell;
use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static COMBINED_STREETS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub async fn get_pool() -> &'static Pool<Postgres> {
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
            .max_connections(10)
            .connect_lazy(&database_url)
            .expect("Failed to create database connection pool")
    })
}

pub fn get_combined_streets_table() -> &'static str {
    COMBINED_STREETS_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_COMBINED_TABLE_STREETS", "combined_streets"))
}

pub fn get_combined_street_validations_table() -> &'static str {
    COMBINED_STREET_VALIDATIONS_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_COMBINED_TABLE_VALIDATIONS",
            "combined_street_validations",
        )
    })
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_COMBINED_SCHEMA", "public"))
}

/// Get the full combined streets table name with schema prefix
pub fn get_full_combined_streets_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_combined_streets_table())
}

pub fn get_full_combined_street_validations_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_combined_street_validations_table()
    )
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

        // Set test env vars
        env::set_var("DB_HOST", "testhost");
        env::set_var("DB_PORT", "5433");
        env::set_var("DB_USER", "testuser");
        env::set_var("DB_PASSWORD", "testpass");
        env::set_var("DB_NAME", "testdb");
        env::set_var("DB_COMBINED_SCHEMA", "testschema");
        env::remove_var("DATABASE_URL"); // Make sure we don't use this

        // We don't actually want to connect to a DB in tests
        // Just make sure we get a pool and it doesn't panic
        let _pool = get_pool().await;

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
    }

    #[test]
    fn test_get_table_names() {
        // Backup existing env vars
        let original_combined_streets = env::var("DB_COMBINED_TABLE_STREETS").ok();

        // Set test env vars
        env::set_var("DB_COMBINED_TABLE_STREETS", "test_combined_streets");

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_COMBINED_TABLE_STREETS", "default"),
            "test_combined_streets"
        );

        // Restore original env vars
        match original_combined_streets {
            Some(val) => env::set_var("DB_COMBINED_TABLE_STREETS", val),
            None => env::remove_var("DB_COMBINED_TABLE_STREETS"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_COMBINED_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_COMBINED_SCHEMA", "testschema");

        // Test getting the schema
        assert_eq!(
            config::get_env_value("DB_COMBINED_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_COMBINED_SCHEMA", val),
            None => env::remove_var("DB_COMBINED_SCHEMA"),
        }
    }
}
