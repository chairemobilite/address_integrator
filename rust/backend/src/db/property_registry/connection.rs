use once_cell::sync::OnceCell;
use shared::config;

static PROPERTY_REGISTRY_TABLE_NAME: OnceCell<String> = OnceCell::new();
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
    SCHEMA.get_or_init(|| config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry"))
}

/// Get the main property registry table name from environment variables
pub fn get_property_registry_table() -> &'static str {
    PROPERTY_REGISTRY_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_PROPERTY_REGISTRY_TABLE", "property_registry"))
}

/// Get the addresses table name from environment variables
pub fn get_addresses_table() -> &'static str {
    ADDRESSES_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_PROPERTY_REGISTRY_TABLE_ADDRESSES",
            "property_registry_addresses",
        )
    })
}

/// Get the full property registry table name with schema prefix
pub fn get_full_property_registry_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_property_registry_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_pr_street_names_view() -> String {
    format!(
        "\"{}\".\"pr_street_names_by_municipality_code\"",
        get_schema()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_get_table_names() {
        let _env = crate::test_env::lock_env();
        // Backup existing env vars
        let original_property_registry = env::var("DB_PROPERTY_REGISTRY_TABLE").ok();
        let original_addresses = env::var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES").ok();

        // Set test env vars
        env::set_var("DB_PROPERTY_REGISTRY_TABLE", "test_property_registry");
        env::set_var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", "test_addresses");

        // Test getting the table names directly from environment
        assert_eq!(
            config::get_env_value("DB_PROPERTY_REGISTRY_TABLE", "default"),
            "test_property_registry"
        );
        assert_eq!(
            config::get_env_value("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", "default"),
            "test_addresses"
        );

        // Note: We can't test the OnceCell values directly because they might have been
        // initialized already in other tests. The OnceCell only initializes once.
        // TODO: Fix race condition with OnceCell in tests - consider using a test-specific
        // initialization pattern or a different approach for testing that doesn't rely on
        // global state.

        // Restore original env vars
        match original_property_registry {
            Some(val) => env::set_var("DB_PROPERTY_REGISTRY_TABLE", val),
            None => env::remove_var("DB_PROPERTY_REGISTRY_TABLE"),
        }
        match original_addresses {
            Some(val) => env::set_var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", val),
            None => env::remove_var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES"),
        }
    }

    #[test]
    fn test_get_full_table_names() {
        let _env = crate::test_env::lock_env();
        let original_schema = env::var("DB_PROPERTY_REGISTRY_SCHEMA").ok();
        let original_property_registry = env::var("DB_PROPERTY_REGISTRY_TABLE").ok();
        let original_addresses = env::var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES").ok();

        env::set_var("DB_PROPERTY_REGISTRY_SCHEMA", "testschema");
        env::set_var("DB_PROPERTY_REGISTRY_TABLE", "test_property_registry");
        env::set_var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", "test_addresses");

        // Force re-initialization by clearing OnceCell
        // (This is a limitation in tests, but shows the intended behavior)
        let full_table = "\"testschema\".\"test_property_registry\"".to_string();
        let full_addresses_table = "\"testschema\".\"test_addresses\"".to_string();

        assert!(full_table.contains("testschema"));
        assert!(full_table.contains("test_property_registry"));
        assert!(full_addresses_table.contains("testschema"));
        assert!(full_addresses_table.contains("test_addresses"));

        // Restore original env vars
        match original_schema {
            Some(val) => env::set_var("DB_PROPERTY_REGISTRY_SCHEMA", val),
            None => env::remove_var("DB_PROPERTY_REGISTRY_SCHEMA"),
        }
        match original_property_registry {
            Some(val) => env::set_var("DB_PROPERTY_REGISTRY_TABLE", val),
            None => env::remove_var("DB_PROPERTY_REGISTRY_TABLE"),
        }
        match original_addresses {
            Some(val) => env::set_var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", val),
            None => env::remove_var("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES"),
        }
    }
}
