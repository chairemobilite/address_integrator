mod common;

// Municipality codes of the tests, deleted with their combined streets and addresses before and after:
// 98750, 98751. Run with: RUN_INTEGRATION_TESTS=true cargo test --test combined_addresses_integration_tests

use backend::db::combined::combined_addresses_queries::{
    save_validated_addresses, update_combined_address_geogs, GeogUpdate,
};
use backend::db::combined::connection::{
    get_full_combined_addresses_table, get_full_combined_streets_table,
};
use backend::db::combined::streets_crud::upsert_combined;
use serde_json::json;
use shared::types::address_validation::UniqueAddress;
use shared::types::combined_streets::CombinedStreet;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98751;
/// Municipality of the saved addresses, apart since the tests can run at the same time
const SAVED_MUNICIPALITY_CODE: i32 = 98750;

/// Delete the combined streets of a test municipality, with their addresses (cascade)
async fn cleanup(pool: &Pool<Postgres>, municipality_code: i32) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .execute(pool)
    .await
    .unwrap();
}

/// Insert a combined address, without point, on the combined street
async fn insert_address(pool: &Pool<Postgres>, street_id: i32, civic_number: i32) -> i32 {
    sqlx::query_scalar(&format!(
        "INSERT INTO {} (combined_street_id, civic_number, municipality_code)
         VALUES ($1, $2, $3) RETURNING id",
        get_full_combined_addresses_table()
    ))
    .bind(street_id)
    .bind(civic_number)
    .bind(MUNICIPALITY_CODE)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Longitude, latitude, entrance aligned, approximate and largest error of a combined address
type SavedGeog = (
    Option<f64>,
    Option<f64>,
    Option<bool>,
    Option<bool>,
    Option<i32>,
);

#[tokio::test]
async fn test_update_combined_address_geogs() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool, MUNICIPALITY_CODE).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();

    let street_id: i32 = sqlx::query_scalar(&format!(
        "INSERT INTO {} (normalized, municipality_code) VALUES ('rue du test', $1) RETURNING id",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .fetch_one(&pool)
    .await
    .unwrap();
    let first = insert_address(&pool, street_id, 10).await;
    let second = insert_address(&pool, street_id, 20).await;
    let untouched = insert_address(&pool, street_id, 30).await;

    // (id, longitude, latitude, entrance aligned, largest error of an approximate point); the last id does not exist
    let cases = [
        (first, -73.5, 45.5, Some(true), Some(30)),
        (second, -73.6, 45.6, None, None),
        (-1, -73.7, 45.7, Some(false), None),
    ];
    let updates: Vec<GeogUpdate> = cases
        .iter()
        .map(
            |&(id, longitude, latitude, entrance_aligned, max_error_m)| GeogUpdate {
                id,
                wkt: format!("POINT({longitude} {latitude})"),
                entrance_aligned,
                approximate: max_error_m.map(|_| true),
                max_error_m,
            },
        )
        .collect();
    assert_eq!(update_combined_address_geogs(&updates).await.unwrap(), 2);
    assert_eq!(update_combined_address_geogs(&[]).await.unwrap(), 0);

    let expected = [
        (first, Some((-73.5, 45.5)), Some(true), Some(30)),
        (second, Some((-73.6, 45.6)), None, None),
        (untouched, None, None, None),
    ];
    for (id, point, entrance_aligned, max_error_m) in expected {
        let (longitude, latitude, aligned, approximate, error) =
            sqlx::query_as::<_, SavedGeog>(&format!(
                "SELECT ST_X(geog::geometry), ST_Y(geog::geometry), geog_entrance_aligned,
                     geog_approximate, geog_approximate_max_error_distance_m
                 FROM {} WHERE id = $1",
                get_full_combined_addresses_table()
            ))
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(longitude.zip(latitude), point, "{id}");
        assert_eq!(aligned, entrance_aligned, "{id}");
        assert_eq!(
            (approximate, error),
            (max_error_m.map(|_| true), max_error_m),
            "{id}"
        );
    }

    cleanup(&pool, MUNICIPALITY_CODE).await;
}

#[tokio::test]
async fn test_save_validated_addresses() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool, SAVED_MUNICIPALITY_CODE).await;
    common::ensure_test_municipality_exists(&pool, SAVED_MUNICIPALITY_CODE)
        .await
        .unwrap();
    let mut street = CombinedStreet {
        normalized: "rue du test".to_string(),
        municipality_code: Some(SAVED_MUNICIPALITY_CODE),
        ..Default::default()
    };
    let (street_id, _) = upsert_combined(&street).await.unwrap();
    street.id = Some(street_id);

    // Two addresses of the RQA matched with the property registry, the point of the second one not on its entrance
    let [saved, unaligned] = [(10, true), (12, false)].map(|(civic_number, entrance_aligned)| {
        let mut address = UniqueAddress::new_with_postal(
            civic_number,
            None,
            Some("A".to_string()),
            "rue du test".to_string(),
            SAVED_MUNICIPALITY_CODE,
            Some("H0H0H0".to_string()),
            Some("Ville du test".to_string()),
        );
        address.add_data_source("RQA");
        address.add_data_source("Property Registry");
        address.set_pr_match_type("exact_match");
        address.add_rqa_id(format!("rqa-{civic_number}"));
        address.pr_latitude = Some(45.5);
        address.pr_longitude = Some(-73.5);
        address.pr_geog_changed_entrance_aligned = Some(entrance_aligned);
        address.pr_geog_approximate = Some(true);
        address.pr_geog_approximate_max_error_distance_m = Some(42);
        address
    });
    assert_eq!(
        save_validated_addresses(&street, &[saved, unaligned])
            .await
            .unwrap(),
        1
    );

    let rows: Vec<serde_json::Value> = sqlx::query_scalar(&format!(
        "SELECT to_jsonb(address) - 'id' - 'uuid' - 'combined_street_id' - 'created_at' - 'geog'
             || jsonb_build_object('point', ST_AsText(geog))
         FROM {} address WHERE combined_street_id = $1",
        get_full_combined_addresses_table()
    ))
    .bind(street_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [json!({
            "unit_number": null,
            "civic_number": 10,
            "civic_number_suffix": "A",
            "municipality_code": SAVED_MUNICIPALITY_CODE,
            "postal_code": "H0H 0H0",
            "postal_municipality_name": "Ville du test",
            "is_in_pr": true,
            "is_in_dgeq": false,
            "is_in_osm": false,
            "is_in_rqa": true,
            "is_in_oda": false,
            "dgeq_no_sequence": null,
            "stat_can_oda_original_id": null,
            "rqa_id": "rqa-10",
            "geog_entrance_aligned": true,
            "geog_approximate": true,
            "geog_approximate_max_error_distance_m": 42,
            "point": "POINT(-73.5 45.5)",
            "updated_at": null
        })]
    );

    cleanup(&pool, SAVED_MUNICIPALITY_CODE).await;
}
