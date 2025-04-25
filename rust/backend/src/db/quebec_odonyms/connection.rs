use crate::utils::env_utils::{get_env_value, read_env_json};
use dotenv::dotenv;
use once_cell::sync::OnceCell;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::env;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static OFFICIAL_TABLE_NAME: OnceCell<String> = OnceCell::new();
static DESOFFICIALIZED_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub async fn get_pool() -> &'static Pool<Postgres> {
    DB_POOL.get_or_init(|| {
        dotenv().ok(); // Still try standard .env as fallback

        // First try to get DATABASE_URL from environment
        let database_url = env::var("DATABASE_URL")
            .ok()
            .or_else(|| {
                // If not in environment, try to read from .env.json
                match read_env_json() {
                    Ok(json) => {
                        // Extract database connection parameters from JSON
                        let host = json["DB_QUEBEC_ODONYMS_HOST"]
                            .as_str()
                            .unwrap_or("localhost");

                        // Handle port as either string or number
                        let port = if let Some(p_str) = json["DB_QUEBEC_ODONYMS_PORT"].as_str() {
                            p_str.to_string()
                        } else if let Some(p_num) = json["DB_QUEBEC_ODONYMS_PORT"].as_u64() {
                            p_num.to_string()
                        } else {
                            "5432".to_string()
                        };

                        let user = json["DB_QUEBEC_ODONYMS_USER"]
                            .as_str()
                            .unwrap_or("postgres");
                        let password = json["DB_QUEBEC_ODONYMS_PASSWORD"]
                            .as_str()
                            .unwrap_or("postgres");
                        let db_name = json["DB_QUEBEC_ODONYMS_NAME"]
                            .as_str()
                            .unwrap_or("postgres");
                        let schema = json["DB_QUEBEC_ODONYMS_SCHEMA"]
                            .as_str()
                            .unwrap_or("public");

                        println!(
                            "Using database connection parameters: {} {} {} {} {} with schema {}",
                            user, password, host, port, db_name, schema
                        );

                        Some(format!(
                            "postgres://{}:{}@{}:{}/{}?search_path={}",
                            user, password, host, port, db_name, schema
                        ))
                    }
                    Err(err) => {
                        eprintln!("Warning: Couldn't read .env.json: {}", err);

                        // Fall back to environment variables
                        let host = env::var("DB_QUEBEC_ODONYMS_HOST").unwrap_or_else(|_| {
                            eprintln!("Warning: DB_QUEBEC_ODONYMS_HOST not set, using default");
                            "localhost".to_string()
                        });
                        let port = env::var("DB_QUEBEC_ODONYMS_PORT")
                            .unwrap_or_else(|_| "5432".to_string());
                        let user = env::var("DB_QUEBEC_ODONYMS_USER")
                            .unwrap_or_else(|_| "postgres".to_string());
                        let password = env::var("DB_QUEBEC_ODONYMS_PASSWORD")
                            .unwrap_or_else(|_| "postgres".to_string());
                        let db_name = env::var("DB_QUEBEC_ODONYMS_NAME")
                            .unwrap_or_else(|_| "postgres".to_string());
                        let schema = env::var("DB_QUEBEC_ODONYMS_SCHEMA")
                            .unwrap_or_else(|_| "public".to_string());

                        Some(format!(
                            "postgres://{}:{}@{}:{}/{}?search_path={}",
                            user, password, host, port, db_name, schema
                        ))
                    }
                }
            })
            .expect("No database connection details found in environment or .env.json");

        // Connect to the database
        PgPoolOptions::new()
            .max_connections(10)
            .connect_lazy(&database_url)
            .expect("Failed to create database connection pool")
    })
}

pub fn get_official_table() -> &'static str {
    OFFICIAL_TABLE_NAME.get_or_init(|| {
        get_env_value(
            "DB_QUEBEC_ODONYMS_OFFICIAL_TABLE",
            "quebec_official_odonyms",
        )
    })
}

pub fn get_desofficialized_table() -> &'static str {
    DESOFFICIALIZED_TABLE_NAME.get_or_init(|| {
        get_env_value(
            "DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE",
            "quebec_desofficialized_odonyms",
        )
    })
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| get_env_value("DB_QUEBEC_ODONYMS_SCHEMA", "public"))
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
        let original_official = env::var("DB_QUEBEC_ODONYMS_OFFICIAL_TABLE").ok();
        let original_desofficialized = env::var("DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE").ok();

        // Set test env vars
        env::set_var("DB_QUEBEC_ODONYMS_OFFICIAL_TABLE", "test_official");
        env::set_var(
            "DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE",
            "test_desofficialized",
        );

        // Test getting the table names directly from env_utils to avoid caching
        assert_eq!(
            get_env_value("DB_QUEBEC_ODONYMS_OFFICIAL_TABLE", "default"),
            "test_official"
        );
        assert_eq!(
            get_env_value("DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE", "default"),
            "test_desofficialized"
        );

        // Restore original env vars
        match original_official {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_OFFICIAL_TABLE", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_OFFICIAL_TABLE"),
        }
        match original_desofficialized {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_QUEBEC_ODONYMS_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_QUEBEC_ODONYMS_SCHEMA", "testschema");

        // Test getting the schema directly from env_utils to avoid caching
        assert_eq!(
            get_env_value("DB_QUEBEC_ODONYMS_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_QUEBEC_ODONYMS_SCHEMA", val),
            None => env::remove_var("DB_QUEBEC_ODONYMS_SCHEMA"),
        }
    }
}
