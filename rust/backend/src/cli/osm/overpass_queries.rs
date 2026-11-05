//! Overpass queries of the OSM streets and addresses inside a relation (the queries by polygon are
//! in `db::openstreetmap::municipality_polygon`)

use crate::db::openstreetmap::municipality_polygon::STREET_HIGHWAYS;

/// Build an Overpass query to get streets by relation ID
pub(crate) fn build_streets_query_by_relation_id(relation_id: &str) -> String {
    // `out geom` gives the coordinates of each way, without a recursion on its member nodes
    format!(
        r#"[out:json][timeout:90];
rel({});
map_to_area->.municipality;
(way(area.municipality)["highway"~"{}"]["name"];);
out geom;"#,
        relation_id, STREET_HIGHWAYS
    )
}

/// Build an Overpass query to get addresses by relation ID
pub(crate) fn build_addresses_query_by_relation_id(relation_id: &str) -> String {
    format!(
        r#"[out:json][timeout:90];
rel({});
map_to_area->.municipality;
(
  // Nodes with entrance tag
  node(area.municipality)["entrance"]["addr:housenumber"]["addr:street"];
  // Nodes with routing:entrance tag
  node(area.municipality)["routing:entrance"]["addr:housenumber"]["addr:street"];
);
out body; >; out body;"#,
        relation_id
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_streets_query_by_relation_id() {
        let query = build_streets_query_by_relation_id("12345");
        assert!(query.contains("rel(12345);"));
        assert!(query.contains("map_to_area->.municipality;"));
        assert!(query.contains(r#"way(area.municipality)["highway"~"motorway|motorway_link"#));
    }

    #[test]
    fn test_build_addresses_query_by_relation_id() {
        let query = build_addresses_query_by_relation_id("12345");
        assert!(query.contains("rel(12345);"));
        assert!(query.contains("map_to_area->.municipality;"));
        assert!(query
            .contains(r#"node(area.municipality)["entrance"]["addr:housenumber"]["addr:street"]"#));
    }
}
