use once_cell::sync::OnceCell;
use shared::config;

static TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub fn get_addresses_table() -> &'static str {
    TABLE_NAME.get_or_init(|| config::get_env_value("DB_STAT_CAN_ODA_TABLE", "stat_can_oda"))
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_STAT_CAN_ODA_SCHEMA", "public"))
}

/// Get the full table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_oda_street_names_view() -> String {
    format!(
        "\"{}\".\"oda_street_names_by_municipality_code\"",
        get_schema()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_config_env_values() {
        let _env = crate::test_env::lock_env();
        // Backup existing env var
        let original_table = env::var("DB_STAT_CAN_ODA_TABLE").ok();

        // Set test env var
        env::set_var("DB_STAT_CAN_ODA_TABLE", "jsontable");

        // Test the config module's get_env_value function
        assert_eq!(
            config::get_env_value("DB_STAT_CAN_ODA_TABLE", "default"),
            "jsontable"
        );

        // Restore original env var
        match original_table {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_TABLE", val),
            None => env::remove_var("DB_STAT_CAN_ODA_TABLE"),
        }
    }

    #[test]
    fn test_get_schema() {
        let _env = crate::test_env::lock_env();
        // Backup existing env vars
        let original_schema = env::var("DB_STAT_CAN_ODA_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_STAT_CAN_ODA_SCHEMA", "testschema");

        // Test getting the schema using our config module
        assert_eq!(
            config::get_env_value("DB_STAT_CAN_ODA_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_SCHEMA", val),
            None => env::remove_var("DB_STAT_CAN_ODA_SCHEMA"),
        }
    }
}
