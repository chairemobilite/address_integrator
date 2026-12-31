use crate::db::env_names::qualified_table;
use shared::config;

env_names! {
    /// Get the combined streets table name from environment variables
    get_combined_streets_table = ("DB_COMBINED_TABLE_STREETS", "combined_streets");
    /// Get the combined street validations table name from environment variables
    get_combined_street_validations_table = (
        "DB_COMBINED_TABLE_STREET_VALIDATIONS",
        "combined_street_validations"
    );
    /// Get the combined addresses table name from environment variables
    get_combined_addresses_table = ("DB_COMBINED_TABLE_ADDRESSES", "combined_addresses");
    /// Get the database schema from environment variables
    get_schema = ("DB_COMBINED_SCHEMA", "public");
}

/// Get the full combined streets table name with schema prefix
pub fn get_full_combined_streets_table() -> String {
    qualified_table(get_schema(), get_combined_streets_table())
}

/// Get the full combined street validations table name with schema prefix
pub fn get_full_combined_street_validations_table() -> String {
    qualified_table(get_schema(), get_combined_street_validations_table())
}

/// Get the full table name of the source addresses and streets linked to combined streets
pub fn get_full_combined_street_source_links_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_STREET_SOURCE_LINKS",
            "combined_street_source_links",
        ),
    )
}

/// Get the full table name of the decisions taken by hand on the source addresses not combined automatically
pub fn get_full_combined_address_decisions_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_ADDRESS_DECISIONS",
            "combined_address_decisions",
        ),
    )
}

/// Get the full table name of the addresses ignored by hand in the address validation
pub fn get_full_combined_ignored_addresses_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_IGNORED_ADDRESSES",
            "combined_ignored_addresses",
        ),
    )
}

/// Get the full table name of the durations of the actions timed by hand in the validation UI
pub fn get_full_combined_action_timings_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_ACTION_TIMINGS",
            "combined_action_timings",
        ),
    )
}

/// Get the full table name of the property registry units separated by hand from their OSM door
pub fn get_full_combined_separated_units_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_SEPARATED_UNITS",
            "combined_separated_units",
        ),
    )
}

/// Get the full table name of the warnings of iD checked by hand
pub fn get_full_combined_checked_warnings_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_CHECKED_WARNINGS",
            "combined_checked_warnings",
        ),
    )
}

/// Get the full table name of the last list of the addresses to process of each sector
pub fn get_full_combined_addresses_to_process_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_ADDRESSES_TO_PROCESS",
            "combined_addresses_to_process",
        ),
    )
}

/// Get the full table name of the last street validation summary of each municipality
pub fn get_full_combined_street_validation_summaries_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_COMBINED_TABLE_STREET_VALIDATION_SUMMARIES",
            "combined_street_validation_summaries",
        ),
    )
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_dgeq_addresses_view() -> String {
    qualified_table(get_schema(), "dgeq_addresses")
}

/// Get the full view name of the property registry addresses with schema prefix, on the property registry read (see
/// `property_registry::connection::remote_suffix`)
pub fn get_full_pr_addresses_view() -> String {
    qualified_table(
        get_schema(),
        &format!(
            "pr_addresses{}",
            crate::db::property_registry::connection::remote_suffix()
        ),
    )
}

/// Get the full view name of the RQA addresses with schema prefix
pub fn get_full_rqa_addresses_view() -> String {
    qualified_table(get_schema(), "rqa_addresses")
}

/// Get the full view name of the OpenStreetMap addresses with schema prefix
pub fn get_full_osm_addresses_view() -> String {
    qualified_table(get_schema(), "osm_addresses")
}

/// Get the full view name of the Statistics Canada ODA addresses with schema prefix
pub fn get_full_oda_addresses_view() -> String {
    qualified_table(get_schema(), "oda_addresses")
}

/// Get the full combined addresses table name with schema prefix
pub fn get_full_combined_addresses_table() -> String {
    qualified_table(get_schema(), get_combined_addresses_table())
}
