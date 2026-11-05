use once_cell::sync::OnceCell;
use shared::config;

static TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub fn get_addresses_table() -> &'static str {
    TABLE_NAME.get_or_init(|| config::get_env_value("DB_RQA_TABLE_ADDRESSES", "addresses"))
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_RQA_SCHEMA", "rqa_2026"))
}

/// Schema-qualified addresses table
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Schema-qualified street names materialized view (name fixed by the migration)
pub fn get_full_street_names_view() -> String {
    format!(
        "\"{}\".\"rqa_street_names_by_municipality_code\"",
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
        let original_table = env::var("DB_RQA_TABLE_ADDRESSES").ok();
        env::set_var("DB_RQA_TABLE_ADDRESSES", "rqa_addresses");
        assert_eq!(
            config::get_env_value("DB_RQA_TABLE_ADDRESSES", "default"),
            "rqa_addresses"
        );
        match original_table {
            Some(val) => env::set_var("DB_RQA_TABLE_ADDRESSES", val),
            None => env::remove_var("DB_RQA_TABLE_ADDRESSES"),
        }
    }
}
