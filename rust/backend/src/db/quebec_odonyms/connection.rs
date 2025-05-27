use crate::config;
use once_cell::sync::OnceCell;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static OFFICIAL_TABLE_NAME: OnceCell<String> = OnceCell::new();
static DESOFFICIALIZED_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub async fn get_pool() -> &'static Pool<Postgres> {
    DB_POOL.get_or_init(|| {
        // Build connection string directly from individual parts
        let host = config::get_env_value("DB_QUEBEC_ODONYMS_HOST", "localhost");
        let port = config::get_env_value("DB_QUEBEC_ODONYMS_PORT", "5432");
        let user = config::get_env_value("DB_QUEBEC_ODONYMS_USER", "postgres");
        let password = config::get_env_value("DB_QUEBEC_ODONYMS_PASSWORD", "postgres");
        let db_name = config::get_env_value("DB_QUEBEC_ODONYMS_NAME", "postgres");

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

pub fn get_official_table() -> &'static str {
    OFFICIAL_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_ODONYMS_TABLE_OFFICIAL",
            "quebec_official_odonyms",
        )
    })
}

pub fn get_desofficialized_table() -> &'static str {
    DESOFFICIALIZED_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED",
            "quebec_desofficialized_odonyms",
        )
    })
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_QUEBEC_ODONYMS_SCHEMA", "public"))
}

/// Get the full official table name with schema prefix
pub fn get_full_official_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_official_table())
}

/// Get the full desofficialized table name with schema prefix
pub fn get_full_desofficialized_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_desofficialized_table())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[tokio::test]
    async fn test_get_pool_from_env_vars() {
        // Backup existing env vars
        let original_host = env::var("DB_QUEBEC_ODONYMS_HOST").ok();
        let original_port = env::var("DB_QUEBEC_ODONYMS_PORT").ok();
        let original_user = env::var("DB_QUEBEC_ODONYMS_USER").ok();
        let original_password = env::var("DB_QUEBEC_ODONYMS_PASSWORD").ok();
        let original_name = env::var("DB_QUEBEC_ODONYMS_NAME").ok();
        let original_schema = env::var("DB_QUEBEC_ODONYMS_SCHEMA").ok();
        let original_url = env::var("DATABASE_URL").ok();

        // Set test env vars
        env::set_var("DB_QUEBEC_ODONYMS_HOST", "testhost");
        env::set_var("DB_QUEBEC_ODONYMS_PORT", "5433");
        env::set_var("DB_QUEBEC_ODONYMS_USER", "testuser");
        env::set_var("DB_QUEBEC_ODONYMS_PASSWORD", "testpass");
        env::set_var("DB_QUEBEC_ODONYMS_NAME", "testdb");
        env::set_var("DB_QUEBEC_ODONYMS_SCHEMA", "testschema");
        env::remove_var("DATABASE_URL"); // Make sure we don't use this

        // We don't actually want to connect to a DB in tests
        // Just make sure we get a pool and it doesn't panic
        let _pool = get_pool().await;

        // Restore original env vars
        match original_host {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_HOST", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_HOST"),
        }
        match original_port {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_PORT", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_PORT"),
        }
        match original_user {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_USER", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_USER"),
        }
        match original_password {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_PASSWORD", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_PASSWORD"),
        }
        match original_name {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_NAME", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_NAME"),
        }
        match original_schema {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_SCHEMA", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_SCHEMA"),
        }
        match original_url {
            Some(val) => env::set_var("DATABASE_URL", val),
            None => env::remove_var("DATABASE_URL"),
        }
    }

    #[test]
    fn test_get_table_names() {
        // Backup existing env vars
        let original_official = env::var("DB_QUEBEC_ODONYMS_TABLE_OFFICIAL").ok();
        let original_desofficialized = env::var("DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED").ok();

        // Set test env vars
        env::set_var("DB_QUEBEC_ODONYMS_TABLE_OFFICIAL", "test_official");
        env::set_var(
            "DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED",
            "test_desofficialized",
        );

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_QUEBEC_ODONYMS_TABLE_OFFICIAL", "default"),
            "test_official"
        );
        assert_eq!(
            config::get_env_value("DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED", "default"),
            "test_desofficialized"
        );

        // Restore original env vars
        match original_official {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_TABLE_OFFICIAL", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_TABLE_OFFICIAL"),
        }
        match original_desofficialized {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_QUEBEC_ODONYMS_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_QUEBEC_ODONYMS_SCHEMA", "testschema");

        // Test getting the schema
        assert_eq!(
            config::get_env_value("DB_QUEBEC_ODONYMS_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_SCHEMA", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_SCHEMA"),
        }
    }
}
