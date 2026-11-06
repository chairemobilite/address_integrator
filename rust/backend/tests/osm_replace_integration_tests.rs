mod common;

// Replacement of the OSM data of a municipality, all of it or within bounds. Each test has its own
// municipality, deleted with its OSM data before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_replace_integration_tests

use backend::db::get_shared_pool;
use backend::db::openstreetmap::addresses_replace::store_addresses;
use backend::db::openstreetmap::connection::get_full_addresses_table;
use backend::db::quebec_municipalities::connection::get_full_municipalities_table;
use serde_json::{json, Value};

/// Municipality of the addresses test
const ADDRESSES_MUNICIPALITY: i32 = 98754;
/// Boundary of the test municipalities: a square of 0.1 degree
const BOUNDARY: &str =
    "MULTIPOLYGON(((-73.6 45.5, -73.5 45.5, -73.5 45.6, -73.6 45.6, -73.6 45.5)))";
/// West half of the municipality
const WEST_HALF: [f64; 4] = [-73.6, 45.5, -73.55, 45.6];
/// Points in the west half, in the east half and outside the municipality
const WEST: (f64, f64) = (-73.58, 45.55);
const EAST: (f64, f64) = (-73.52, 45.55);
const OUTSIDE: (f64, f64) = (-73.4, 45.55);
/// OSM ids of the addresses test
const OSM_IDS: [&str; 3] = ["node/990000000001", "node/990000000002", "way/990000000003"];

/// Delete the test municipality, then insert it again unless `insert` is false
async fn reset_municipality(code: i32, insert: bool) {
    let pool = get_shared_pool(None).await;
    let table = get_full_municipalities_table();
    sqlx::query(&format!("DELETE FROM {table} WHERE code_int = $1"))
        .bind(code)
        .execute(&pool)
        .await
        .unwrap();
    if insert {
        sqlx::query(&format!(
            "INSERT INTO {table} (code, code_int, name, geog) VALUES ($1, $2, 'Test', ST_GeogFromText($3))"
        ))
        .bind(code.to_string())
        .bind(code)
        .bind(BOUNDARY)
        .execute(&pool)
        .await
        .unwrap();
    }
}

/// Delete the test addresses
async fn delete_addresses() {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1 OR osm_id = ANY($2)",
        get_full_addresses_table()
    ))
    .bind(ADDRESSES_MUNICIPALITY)
    .bind(OSM_IDS)
    .execute(&get_shared_pool(None).await)
    .await
    .unwrap();
}

/// Overpass `out center` element with a housenumber at a point
fn element(osm_id: &str, housenumber: &str, (lon, lat): (f64, f64)) -> Value {
    let (element_type, id) = osm_id.split_once('/').unwrap();
    let id: i64 = id.parse().unwrap();
    let tags = json!({"addr:housenumber": housenumber, "addr:street": "Rue A"});
    if element_type == "node" {
        json!({"type": "node", "id": id, "lat": lat, "lon": lon, "tags": tags})
    } else {
        json!({"type": element_type, "id": id, "center": {"lat": lat, "lon": lon}, "tags": tags})
    }
}

/// Stored `(osm_id, housenumber)` of the test municipality
async fn stored() -> Vec<(String, String)> {
    sqlx::query_as(&format!(
        "SELECT osm_id, housenumber FROM {} WHERE municipality_code = $1 ORDER BY osm_id",
        get_full_addresses_table()
    ))
    .bind(ADDRESSES_MUNICIPALITY)
    .fetch_all(&get_shared_pool(None).await)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_store_addresses() {
    skip_if_no_integration_tests!();
    delete_addresses().await;
    reset_municipality(ADDRESSES_MUNICIPALITY, true).await;

    let row = |osm_id: &str, housenumber: &str| (osm_id.to_string(), housenumber.to_string());
    // (elements, bounds, records stored, expected addresses of the municipality), in sequence
    let cases = [
        // The whole municipality: the address outside the boundary is skipped
        (
            vec![
                element(OSM_IDS[0], "1", WEST),
                element(OSM_IDS[1], "2", EAST),
                element(OSM_IDS[2], "3", OUTSIDE),
            ],
            None,
            2,
            vec![row(OSM_IDS[0], "1"), row(OSM_IDS[1], "2")],
        ),
        // The west half: the address of the east half is kept, the moved way is added
        (
            vec![
                element(OSM_IDS[0], "10", WEST),
                element(OSM_IDS[2], "30", WEST),
            ],
            Some(WEST_HALF),
            2,
            vec![
                row(OSM_IDS[0], "10"),
                row(OSM_IDS[1], "2"),
                row(OSM_IDS[2], "30"),
            ],
        ),
        // The west half without addresses: those of the west half are deleted
        (Vec::new(), Some(WEST_HALF), 0, vec![row(OSM_IDS[1], "2")]),
        // The whole municipality without addresses
        (Vec::new(), None, 0, Vec::new()),
    ];
    for (index, (elements, bounds, count, expected)) in cases.into_iter().enumerate() {
        let pool = get_shared_pool(None).await;
        let mut transaction = pool.begin().await.unwrap();
        let stored_count = store_addresses(
            &mut transaction,
            ADDRESSES_MUNICIPALITY,
            &json!({ "elements": elements }),
            bounds,
        )
        .await
        .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(stored_count, count, "count of case {index}");
        assert_eq!(stored().await, expected, "case {index}");
    }

    delete_addresses().await;
    reset_municipality(ADDRESSES_MUNICIPALITY, false).await;
}
