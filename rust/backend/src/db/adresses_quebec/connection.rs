use once_cell::sync::OnceCell;
use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::time::Duration;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static ROUTES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

/// Get the database connection string from environment variables
pub fn get_connection_string() -> String {
    let host = config::get_env_value("DB_HOST", "localhost");
    let port = config::get_env_value("DB_PORT", "5432");
    let user = config::get_env_value("DB_USER", "postgres");
    let password = config::get_env_value("DB_PASSWORD", "");
    let db_name = config::get_env_value("DB_NAME", "postgres");

    format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    )
}

/// Get the database schema from environment variables
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_ADRESSES_QUEBEC_SCHEMA", "aq_2024"))
}

/// Get the routes table name from environment variables
pub fn get_routes_table() -> &'static str {
    ROUTES_TABLE_NAME.get_or_init(|| {
        config::get_env_value("DB_ADRESSES_QUEBEC_TABLE_ROUTES", "aq_geo_aq_routes")
    })
}

/// Get the full routes table name with schema prefix
pub fn get_full_routes_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_routes_table())
}

/// Get the addresses table name from environment variables
pub fn get_addresses_table() -> &'static str {
    ADDRESSES_TABLE_NAME.get_or_init(|| {
        config::get_env_value("DB_ADRESSES_QUEBEC_TABLE_ADDRESSES", "aq_geo_aq_addresses")
    })
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_aq_street_names_view() -> String {
    format!(
        "\"{}\".\"aq_street_names_by_municipality_code\"",
        get_schema()
    )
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

    #[test]
    fn test_get_table_names() {
        // Backup existing env vars
        let original_routes = env::var("DB_ADRESSES_QUEBEC_TABLE_ROUTES").ok();

        // Set test env vars
        env::set_var("DB_ADRESSES_QUEBEC_TABLE_ROUTES", "test_routes");

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_ADRESSES_QUEBEC_TABLE_ROUTES", "default"),
            "test_routes"
        );

        // Restore original env vars
        match original_routes {
            Some(val) => env::set_var("DB_ADRESSES_QUEBEC_TABLE_ROUTES", val),
            None => env::remove_var("DB_ADRESSES_QUEBEC_TABLE_ROUTES"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_ADRESSES_QUEBEC_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_ADRESSES_QUEBEC_SCHEMA", "test_schema");

        // Test getting the schema
        assert_eq!(
            config::get_env_value("DB_ADRESSES_QUEBEC_SCHEMA", "default"),
            "test_schema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_ADRESSES_QUEBEC_SCHEMA", val),
            None => env::remove_var("DB_ADRESSES_QUEBEC_SCHEMA"),
        }
    }
}
