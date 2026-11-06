use crate::db::env_names::qualified_table;

env_names! {
    /// Name of the addresses table
    get_addresses_table = ("DB_STAT_CAN_ODA_TABLE", "stat_can_oda");
    /// Schema of the Statistics Canada ODA tables
    get_schema = ("DB_STAT_CAN_ODA_SCHEMA", "public");
}

/// Get the full table name with schema prefix
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_oda_street_names_view() -> String {
    qualified_table(get_schema(), "oda_street_names_by_municipality_code")
}
