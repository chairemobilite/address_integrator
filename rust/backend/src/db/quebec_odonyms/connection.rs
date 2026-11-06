use crate::db::env_names::qualified_table;

env_names! {
    /// Name of the official table
    get_official_table = ("DB_QUEBEC_ODONYMS_TABLE_OFFICIAL", "quebec_official_odonyms");
    /// Name of the desofficialized table
    get_desofficialized_table = (
        "DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED",
        "quebec_desofficialized_odonyms"
    );
    /// Schema of the Quebec odonyms tables
    get_schema = ("DB_QUEBEC_ODONYMS_SCHEMA", "public");
}

/// Get the full official table name with schema prefix
pub fn get_full_official_table() -> String {
    qualified_table(get_schema(), get_official_table())
}

/// Get the full desofficialized table name with schema prefix
pub fn get_full_desofficialized_table() -> String {
    qualified_table(get_schema(), get_desofficialized_table())
}
