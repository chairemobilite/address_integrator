use crate::db::env_names::qualified_table;

env_names! {
    /// Get the database schema from environment variables
    get_schema = ("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry");
    /// Get the main property registry table name from environment variables
    get_property_registry_table = ("DB_PROPERTY_REGISTRY_TABLE", "property_registry");
    /// Get the addresses table name from environment variables
    get_addresses_table = ("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", "property_registry_addresses");
}

/// Get the full property registry table name with schema prefix
pub fn get_full_property_registry_table() -> String {
    qualified_table(get_schema(), get_property_registry_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_pr_street_names_view() -> String {
    qualified_table(get_schema(), "pr_street_names_by_municipality_code")
}
