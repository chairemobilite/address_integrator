use once_cell::sync::OnceCell;
use shared::config;

static OFFICIAL_TABLE_NAME: OnceCell<String> = OnceCell::new();
static DESOFFICIALIZED_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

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

    #[test]
    fn test_get_table_names() {
        let _env = crate::test_env::lock_env();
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
        let _env = crate::test_env::lock_env();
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
