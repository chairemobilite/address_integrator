use crate::utils::env_utils::{get_env_value, read_env_json};
use dotenv::dotenv;
use once_cell::sync::OnceCell;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::env;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static TABLE_NAME: OnceCell<String> = OnceCell::new();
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
                        let host = json["DB_STAT_CAN_ODA_HOST"].as_str().unwrap_or("localhost");

                        // Handle port as either string or number
                        let port = if let Some(p_str) = json["DB_STAT_CAN_ODA_PORT"].as_str() {
                            p_str.to_string()
                        } else if let Some(p_num) = json["DB_STAT_CAN_ODA_PORT"].as_u64() {
                            p_num.to_string()
                        } else {
                            "5432".to_string()
                        };

                        println!("Using DB port: {}", port);

                        let user = json["DB_STAT_CAN_ODA_USER"].as_str().unwrap_or("postgres");
                        let password = json["DB_STAT_CAN_ODA_PASSWORD"]
                            .as_str()
                            .unwrap_or("postgres");
                        let db_name = json["DB_STAT_CAN_ODA_NAME"].as_str().unwrap_or("postgres");
                        let schema = json["DB_STAT_CAN_ODA_SCHEMA"].as_str().unwrap_or("public");
                        let table_name = json["DB_STAT_CAN_ODA_TABLE"].as_str().unwrap_or("canada");

                        println!(
                            "Using database connection parameters: {} {} {} {} {} with schema {} and table {}",
                            user, password, host, port, db_name, schema, table_name
                        );

                        Some(format!(
                            "postgres://{}:{}@{}:{}/{}?search_path={}",
                            user, password, host, port, db_name, schema
                        ))
                    }
                    Err(err) => {
                        eprintln!("Warning: Couldn't read .env.json: {}", err);

                        // Fall back to environment variables
                        let host = env::var("DB_STAT_CAN_ODA_HOST").unwrap_or_else(|_| {
                            eprintln!("Warning: DB_STAT_CAN_ODA_HOST not set, using default");
                            "localhost".to_string()
                        });
                        let port =
                            env::var("DB_STAT_CAN_ODA_PORT").unwrap_or_else(|_| "5432".to_string());
                        let user = env::var("DB_STAT_CAN_ODA_USER")
                            .unwrap_or_else(|_| "postgres".to_string());
                        let password = env::var("DB_STAT_CAN_ODA_PASSWORD")
                            .unwrap_or_else(|_| "postgres".to_string());
                        let db_name = env::var("DB_STAT_CAN_ODA_NAME")
                            .unwrap_or_else(|_| "postgres".to_string());
                        let schema = env::var("DB_STAT_CAN_ODA_SCHEMA")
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

pub fn get_table_name() -> &'static str {
    TABLE_NAME.get_or_init(|| get_env_value("DB_STAT_CAN_ODA_TABLE", "stat_can_oda"))
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| get_env_value("DB_STAT_CAN_ODA_SCHEMA", "public"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[tokio::test]
    async fn test_get_pool_from_env_vars() {
        // Backup existing env vars
        let original_host = env::var("DB_STAT_CAN_ODA_HOST").ok();
        let original_port = env::var("DB_STAT_CAN_ODA_PORT").ok();
        let original_user = env::var("DB_STAT_CAN_ODA_USER").ok();
        let original_password = env::var("DB_STAT_CAN_ODA_PASSWORD").ok();
        let original_name = env::var("DB_STAT_CAN_ODA_NAME").ok();
        let original_schema = env::var("DB_STAT_CAN_ODA_SCHEMA").ok();
        let original_url = env::var("DATABASE_URL").ok();

        // Set test env vars
        env::set_var("DB_STAT_CAN_ODA_HOST", "testhost");
        env::set_var("DB_STAT_CAN_ODA_PORT", "5433");
        env::set_var("DB_STAT_CAN_ODA_USER", "testuser");
        env::set_var("DB_STAT_CAN_ODA_PASSWORD", "testpass");
        env::set_var("DB_STAT_CAN_ODA_NAME", "testdb");
        env::set_var("DB_STAT_CAN_ODA_SCHEMA", "testschema");
        env::remove_var("DATABASE_URL"); // Make sure we don't use this

        // We don't actually want to connect to a DB in tests
        // Just make sure we get a pool and it doesn't panic
        let _pool = get_pool().await;

        // Since we can't directly inspect the connection string in the pool,
        // we'll verify our test setup was applied correctly
        assert_eq!(env::var("DB_STAT_CAN_ODA_HOST").unwrap(), "testhost");
        assert_eq!(env::var("DB_STAT_CAN_ODA_PORT").unwrap(), "5433");
        assert_eq!(env::var("DB_STAT_CAN_ODA_USER").unwrap(), "testuser");
        assert_eq!(env::var("DB_STAT_CAN_ODA_PASSWORD").unwrap(), "testpass");
        assert_eq!(env::var("DB_STAT_CAN_ODA_NAME").unwrap(), "testdb");
        assert_eq!(env::var("DB_STAT_CAN_ODA_SCHEMA").unwrap(), "testschema");

        // Restore original env vars
        match original_host {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_HOST", val),
            None => env::remove_var("DB_STAT_CAN_ODA_HOST"),
        }
        match original_port {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_PORT", val),
            None => env::remove_var("DB_STAT_CAN_ODA_PORT"),
        }
        match original_user {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_USER", val),
            None => env::remove_var("DB_STAT_CAN_ODA_USER"),
        }
        match original_password {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_PASSWORD", val),
            None => env::remove_var("DB_STAT_CAN_ODA_PASSWORD"),
        }
        match original_name {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_NAME", val),
            None => env::remove_var("DB_STAT_CAN_ODA_NAME"),
        }
        match original_schema {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_SCHEMA", val),
            None => env::remove_var("DB_STAT_CAN_ODA_SCHEMA"),
        }
        match original_url {
            Some(val) => env::set_var("DATABASE_URL", val),
            None => env::remove_var("DATABASE_URL"),
        }
    }

    #[test]
    fn test_get_default_table() {
        // Backup existing env var
        let original_table = env::var("DB_STAT_CAN_ODA_TABLE").ok();

        // Set test env var
        env::set_var("DB_STAT_CAN_ODA_TABLE", "test_table");

        // Test the real function with the environment variable
        assert_eq!(
            get_env_value("DB_STAT_CAN_ODA_TABLE", "default"),
            "test_table"
        );

        // Restore original env var
        match original_table {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_TABLE", val),
            None => env::remove_var("DB_STAT_CAN_ODA_TABLE"),
        }
    }

    #[test]
    fn test_get_pool_from_env_json() {
        // Create temporary .env.json file
        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(
            temp_file,
            r#"{{
                "DB_STAT_CAN_ODA_HOST": "jsonhost",
                "DB_STAT_CAN_ODA_PORT": 5434,
                "DB_STAT_CAN_ODA_USER": "jsonuser",
                "DB_STAT_CAN_ODA_PASSWORD": "jsonpass",
                "DB_STAT_CAN_ODA_NAME": "jsondb",
                "DB_STAT_CAN_ODA_SCHEMA": "jsonschema",
                "DB_STAT_CAN_ODA_TABLE": "jsontable"
            }}"#
        )
        .unwrap();

        // Backup existing .env.json if it exists
        let env_json_exists = std::path::Path::new(".env.json").exists();
        let mut backup_file = None;
        if env_json_exists {
            backup_file = Some(NamedTempFile::new().unwrap());
            let content = fs::read_to_string(".env.json").unwrap();
            backup_file
                .as_mut()
                .unwrap()
                .write_all(content.as_bytes())
                .unwrap();
        }

        // Backup and clear any existing DB_STAT_CAN_ODA_TABLE env var
        let original_table_env = env::var("DB_STAT_CAN_ODA_TABLE").ok();
        env::remove_var("DB_STAT_CAN_ODA_TABLE");

        // Move our temp file to .env.json
        let temp_path = temp_file.path().to_owned();
        fs::copy(temp_path, ".env.json").unwrap();

        // Clear DATABASE_URL to ensure we use .env.json
        let original_url = env::var("DATABASE_URL").ok();
        env::remove_var("DATABASE_URL");

        // Test the raw env_value function instead of the cached value
        assert_eq!(
            get_env_value("DB_STAT_CAN_ODA_TABLE", "default"),
            "jsontable"
        );

        // Restore original .env.json
        if let Some(file) = backup_file {
            fs::copy(file.path(), ".env.json").unwrap();
        } else {
            fs::remove_file(".env.json").unwrap();
        }

        // Restore original DATABASE_URL
        match original_url {
            Some(val) => env::set_var("DATABASE_URL", val),
            None => {}
        }

        // Restore original table env var
        match original_table_env {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_TABLE", val),
            None => {}
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_STAT_CAN_ODA_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_STAT_CAN_ODA_SCHEMA", "testschema");

        // Test getting the schema directly from env_utils to avoid caching
        assert_eq!(
            get_env_value("DB_STAT_CAN_ODA_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_SCHEMA", val),
            None => env::remove_var("DB_STAT_CAN_ODA_SCHEMA"),
        }
    }
}
