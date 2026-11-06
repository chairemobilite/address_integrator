use once_cell::sync::OnceCell;
use shared::config;

static OFFICIAL_TABLE_NAME: OnceCell<String> = OnceCell::new();
static DESOFFICIALIZED_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub fn get_official_table() -> &'static str {
    OFFICIAL_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_ODONYMS_TABLE_OFFICIAL",
            "quebec_official_odonyms",
        )
    })
}

pub fn get_desofficialized_table() -> &'static str {
    DESOFFICIALIZED_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED",
            "quebec_desofficialized_odonyms",
        )
    })
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_QUEBEC_ODONYMS_SCHEMA", "public"))
}

/// Get the full official table name with schema prefix
pub fn get_full_official_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_official_table())
}

/// Get the full desofficialized table name with schema prefix
pub fn get_full_desofficialized_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_desofficialized_table())
}
