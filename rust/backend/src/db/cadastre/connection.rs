use shared::config::get_env_value;

use crate::db::env_names::qualified_table;

env_names! {
    /// Get the database schema of the lots from environment variables
    get_schema = ("DB_CADASTRE_SCHEMA", "cadastre");
    /// Get the lots table name from environment variables
    get_lots_table = ("DB_CADASTRE_TABLE_LOTS", "lots");
    /// Get the database schema of the former lots from environment variables
    get_former_schema = ("DB_CADASTRE_FORMER_SCHEMA", "cadastre_former");
    /// Get the former lots table name from environment variables
    get_former_lots_table = ("DB_CADASTRE_FORMER_TABLE_LOTS", "lots");
}

/// Get the full name of the lots table with schema prefix: `no_lot` and `shape` of the most recent cadastre
pub fn get_full_lots_table() -> String {
    qualified_table(get_schema(), get_lots_table())
}

/// Get the full name of the former lots table with schema prefix: `no_lot`, `shape` and `proprios` (names separated by
/// `|`) of the last cadastre with the owners
pub fn get_full_former_lots_table() -> String {
    qualified_table(get_former_schema(), get_former_lots_table())
}

/// Year of the former lots, the ones with the owners, None when it is not configured
pub fn former_year() -> Option<i32> {
    get_env_value("DB_CADASTRE_FORMER_YEAR", "").parse().ok()
}
