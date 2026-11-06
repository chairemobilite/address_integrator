use once_cell::sync::OnceCell;
use shared::config;

static STREETS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static LOCALIZED_TAGS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

/// Get the database schema from environment variables
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_OPENSTREETMAP_SCHEMA", "public"))
}

/// Get the streets table name from environment variables
pub fn get_streets_table() -> &'static str {
    STREETS_TABLE_NAME.get_or_init(|| {
        config::get_env_value("DB_OPENSTREETMAP_TABLE_STREETS", "openstreetmap_streets")
    })
}

/// Get the addresses table name from environment variables
pub fn get_addresses_table() -> &'static str {
    ADDRESSES_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_OPENSTREETMAP_TABLE_ADDRESSES",
            "openstreetmap_addresses",
        )
    })
}

/// Get the localized tags table name from environment variables
pub fn get_localized_tags_table() -> &'static str {
    LOCALIZED_TAGS_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS",
            "openstreetmap_localized_tags",
        )
    })
}

/// Get the full streets table name with schema prefix
pub fn get_full_streets_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_streets_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get the full localized tags table name with schema prefix
pub fn get_full_localized_tags_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_localized_tags_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_osm_street_names_view() -> String {
    format!(
        "\"{}\".\"osm_street_names_by_municipality_code\"",
        get_schema()
    )
}
