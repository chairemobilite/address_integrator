use once_cell::sync::OnceCell;
use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::time::Duration;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static MUNICIPALITIES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static MRCS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ARRONDISSEMENTS_TABLE_NAME: OnceCell<String> = OnceCell::new();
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
    SCHEMA.get_or_init(|| config::get_env_value("DB_QUEBEC_MUNICIPALITIES_SCHEMA", "public"))
}

/// Get the municipalities table name from environment variables
pub fn get_municipalities_table() -> &'static str {
    MUNICIPALITIES_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES",
            "quebec_municipalities",
        )
    })
}

/// Get the MRCs table name from environment variables
pub fn get_mrcs_table() -> &'static str {
    MRCS_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS", "quebec_mrcs"))
}

/// Get the boroughs table name from environment variables
pub fn get_boroughs_table() -> &'static str {
    ARRONDISSEMENTS_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS",
            "quebec_arrondissements",
        )
    })
}

/// Get the full table name, with schema prefix, of the bilingual territories (article 29.1 of the Charte de la
/// langue française)
pub fn get_full_bilingual_territories_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_TERRITOIRES_BILINGUES",
            "territoires_bilingues"
        )
    )
}

/// Get the full municipalities table name with schema prefix
pub fn get_full_municipalities_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_municipalities_table())
}

/// Get the full MRCs table name with schema prefix
pub fn get_full_mrcs_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_mrcs_table())
}

/// Get the full boroughs table name with schema prefix
pub fn get_full_boroughs_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_boroughs_table())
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
        let original_municipalities = env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES").ok();
        let original_mrcs = env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS").ok();
        let original_boroughs = env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS").ok();

        // Set test env vars
        env::set_var(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES",
            "test_municipalities",
        );
        env::set_var("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS", "test_mrcs");
        env::set_var(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS",
            "test_arrondissements",
        );

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES", "default"),
            "test_municipalities"
        );
        assert_eq!(
            config::get_env_value("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS", "default"),
            "test_mrcs"
        );
        assert_eq!(
            config::get_env_value("DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS", "default"),
            "test_arrondissements"
        );

        // Restore original env vars
        match original_municipalities {
            Some(val) => env::set_var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES", val),
            None => env::remove_var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES"),
        }
        match original_mrcs {
            Some(val) => env::set_var("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS", val),
            None => env::remove_var("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS"),
        }
        match original_boroughs {
            Some(val) => env::set_var("DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS", val),
            None => env::remove_var("DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_QUEBEC_MUNICIPALITIES_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_QUEBEC_MUNICIPALITIES_SCHEMA", "test_schema");

        // Test getting the schema
        assert_eq!(
            config::get_env_value("DB_QUEBEC_MUNICIPALITIES_SCHEMA", "default"),
            "test_schema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_QUEBEC_MUNICIPALITIES_SCHEMA", val),
            None => env::remove_var("DB_QUEBEC_MUNICIPALITIES_SCHEMA"),
        }
    }

    #[test]
    fn test_full_table_names() {
        // Test full table name construction
        let municipalities_table = get_full_municipalities_table();
        let mrcs_table = get_full_mrcs_table();
        let boroughs_table = get_full_boroughs_table();

        assert!(municipalities_table.contains("municipalities"));
        assert!(mrcs_table.contains("mrcs"));
        assert!(boroughs_table.contains("arrondissements"));
    }
}
