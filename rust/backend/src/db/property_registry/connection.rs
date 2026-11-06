use once_cell::sync::OnceCell;
use shared::config;

static PROPERTY_REGISTRY_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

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
