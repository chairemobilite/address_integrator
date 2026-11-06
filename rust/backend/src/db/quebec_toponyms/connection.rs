use crate::db::env_names::qualified_table;
use shared::config;

env_names! {
    /// Schema of the Toponymie Québec tables
    get_schema = ("DB_QUEBEC_TOPONYMS_SCHEMA", "public");
}

/// Full name, with schema, of the desofficialized toponyms table
pub fn get_full_desofficialized_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_QUEBEC_TOPONYMS_TABLE_DESOFFICIALIZED",
            "desofficialized_toponyms",
        ),
    )
}
