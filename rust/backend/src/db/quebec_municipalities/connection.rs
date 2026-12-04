use crate::db::env_names::qualified_table;
use shared::config;

env_names! {
    /// Get the database schema from environment variables
    get_schema = ("DB_QUEBEC_MUNICIPALITIES_SCHEMA", "public");
    /// Get the municipalities table name from environment variables
    get_municipalities_table = (
        "DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES",
        "quebec_municipalities"
    );
    /// Get the MRCs table name from environment variables
    get_mrcs_table = ("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS", "quebec_mrcs");
    /// Get the boroughs table name from environment variables
    get_boroughs_table = (
        "DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS",
        "quebec_arrondissements"
    );
    /// Get the districts table name from environment variables
    get_districts_table = ("DB_QUEBEC_MUNICIPALITIES_TABLE_DISTRICTS", "districts");
}

/// Get the full table name, with schema prefix, of the bilingual territories (article 29.1 of the Charte de la
/// langue française)
pub fn get_full_bilingual_territories_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_TERRITOIRES_BILINGUES",
            "territoires_bilingues",
        ),
    )
}

/// Get the full municipalities table name with schema prefix
pub fn get_full_municipalities_table() -> String {
    qualified_table(get_schema(), get_municipalities_table())
}

/// Get the full MRCs table name with schema prefix
pub fn get_full_mrcs_table() -> String {
    qualified_table(get_schema(), get_mrcs_table())
}

/// Get the full boroughs table name with schema prefix
pub fn get_full_boroughs_table() -> String {
    qualified_table(get_schema(), get_boroughs_table())
}

/// Get the full districts table name with schema prefix
pub fn get_full_districts_table() -> String {
    qualified_table(get_schema(), get_districts_table())
}
