use crate::db::openstreetmap::queries::OsmStreetName;

/// Helper function to find OSM streets with alt_names
pub fn find_osm_alt_names<'a>(
    street_name: &str,
    osm_streets: &'a [OsmStreetName],
) -> Option<&'a Vec<String>> {
    for osm_street in osm_streets {
        let normalized = super::normalization::normalize_street_name(&osm_street.street_name);
        if normalized == street_name && !osm_street.alt_names.is_empty() {
            return Some(&osm_street.alt_names);
        }
    }
    None
}
