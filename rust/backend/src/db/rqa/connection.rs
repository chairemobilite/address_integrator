use crate::db::env_names::qualified_table;

env_names! {
    /// Name of the addresses table
    get_addresses_table = ("DB_RQA_TABLE_ADDRESSES", "addresses");
    /// Name of the table of the points placed by hand
    get_moved_points_table = ("DB_RQA_TABLE_MOVED_POINTS", "moved_points");
    /// Schema of the RQA tables
    get_schema = ("DB_RQA_SCHEMA", "rqa_2026");
}

/// Schema-qualified addresses table
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Schema-qualified table of the points of addresses placed on their doors by hand, by `identifiant_unique_adresse`
pub fn get_full_moved_points_table() -> String {
    qualified_table(get_schema(), get_moved_points_table())
}

/// Schema-qualified street names materialized view (name fixed by the migration)
pub fn get_full_street_names_view() -> String {
    qualified_table(get_schema(), "rqa_street_names_by_municipality_code")
}

/// Schema-qualified table of the versions of the RQA in the history (name fixed by the migration)
pub fn get_full_address_versions_table() -> String {
    qualified_table(get_schema(), "address_versions")
}

/// Schema-qualified table of the addresses ever seen in the versions of the history (name fixed by the migration)
pub fn get_full_address_history_table() -> String {
    qualified_table(get_schema(), "address_history")
}

/// Schema-qualified table of the changes of the addresses between the versions (name fixed by the migration)
pub fn get_full_address_changes_table() -> String {
    qualified_table(get_schema(), "address_changes")
}
