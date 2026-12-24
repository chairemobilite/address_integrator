use anyhow::Result;
use shared::database_types::OsmStreetWithIdAndTagsDb;
use shared::types::OsmStreetWithIdAndTags;
use sqlx::Row;

use crate::db::get_shared_pool;
use crate::db::openstreetmap;

/// Fetch street data from OpenStreetMap with localized tags in a single query
pub async fn fetch_osm_streets_by_municipality_code(
    municipality_code: i32,
) -> Result<Vec<OsmStreetWithIdAndTags>> {
    let pool = get_shared_pool().await;

    let streets_table = openstreetmap::connection::get_full_streets_table();
    let localized_tags_table = openstreetmap::connection::get_full_localized_tags_table();

    let query = format!(
        r#"
        SELECT 
            s.id, s.osm_id, s.element_type, s.element_id, s.municipality_code, s.highway,
            s.name, s.name_left, s.name_right, s.int_name, s.loc_name, s.nat_name,
            s.official_name, s.old_name, s.ref_name, s.reg_name, s.short_name,
            s.sorting_name, s.alt_name, s.nickname, s.proposed_name,
            COALESCE(
                JSON_AGG(
                    JSON_BUILD_OBJECT(
                        'id', lt.id,
                        'street_id', lt.street_id,
                        'language', lt.language,
                        'tag', lt.tag,
                        'value', lt.value
                    ) ORDER BY lt.language, lt.tag
                ) FILTER (WHERE lt.id IS NOT NULL),
                '[]'::json
            )::text as localized_tags_json
        FROM {} s
        LEFT JOIN {} lt ON s.id = lt.street_id
        WHERE s.municipality_code = $1
        GROUP BY s.id, s.osm_id, s.element_type, s.element_id, s.municipality_code, s.highway,
                 s.name, s.name_left, s.name_right, s.int_name, s.loc_name, s.nat_name,
                 s.official_name, s.old_name, s.ref_name, s.reg_name, s.short_name,
                 s.sorting_name, s.alt_name, s.nickname, s.proposed_name
        ORDER BY s.id
        "#,
        streets_table, localized_tags_table
    );

    let streets_db = sqlx::query_as::<_, OsmStreetWithIdAndTagsDb>(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    // Convert database types to shared types using From trait
    let streets = streets_db
        .into_iter()
        .map(OsmStreetWithIdAndTags::from)
        .collect();

    Ok(streets)
}

/// Simple street name record from OpenStreetMap
#[derive(Debug, Clone)]
pub struct OsmStreet {
    pub municipality_code: i32,
    pub street_name: String,
    pub alt_names: Vec<String>,
    pub osm_ids: Option<Vec<String>>,
}

/// Fetch street names from OpenStreetMap by municipality code
pub async fn fetch_streets_by_municipality_code(
    municipality_code: i32,
    include_osm_ids: bool,
) -> Result<Vec<OsmStreet>> {
    let pool = get_shared_pool().await;

    let osm_ids_clause = if include_osm_ids { ", osm_ids" } else { "" };

    let osm_street_names_view = openstreetmap::connection::get_full_osm_street_names_view();

    // Query to get street names from the view
    let query = format!(
        r#"
        SELECT 
            municipality_code,
            street_name,
            alt_names
            {}
        FROM {}
        WHERE municipality_code = $1
        ORDER BY street_name
        "#,
        osm_ids_clause, osm_street_names_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = OsmStreet {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            alt_names: row.get("alt_names"),
            osm_ids: if include_osm_ids {
                Some(row.get("osm_ids"))
            } else {
                None
            },
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

/// Get the OSM streets of the municipalities that have a geometry, as a GeoJSON FeatureCollection (WGS84) with
/// the street id, the OSM way id, its highway type, traffic direction and main name tags as properties
pub async fn get_osm_streets_geojson(municipality_codes: &[i32]) -> Result<String> {
    let pool = get_shared_pool().await;
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', id,
            'properties', json_build_object(
                'osm_id', osm_id,
                'highway', highway,
                'oneway', oneway,
                'name', name,
                'name_left', name_left,
                'name_right', name_right,
                'municipality_code', municipality_code
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM {}
        WHERE municipality_code = ANY($1) AND geog IS NOT NULL
        "#,
        openstreetmap::connection::get_full_streets_table()
    );
    let row = sqlx::query(&query)
        .bind(municipality_codes)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}

/// OSM addresses in the bounds (west, south, east, north), as a GeoJSON FeatureCollection (WGS84) of their points
/// (the center of a building), with their OSM id, `addr:housenumber`, `addr:unit`, `addr:street`, `addr:postcode`
/// and `addr:city`
pub async fn get_osm_addresses_in_bounds_geojson(bounds: [f64; 4]) -> Result<serde_json::Value> {
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'osm_id', osm_id, 'housenumber', housenumber, 'unit', unit, 'street', street,
                'postcode', postcode, 'city', city
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM {}
        WHERE geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography
        "#,
        openstreetmap::connection::get_full_addresses_table()
    );
    let row = bounds
        .into_iter()
        .fold(sqlx::query(&query), |query, value| query.bind(value))
        .fetch_one(&get_shared_pool().await)
        .await?;
    Ok(serde_json::from_str(row.get("geojson"))?)
}

/// OSM address interpolation lines crossing the bounds (west, south, east, north), as a GeoJSON FeatureCollection
/// (WGS84) of their lines, with their OSM id and `addr:interpolation`
pub async fn get_osm_interpolations_in_bounds_geojson(
    bounds: [f64; 4],
) -> Result<serde_json::Value> {
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object('osm_id', osm_id, 'interpolation', interpolation),
            'geometry', ST_AsGeoJSON(geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM {}
        WHERE geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography
        "#,
        openstreetmap::connection::get_full_address_interpolations_table()
    );
    let row = bounds
        .into_iter()
        .fold(sqlx::query(&query), |query, value| query.bind(value))
        .fetch_one(&get_shared_pool().await)
        .await?;
    Ok(serde_json::from_str(row.get("geojson"))?)
}

/// Get all the attributes of an OSM street except its geometry, as a JSON array of `[column, value]` pairs in
/// the table column order, `None` when the id is unknown
pub async fn get_osm_street_attributes_json(id: i32) -> Result<Option<String>> {
    let pool = get_shared_pool().await;
    let query = format!(
        r#"
        SELECT (
            SELECT json_agg(json_build_array(key, value) ORDER BY position)
            FROM json_each(row_to_json(s)) WITH ORDINALITY AS attribute(key, value, position)
            WHERE key <> 'geog'
        )::text AS attributes
        FROM {} s
        WHERE id = $1
        "#,
        openstreetmap::connection::get_full_streets_table()
    );
    let row = sqlx::query(&query).bind(id).fetch_optional(&pool).await?;
    Ok(row.map(|row| row.get("attributes")))
}

#[cfg(test)]
mod tests {
    // Note: Database integration tests are located in rust/backend/tests/
    // Run with: RUN_INTEGRATION_TESTS=true cargo test --test openstreetmap_integration_tests

    #[test]
    fn test_convert_osm_street_with_id_and_tags() {
        use shared::database_types::OsmStreetWithIdAndTagsDb;
        use shared::types::OsmStreetWithIdAndTags;

        let db_street = OsmStreetWithIdAndTagsDb {
            id: 1001,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some(66023),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: Some("Rue Sainte-Catherine Ouest".to_string()),
            name_right: Some("Rue Sainte-Catherine Est".to_string()),
            int_name: Some("Saint Catherine Street".to_string()),
            loc_name: Some("Ste-Cath".to_string()),
            nat_name: None,
            official_name: Some("Rue Sainte-Catherine".to_string()),
            old_name: Some("Rue Sainte-Catherine Ouest".to_string()),
            ref_name: None,
            reg_name: None,
            short_name: Some("Ste-Cath".to_string()),
            sorting_name: None,
            alt_name: Some("Sainte-Catherine".to_string()),
            nickname: None,
            proposed_name: None,
            localized_tags_json: Some(r#"[
                {"id": 1, "street_id": 1001, "language": "fr", "tag": "name", "value": "Rue Sainte-Catherine"},
                {"id": 2, "street_id": 1001, "language": "en", "tag": "name", "value": "Saint Catherine Street"},
                {"id": 3, "street_id": 1001, "language": "fr", "tag": "alt_name", "value": "Ste-Catherine"}
            ]"#.to_string()),
        };

        let converted: OsmStreetWithIdAndTags = db_street.into();

        assert_eq!(converted.id, 1001);
        assert_eq!(converted.osm_id, "way/12345");
        assert_eq!(converted.element_type, "way");
        assert_eq!(converted.element_id, 12345);
        assert_eq!(converted.highway, Some("residential".to_string()));
        assert_eq!(converted.name, Some("Rue Sainte-Catherine".to_string()));

        // Test localized tags structure
        assert_eq!(converted.localized_tags.len(), 2); // fr and en

        // Test French tags
        let fr_tags = converted.localized_tags.get("fr").unwrap();
        assert_eq!(fr_tags.get("name").unwrap(), "Rue Sainte-Catherine");
        assert_eq!(fr_tags.get("alt_name").unwrap(), "Ste-Catherine");

        // Test English tags
        let en_tags = converted.localized_tags.get("en").unwrap();
        assert_eq!(en_tags.get("name").unwrap(), "Saint Catherine Street");
    }

    #[test]
    fn test_convert_osm_street_with_id_and_tags_no_localized_tags() {
        use shared::database_types::OsmStreetWithIdAndTagsDb;
        use shared::types::OsmStreetWithIdAndTags;

        let db_street = OsmStreetWithIdAndTagsDb {
            id: 1002,
            osm_id: "way/67890".to_string(),
            element_type: "way".to_string(),
            element_id: 67890,
            municipality_code: Some(66023),
            highway: Some("primary".to_string()),
            name: Some("Boulevard René-Lévesque".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            localized_tags_json: None, // No localized tags
        };

        let converted: OsmStreetWithIdAndTags = db_street.into();

        assert_eq!(converted.id, 1002);
        assert_eq!(converted.osm_id, "way/67890");
        assert_eq!(converted.element_type, "way");
        assert_eq!(converted.element_id, 67890);
        assert_eq!(converted.highway, Some("primary".to_string()));
        assert_eq!(converted.name, Some("Boulevard René-Lévesque".to_string()));
        assert_eq!(converted.localized_tags.len(), 0); // No localized tags
    }

    #[test]
    fn test_convert_malformed_localized_tags_json() {
        use shared::database_types::OsmStreetWithIdAndTagsDb;
        use shared::types::OsmStreetWithIdAndTags;

        let db_street = OsmStreetWithIdAndTagsDb {
            id: 1003,
            osm_id: "way/99999".to_string(),
            element_type: "way".to_string(),
            element_id: 99999,
            municipality_code: Some(66023),
            highway: Some("residential".to_string()),
            name: Some("Test Street".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            localized_tags_json: Some("invalid json".to_string()), // Malformed JSON
        };

        let converted: OsmStreetWithIdAndTags = db_street.into();

        // Should handle malformed JSON gracefully
        assert_eq!(converted.localized_tags.len(), 0);
        assert_eq!(converted.name, Some("Test Street".to_string()));
    }

    #[test]
    fn test_localized_tags_organization() {
        use shared::database_types::OsmStreetWithIdAndTagsDb;
        use shared::types::OsmStreetWithIdAndTags;

        let db_street = OsmStreetWithIdAndTagsDb {
            id: 1004,
            osm_id: "way/11111".to_string(),
            element_type: "way".to_string(),
            element_id: 11111,
            municipality_code: Some(66023),
            highway: Some("residential".to_string()),
            name: Some("Multi Language Street".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            localized_tags_json: Some(r#"[
                {"id": 1, "street_id": 1004, "language": "fr", "tag": "name", "value": "Rue Multilingue"},
                {"id": 2, "street_id": 1004, "language": "fr", "tag": "alt_name", "value": "Rue Multi"},
                {"id": 3, "street_id": 1004, "language": "fr", "tag": "old_name", "value": "Ancienne Rue"},
                {"id": 4, "street_id": 1004, "language": "en", "tag": "name", "value": "Multilingual Street"},
                {"id": 5, "street_id": 1004, "language": "en", "tag": "alt_name", "value": "Multi Street"},
                {"id": 6, "street_id": 1004, "language": "es", "tag": "name", "value": "Calle Multilingüe"}
            ]"#.to_string()),
        };

        let converted: OsmStreetWithIdAndTags = db_street.into();

        // Should have 3 languages
        assert_eq!(converted.localized_tags.len(), 3);
        assert!(converted.localized_tags.contains_key("fr"));
        assert!(converted.localized_tags.contains_key("en"));
        assert!(converted.localized_tags.contains_key("es"));

        // Test French tags (3 different tag types)
        let fr_tags = converted.localized_tags.get("fr").unwrap();
        assert_eq!(fr_tags.len(), 3);
        assert_eq!(fr_tags.get("name").unwrap(), "Rue Multilingue");
        assert_eq!(fr_tags.get("alt_name").unwrap(), "Rue Multi");
        assert_eq!(fr_tags.get("old_name").unwrap(), "Ancienne Rue");

        // Test English tags (2 tag types)
        let en_tags = converted.localized_tags.get("en").unwrap();
        assert_eq!(en_tags.len(), 2);
        assert_eq!(en_tags.get("name").unwrap(), "Multilingual Street");
        assert_eq!(en_tags.get("alt_name").unwrap(), "Multi Street");

        // Test Spanish tags (1 tag type)
        let es_tags = converted.localized_tags.get("es").unwrap();
        assert_eq!(es_tags.len(), 1);
        assert_eq!(es_tags.get("name").unwrap(), "Calle Multilingüe");
    }
}
