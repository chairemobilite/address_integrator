env_names! {
    /// Get the database schema from environment variables
    get_schema = ("DB_OPENSTREETMAP_SCHEMA", "public");
    /// Get the streets table name from environment variables
    get_streets_table = ("DB_OPENSTREETMAP_TABLE_STREETS", "openstreetmap_streets");
    /// Get the addresses table name from environment variables
    get_addresses_table = ("DB_OPENSTREETMAP_TABLE_ADDRESSES", "openstreetmap_addresses");
    /// Get the localized tags table name from environment variables
    get_localized_tags_table = (
        "DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS",
        "openstreetmap_localized_tags"
    );
}

/// Get the full streets table name with schema prefix
pub fn get_full_streets_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_streets_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get the full localized tags table name with schema prefix
pub fn get_full_localized_tags_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_localized_tags_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_osm_street_names_view() -> String {
    format!(
        "\"{}\".\"osm_street_names_by_municipality_code\"",
        get_schema()
    )
}
