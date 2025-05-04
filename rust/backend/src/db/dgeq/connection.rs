use crate::utils::env_utils::{get_env_value, read_env_json};
use dotenv::dotenv;
use once_cell::sync::OnceCell;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::env;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static MUNICIPALITIES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ODONYMS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ODONYM_COMPONENTS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ELEMENT_CODES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ELEMENT_CODE_VALUES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static POSTAL_CODES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static MRC_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADMINISTRATIVE_REGIONS_TABLE_NAME: OnceCell<String> = OnceCell::new();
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
                        let host = json["DB_DGEQ_HOST"].as_str().unwrap_or("localhost");

                        // Handle port as either string or number
                        let port = if let Some(p_str) = json["DB_DGEQ_PORT"].as_str() {
                            p_str.to_string()
                        } else if let Some(p_num) = json["DB_DGEQ_PORT"].as_u64() {
                            p_num.to_string()
                        } else {
                            "5432".to_string()
                        };

                        let user = json["DB_DGEQ_USER"].as_str().unwrap_or("postgres");
                        let password = json["DB_DGEQ_PASSWORD"].as_str().unwrap_or("postgres");
                        let db_name = json["DB_DGEQ_NAME"].as_str().unwrap_or("postgres");
                        let schema = json["DB_DGEQ_SCHEMA"].as_str().unwrap_or("public");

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
                        let host = env::var("DB_DGEQ_HOST").unwrap_or_else(|_| {
                            eprintln!("Warning: DB_DGEQ_HOST not set, using default");
                            "localhost".to_string()
                        });
                        let port = env::var("DB_DGEQ_PORT").unwrap_or_else(|_| "5432".to_string());
                        let user =
                            env::var("DB_DGEQ_USER").unwrap_or_else(|_| "postgres".to_string());
                        let password =
                            env::var("DB_DGEQ_PASSWORD").unwrap_or_else(|_| "postgres".to_string());
                        let db_name =
                            env::var("DB_DGEQ_NAME").unwrap_or_else(|_| "postgres".to_string());
                        let schema =
                            env::var("DB_DGEQ_SCHEMA").unwrap_or_else(|_| "public".to_string());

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

pub fn get_municipalities_table() -> &'static str {
    MUNICIPALITIES_TABLE_NAME
        .get_or_init(|| get_env_value("DB_DGEQ_TABLE_MUNICIPALITIES", "municipalities"))
}

pub fn get_odonyms_table() -> &'static str {
    ODONYMS_TABLE_NAME.get_or_init(|| get_env_value("DB_DGEQ_TABLE_ODONYMS", "odonyms"))
}

pub fn get_odonym_components_table() -> &'static str {
    ODONYM_COMPONENTS_TABLE_NAME
        .get_or_init(|| get_env_value("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "odonym_components"))
}

pub fn get_addresses_table() -> &'static str {
    ADDRESSES_TABLE_NAME.get_or_init(|| get_env_value("DB_DGEQ_TABLE_ADDRESSES", "addresses"))
}

pub fn get_element_codes_table() -> &'static str {
    ELEMENT_CODES_TABLE_NAME
        .get_or_init(|| get_env_value("DB_DGEQ_TABLE_ELEMENT_CODES", "element_codes"))
}

pub fn get_element_code_values_table() -> &'static str {
    ELEMENT_CODE_VALUES_TABLE_NAME
        .get_or_init(|| get_env_value("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", "element_code_values"))
}

pub fn get_postal_codes_table() -> &'static str {
    POSTAL_CODES_TABLE_NAME
        .get_or_init(|| get_env_value("DB_DGEQ_TABLE_POSTAL_CODES", "postal_codes"))
}

pub fn get_mrcs_table() -> &'static str {
    MRC_TABLE_NAME.get_or_init(|| get_env_value("DB_DGEQ_TABLE_MRCS", "mrcs"))
}

pub fn get_administrative_regions_table() -> &'static str {
    ADMINISTRATIVE_REGIONS_TABLE_NAME.get_or_init(|| {
        get_env_value(
            "DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS",
            "administrative_regions",
        )
    })
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| get_env_value("DB_DGEQ_SCHEMA", "public"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[tokio::test]
    async fn test_get_pool_from_env_vars() {
        // Backup existing env vars
        let original_host = env::var("DB_DGEQ_HOST").ok();
        let original_port = env::var("DB_DGEQ_PORT").ok();
        let original_user = env::var("DB_DGEQ_USER").ok();
        let original_password = env::var("DB_DGEQ_PASSWORD").ok();
        let original_name = env::var("DB_DGEQ_NAME").ok();
        let original_schema = env::var("DB_DGEQ_SCHEMA").ok();
        let original_url = env::var("DATABASE_URL").ok();

        // Set test env vars
        env::set_var("DB_DGEQ_HOST", "testhost");
        env::set_var("DB_DGEQ_PORT", "5433");
        env::set_var("DB_DGEQ_USER", "testuser");
        env::set_var("DB_DGEQ_PASSWORD", "testpass");
        env::set_var("DB_DGEQ_NAME", "testdb");
        env::set_var("DB_DGEQ_SCHEMA", "testschema");
        env::remove_var("DATABASE_URL"); // Make sure we don't use this

        // We don't actually want to connect to a DB in tests
        // Just make sure we get a pool and it doesn't panic
        let _pool = get_pool().await;

        // Restore original env vars
        match original_host {
            Some(val) => env::set_var("DB_DGEQ_HOST", val),
            None => env::remove_var("DB_DGEQ_HOST"),
        }
        match original_port {
            Some(val) => env::set_var("DB_DGEQ_PORT", val),
            None => env::remove_var("DB_DGEQ_PORT"),
        }
        match original_user {
            Some(val) => env::set_var("DB_DGEQ_USER", val),
            None => env::remove_var("DB_DGEQ_USER"),
        }
        match original_password {
            Some(val) => env::set_var("DB_DGEQ_PASSWORD", val),
            None => env::remove_var("DB_DGEQ_PASSWORD"),
        }
        match original_name {
            Some(val) => env::set_var("DB_DGEQ_NAME", val),
            None => env::remove_var("DB_DGEQ_NAME"),
        }
        match original_schema {
            Some(val) => env::set_var("DB_DGEQ_SCHEMA", val),
            None => env::remove_var("DB_DGEQ_SCHEMA"),
        }
        match original_url {
            Some(val) => env::set_var("DATABASE_URL", val),
            None => env::remove_var("DATABASE_URL"),
        }
    }

    #[test]
    fn test_get_table_names() {
        // Backup existing env vars
        let original_municipalities = env::var("DB_DGEQ_TABLE_MUNICIPALITIES").ok();
        let original_odonyms = env::var("DB_DGEQ_TABLE_ODONYMS").ok();
        let original_odonym_components = env::var("DB_DGEQ_TABLE_ODONYM_COMPONENTS").ok();
        let original_addresses = env::var("DB_DGEQ_TABLE_ADDRESSES").ok();
        let original_element_codes = env::var("DB_DGEQ_TABLE_ELEMENT_CODES").ok();
        let original_element_code_values = env::var("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES").ok();
        let original_postal_codes = env::var("DB_DGEQ_TABLE_POSTAL_CODES").ok();
        let original_mrcs = env::var("DB_DGEQ_TABLE_MRCS").ok();
        let original_administrative_regions = env::var("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS").ok();

        // Set test env vars
        env::set_var("DB_DGEQ_TABLE_MUNICIPALITIES", "test_municipalities");
        env::set_var("DB_DGEQ_TABLE_ODONYMS", "test_odonyms");
        env::set_var("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "test_odonym_components");
        env::set_var("DB_DGEQ_TABLE_ADDRESSES", "test_addresses");
        env::set_var("DB_DGEQ_TABLE_ELEMENT_CODES", "test_element_codes");
        env::set_var(
            "DB_DGEQ_TABLE_ELEMENT_CODE_VALUES",
            "test_element_code_values",
        );
        env::set_var("DB_DGEQ_TABLE_POSTAL_CODES", "test_postal_codes");
        env::set_var("DB_DGEQ_TABLE_MRCS", "test_mrcs");
        env::set_var(
            "DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS",
            "test_administrative_regions",
        );

        // Test getting the table names directly from env_utils to avoid caching
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_MUNICIPALITIES", "default"),
            "test_municipalities"
        );
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_ODONYMS", "default"),
            "test_odonyms"
        );
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "default"),
            "test_odonym_components"
        );
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_ADDRESSES", "default"),
            "test_addresses"
        );
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_ELEMENT_CODES", "default"),
            "test_element_codes"
        );
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", "default"),
            "test_element_code_values"
        );
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_POSTAL_CODES", "default"),
            "test_postal_codes"
        );
        assert_eq!(get_env_value("DB_DGEQ_TABLE_MRCS", "default"), "test_mrcs");
        assert_eq!(
            get_env_value("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS", "default"),
            "test_administrative_regions"
        );

        // Restore original env vars
        match original_municipalities {
            Some(val) => env::set_var("DB_DGEQ_TABLE_MUNICIPALITIES", val),
            None => env::remove_var("DB_DGEQ_TABLE_MUNICIPALITIES"),
        }
        match original_odonyms {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ODONYMS", val),
            None => env::remove_var("DB_DGEQ_TABLE_ODONYMS"),
        }
        match original_odonym_components {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ODONYM_COMPONENTS", val),
            None => env::remove_var("DB_DGEQ_TABLE_ODONYM_COMPONENTS"),
        }
        match original_addresses {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ADDRESSES", val),
            None => env::remove_var("DB_DGEQ_TABLE_ADDRESSES"),
        }
        match original_element_codes {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ELEMENT_CODES", val),
            None => env::remove_var("DB_DGEQ_TABLE_ELEMENT_CODES"),
        }
        match original_element_code_values {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", val),
            None => env::remove_var("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES"),
        }
        match original_postal_codes {
            Some(val) => env::set_var("DB_DGEQ_TABLE_POSTAL_CODES", val),
            None => env::remove_var("DB_DGEQ_TABLE_POSTAL_CODES"),
        }
        match original_mrcs {
            Some(val) => env::set_var("DB_DGEQ_TABLE_MRCS", val),
            None => env::remove_var("DB_DGEQ_TABLE_MRCS"),
        }
        match original_administrative_regions {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS", val),
            None => env::remove_var("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_DGEQ_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_DGEQ_SCHEMA", "testschema");

        // Test getting the schema directly from env_utils to avoid caching
        assert_eq!(get_env_value("DB_DGEQ_SCHEMA", "default"), "testschema");

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_DGEQ_SCHEMA", val),
            None => env::remove_var("DB_DGEQ_SCHEMA"),
        }
    }
}
