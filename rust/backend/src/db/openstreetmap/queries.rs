use anyhow::Result;
use shared::database_types::OsmStreetWithIdAndTagsDb;
use shared::types::OsmStreetWithIdAndTags;
use sqlx::{Pool, Postgres, Row};

use crate::db::get_shared_pool;
use crate::db::openstreetmap;

/// Fetch street data from OpenStreetMap with localized tags in a single query
pub async fn fetch_osm_streets_by_municipality_code(
    municipality_code: i32,
) -> Result<Vec<OsmStreetWithIdAndTags>> {
    fetch_osm_streets_by_municipality_code_with_pool(municipality_code, None).await
}

/// Fetch street data from OpenStreetMap with localized tags in a single query
/// Optionally accepts a custom pool for testing
pub async fn fetch_osm_streets_by_municipality_code_with_pool(
    municipality_code: i32,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<OsmStreetWithIdAndTags>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => &get_shared_pool(None, Some(false)).await,
    };

    let streets_table = openstreetmap::connection::get_full_streets_table();
    let localized_tags_table = openstreetmap::connection::get_full_localized_tags_table();

    let query = format!(
        r#"
        SELECT 
            s.id, s.osm_id, s.element_type, s.element_id, s.municipality_code, s.highway,
            s.name, s.name_left, s.name_right, s.int_name, s.loc_name, s.nat_name,
            s.official_name, s.old_name, s.ref_name, s.reg_name, s.short_name,
            s.sorting_name, s.alt_name, s.nickname, s.proposed_name,
            ST_AsText(s.geog::geometry) as geog,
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
                 s.sorting_name, s.alt_name, s.nickname, s.proposed_name, s.geog
        ORDER BY s.id
        "#,
        streets_table, localized_tags_table
    );

    let streets_db = sqlx::query_as::<_, OsmStreetWithIdAndTagsDb>(&query)
        .bind(municipality_code)
        .fetch_all(pool)
        .await?;

    // Convert database types to shared types using From trait
    let streets = streets_db
        .into_iter()
        .map(|db| OsmStreetWithIdAndTags::from(db))
        .collect();

    Ok(streets)
}

/// Simple street name record from OpenStreetMap
#[derive(Debug, Clone)]
pub struct OsmStreetName {
    pub municipality_code: i32,
    pub street_name: String,
    pub alt_names: Vec<String>,
    pub osm_ids: Option<Vec<String>>,
}

/// Fetch street names from OpenStreetMap by municipality code
pub async fn fetch_street_names_by_municipality_code(
    municipality_code: i32,
    include_osm_ids: bool,
) -> Result<Vec<OsmStreetName>> {
    fetch_street_names_by_municipality_code_with_pool(municipality_code, include_osm_ids, None)
        .await
}

/// Fetch street names from OpenStreetMap by municipality code with optional custom pool
pub async fn fetch_street_names_by_municipality_code_with_pool(
    municipality_code: i32,
    include_osm_ids: bool,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<OsmStreetName>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => &get_shared_pool(None, Some(false)).await,
    };

    let osm_ids_clause = if include_osm_ids { ", osm_ids" } else { "" };

    // Use the new view for street names
    let view_name = "openstreetmap_street_names_by_municipality_code";

    // Query to get street names from the new view
    let query = format!(
        r#"
        SELECT 
            municipality_code,
            street_name,
            alt_names
            {}
        FROM "{}"."{}"
        WHERE municipality_code = $1
        ORDER BY street_name
        "#,
        osm_ids_clause,
        openstreetmap::connection::get_schema(),
        view_name
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = OsmStreetName {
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

#[cfg(test)]
mod tests {
    use geo_types::{Coord, LineString};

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
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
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

        assert_eq!(
            converted.geog,
            Some(LineString::new(vec![
                Coord {
                    x: -73.5456,
                    y: 45.5088
                },
                Coord {
                    x: -73.5432,
                    y: 45.5076
                }
            ]))
        );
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
            geog: None,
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
        assert_eq!(converted.geog, None);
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
            geog: None,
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
            geog: None,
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
