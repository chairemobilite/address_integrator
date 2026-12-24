use crate::db::env_names::qualified_table;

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
    /// Name of the buildings table
    get_buildings_table = ("DB_OPENSTREETMAP_TABLE_BUILDINGS", "openstreetmap_buildings");
    /// Name of the places table
    get_places_table = ("DB_OPENSTREETMAP_TABLE_PLACES", "openstreetmap_places");
    /// Name of the address interpolation lines table
    get_address_interpolations_table = (
        "DB_OPENSTREETMAP_TABLE_ADDRESS_INTERPOLATIONS",
        "openstreetmap_address_interpolations"
    );
}

/// Get the full address interpolation lines table name with schema prefix
pub fn get_full_address_interpolations_table() -> String {
    qualified_table(get_schema(), get_address_interpolations_table())
}

/// Get the full places table name with schema prefix
pub fn get_full_places_table() -> String {
    qualified_table(get_schema(), get_places_table())
}

/// Get the full buildings table name with schema prefix
pub fn get_full_buildings_table() -> String {
    qualified_table(get_schema(), get_buildings_table())
}

/// Get the full streets table name with schema prefix
pub fn get_full_streets_table() -> String {
    qualified_table(get_schema(), get_streets_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Get the full localized tags table name with schema prefix
pub fn get_full_localized_tags_table() -> String {
    qualified_table(get_schema(), get_localized_tags_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_osm_street_names_view() -> String {
    qualified_table(get_schema(), "osm_street_names_by_municipality_code")
}
