env_names! {
    /// Name of the road segments table
    get_road_segments_table = ("DB_RQRR_TABLE_ROAD_SEGMENTS", "road_segments");
    /// Schema of the RQRR tables
    get_schema = ("DB_RQRR_SCHEMA", "rqrr_2026");
}

/// Schema-qualified road segments table
pub fn get_full_road_segments_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_road_segments_table())
}
