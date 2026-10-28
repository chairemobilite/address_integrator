use shared::config;

/// Schema of the Toponymie Québec tables
pub fn get_schema() -> String {
    config::get_env_value("DB_QUEBEC_TOPONYMS_SCHEMA", "public")
}

/// Full name, with schema, of the desofficialized toponyms table
pub fn get_full_desofficialized_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_QUEBEC_TOPONYMS_TABLE_DESOFFICIALIZED",
            "desofficialized_toponyms"
        )
    )
}
