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
