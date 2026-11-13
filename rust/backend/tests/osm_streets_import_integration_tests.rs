mod common;

// OSM ids of the test, deleted with their localized tags before and after: way/990000000001 and
// way/990000000002. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_streets_import_integration_tests

use backend::db::openstreetmap::connection::{
    get_full_localized_tags_table, get_full_streets_table,
};
use backend::db::openstreetmap::streets_import::{insert_streets, parse_streets};
use serde_json::json;
use sqlx::{Pool, Postgres};

const OSM_IDS: [&str; 2] = ["way/990000000001", "way/990000000002"];

/// OSM id, name, bridge name, direction, geometry (WKT) and French localized name of a street
type StreetRow = (
    String,
    Option<String>,
    Option<String>,
    i16,
    String,
    Option<String>,
);

/// Delete the test streets, with their localized tags (cascade)
async fn cleanup(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE osm_id = ANY($1)",
        get_full_streets_table()
    ))
    .bind(OSM_IDS)
    .execute(pool)
    .await
    .unwrap();
}

/// Overpass response of the two test ways, the first one named `first_name`
fn response(first_name: &str) -> String {
    let geometry = json!([{"lat": 45.5, "lon": -73.6}, {"lat": 45.6, "lon": -73.5}]);
    json!({"elements": [
        {"type": "way", "id": 990000000001_i64, "geometry": geometry,
         "tags": {"name": first_name, "name:fr": first_name, "highway": "residential", "oneway": "yes"}},
        {"type": "way", "id": 990000000002_i64, "geometry": geometry,
         "tags": {"name": "Rue B", "highway": "service", "bridge:name": "Pont B"}},
    ]})
    .to_string()
}

/// Insert the streets of an Overpass response, returning the number of rows inserted or changed
async fn insert(pool: &Pool<Postgres>, response: &str) -> usize {
    let streets = parse_streets(response, Some(98753)).unwrap();
    let mut transaction = pool.begin().await.unwrap();
    let inserted = insert_streets(&mut transaction, &streets, 1).await.unwrap();
    transaction.commit().await.unwrap();
    inserted
}

#[tokio::test]
async fn test_insert_streets() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;

    // (first name, expected rows inserted or changed): unchanged streets are not updated
    let cases = [("Rue A", 2), ("Rue A", 0), ("Rue A2", 1)];
    for (first_name, expected) in cases {
        assert_eq!(
            insert(&pool, &response(first_name)).await,
            expected,
            "{first_name}"
        );
    }

    let rows: Vec<StreetRow> = sqlx::query_as(&format!(
        "SELECT s.osm_id, s.name, s.bridge_name, s.oneway, ST_AsText(s.geog), t.value
             FROM {} s LEFT JOIN {} t ON t.street_id = s.id AND t.language = 'fr' AND t.tag = 'name'
             WHERE s.osm_id = ANY($1) ORDER BY s.osm_id",
        get_full_streets_table(),
        get_full_localized_tags_table()
    ))
    .bind(OSM_IDS)
    .fetch_all(&pool)
    .await
    .unwrap();
    let line = "LINESTRING(-73.6 45.5,-73.5 45.6)".to_string();
    assert_eq!(
        rows,
        vec![
            (
                OSM_IDS[0].into(),
                Some("Rue A2".into()),
                None,
                1,
                line.clone(),
                Some("Rue A2".into())
            ),
            (
                OSM_IDS[1].into(),
                Some("Rue B".into()),
                Some("Pont B".into()),
                0,
                line,
                None
            ),
        ]
    );

    cleanup(&pool).await;
}
