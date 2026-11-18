mod common;

// RQA address without property registry address in a municipality, or a map view, without any property registry
// address at its civic number: it is among the addresses of the address validation, not combined. The test combined
// street and RQA address are deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_without_pr_units_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::{
    get_matched_addresses_geojson, get_municipality_addresses_geojson,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98767;
const STREET: &str = "Allée du Test";
const RQA_ID: &str = "rqa-without-pr-units-test";
const RQA_POINT: [f64; 2] = [-61.5, 47.5];
/// Map view of about 150 m by 220 m around the RQA address: `[west, south, east, north]`
const VIEW: [f64; 4] = [-61.501, 47.499, -61.499, 47.501];

/// Delete the test combined street and RQA address
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// (whether combined, reason) of the features of the test RQA address
fn rqa_features(geojson: &Value) -> Vec<Value> {
    geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|feature| feature["properties"]["identifiant_unique_adresse"] == RQA_ID)
        .map(|feature| {
            let properties = &feature["properties"];
            json!({ "combinee": properties["combinee"], "raison": properties["raison"] })
        })
        .collect()
}

#[tokio::test]
async fn test_rqa_address_without_pr_units() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, is_complete) \
         VALUES ($1, $2, $3, $3, true)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(parse_street(STREET, MUNICIPALITY_CODE).unwrap().normalized)
    .bind(STREET)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, categorie, geog) \
         VALUES ($1, $2, 7, $3, 'RESI', ST_Point($4, $5, 4326)::geography)",
        get_full_rqa_table()
    ))
    .bind(RQA_ID)
    .bind(MUNICIPALITY_CODE)
    .bind(STREET)
    .bind(RQA_POINT[0])
    .bind(RQA_POINT[1])
    .execute(&pool)
    .await
    .unwrap();

    let expected = vec![json!({ "combinee": false, "raison": "not_in_pr" })];
    assert_eq!(
        rqa_features(
            &get_municipality_addresses_geojson(MUNICIPALITY_CODE)
                .await
                .unwrap()
        ),
        expected,
        "in the whole municipality"
    );
    assert_eq!(
        rqa_features(&get_matched_addresses_geojson(VIEW).await.unwrap()),
        expected,
        "in the map view"
    );

    cleanup(&pool).await;
}
