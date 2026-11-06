use crate::db::env_names::qualified_table;

env_names! {
    /// Name of the addresses table
    get_addresses_table = ("DB_RQA_TABLE_ADDRESSES", "addresses");
    /// Schema of the RQA tables
    get_schema = ("DB_RQA_SCHEMA", "rqa_2026");
}

/// Schema-qualified addresses table
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Schema-qualified street names materialized view (name fixed by the migration)
pub fn get_full_street_names_view() -> String {
    qualified_table(get_schema(), "rqa_street_names_by_municipality_code")
}
