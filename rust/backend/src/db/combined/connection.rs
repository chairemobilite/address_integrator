use once_cell::sync::OnceCell;
use shared::config;

static DB_COMBINED_TABLE_STREETS: OnceCell<String> = OnceCell::new();
static DB_COMBINED_TABLE_STREET_VALIDATIONS: OnceCell<String> = OnceCell::new();
static DB_COMBINED_TABLE_ADDRESSES: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

/// Get the combined streets table name from environment variables
pub fn get_combined_streets_table() -> &'static str {
    DB_COMBINED_TABLE_STREETS
        .get_or_init(|| config::get_env_value("DB_COMBINED_TABLE_STREETS", "combined_streets"))
}

/// Get the combined street validations table name from environment variables
pub fn get_combined_street_validations_table() -> &'static str {
    DB_COMBINED_TABLE_STREET_VALIDATIONS.get_or_init(|| {
        config::get_env_value(
            "DB_COMBINED_TABLE_STREET_VALIDATIONS",
            "combined_street_validations",
        )
    })
}

/// Get the combined addresses table name from environment variables
pub fn get_combined_addresses_table() -> &'static str {
    DB_COMBINED_TABLE_ADDRESSES
        .get_or_init(|| config::get_env_value("DB_COMBINED_TABLE_ADDRESSES", "combined_addresses"))
}

/// Get the database schema from environment variables
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_COMBINED_SCHEMA", "public"))
}

/// Get the full combined streets table name with schema prefix
pub fn get_full_combined_streets_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_combined_streets_table())
}

pub fn get_full_combined_street_validations_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_combined_street_validations_table()
    )
}

/// Get the full table name of the source addresses and streets linked to combined streets
pub fn get_full_combined_street_source_links_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_COMBINED_TABLE_STREET_SOURCE_LINKS",
            "combined_street_source_links"
        )
    )
}

/// Get the full table name of the decisions taken by hand on the source addresses not combined automatically
pub fn get_full_combined_address_decisions_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_COMBINED_TABLE_ADDRESS_DECISIONS",
            "combined_address_decisions"
        )
    )
}

/// Get the full table name of the last street validation summary of each municipality
pub fn get_full_combined_street_validation_summaries_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_COMBINED_TABLE_STREET_VALIDATION_SUMMARIES",
            "combined_street_validation_summaries"
        )
    )
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_dgeq_addresses_view() -> String {
    format!("\"{}\".\"dgeq_addresses\"", get_schema())
}

pub fn get_full_pr_addresses_view() -> String {
    format!("\"{}\".\"pr_addresses\"", get_schema())
}

pub fn get_full_rqa_addresses_view() -> String {
    format!("\"{}\".\"rqa_addresses\"", get_schema())
}

pub fn get_full_osm_addresses_view() -> String {
    format!("\"{}\".\"osm_addresses\"", get_schema())
}

pub fn get_full_oda_addresses_view() -> String {
    format!("\"{}\".\"oda_addresses\"", get_schema())
}

pub fn get_full_combined_addresses_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_combined_addresses_table()
    )
}
