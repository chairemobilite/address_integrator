mod common;

// Save the postal code, city and suburb of OSM elements in the OSM addresses table, on each of its rows (one per
// housenumber). The test addresses are deleted before and after. Nothing is sent to OSM.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_address_tags_integration_tests

use backend::db::openstreetmap::address_tags::save_address_tags;
use backend::db::openstreetmap::connection::get_full_addresses_table;
use backend::db::openstreetmap::osm_changeset::{Element, Node};
use sqlx::{Pool, Postgres};
use std::collections::BTreeMap;

const SAVED_ID: i64 = 990000000031;
const OTHER_ID: i64 = 990000000032;

async fn cleanup(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE element_id IN ($1, $2)",
        get_full_addresses_table()
    ))
    .bind(SAVED_ID)
    .bind(OTHER_ID)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_save_address_tags() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    for (id, housenumber) in [(SAVED_ID, "10"), (SAVED_ID, "12"), (OTHER_ID, "14")] {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, geog) \
             VALUES ('node/' || $1::text, 'node', $1, $2, 'Rue A', ST_GeogFromText('POINT(-73.5 45.5)'))",
            get_full_addresses_table()
        ))
        .bind(id)
        .bind(housenumber)
        .execute(&pool)
        .await
        .unwrap();
    }
    save_address_tags(&[Element::Node(Node {
        id: SAVED_ID,
        version: 1,
        lat: 45.5,
        lon: -73.5,
        tags: BTreeMap::from([
            ("addr:postcode".to_string(), "G4T 1A1".to_string()),
            ("addr:suburb".to_string(), "Chomedey".to_string()),
        ]),
    })])
    .await
    .unwrap();
    type Row = (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT housenumber, street, postcode, city, suburb FROM {} WHERE element_id IN ($1, $2) \
         ORDER BY housenumber",
        get_full_addresses_table()
    ))
    .bind(SAVED_ID)
    .bind(OTHER_ID)
    .fetch_all(&pool)
    .await
    .unwrap();
    let row = |housenumber: &str, postcode: Option<&str>, suburb: Option<&str>| {
        let [postcode, suburb] = [postcode, suburb].map(|value| value.map(str::to_string));
        let street = "Rue A".to_string();
        (housenumber.to_string(), street, postcode, None, suburb)
    };
    let expected = [
        row("10", Some("G4T 1A1"), Some("Chomedey")),
        row("12", Some("G4T 1A1"), Some("Chomedey")),
        row("14", None, None),
    ];
    assert_eq!(rows, expected);
    cleanup(&pool).await;
}
