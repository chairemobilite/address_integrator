use once_cell::sync::OnceCell;
use shared::config;

static TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub fn get_road_segments_table() -> &'static str {
    TABLE_NAME.get_or_init(|| config::get_env_value("DB_RQRR_TABLE_ROAD_SEGMENTS", "road_segments"))
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_RQRR_SCHEMA", "rqrr_2026"))
}

/// Schema-qualified road segments table
pub fn get_full_road_segments_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_road_segments_table())
}
