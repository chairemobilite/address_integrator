mod common;

// Municipality code of the test, deleted with its combined streets and addresses before and after:
// 98751. Run with: RUN_INTEGRATION_TESTS=true cargo test --test combined_addresses_integration_tests

use backend::db::combined::combined_addresses_queries::{
    update_combined_address_geogs, GeogUpdate,
};
use backend::db::combined::connection::{
    get_full_combined_addresses_table, get_full_combined_streets_table,
};
use backend::db::get_shared_pool;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98751;

/// Delete the combined streets of the test municipality, with their addresses (cascade)
async fn cleanup(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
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

#[tokio::test]
async fn test_update_combined_address_geogs() {
    skip_if_no_integration_tests!();
    let pool = get_shared_pool(None).await;
    cleanup(&pool).await;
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

    // (id, longitude, latitude, entrance aligned); the last id does not exist
    let cases = [
        (first, -73.5, 45.5, Some(true)),
        (second, -73.6, 45.6, None),
        (-1, -73.7, 45.7, Some(false)),
    ];
    let updates: Vec<GeogUpdate> = cases
        .iter()
        .map(|&(id, longitude, latitude, entrance_aligned)| GeogUpdate {
            id,
            wkt: format!("POINT({longitude} {latitude})"),
            entrance_aligned,
        })
        .collect();
    assert_eq!(update_combined_address_geogs(&updates).await.unwrap(), 2);
    assert_eq!(update_combined_address_geogs(&[]).await.unwrap(), 0);

    let expected = [
        (first, Some((-73.5, 45.5)), Some(true)),
        (second, Some((-73.6, 45.6)), None),
        (untouched, None, None),
    ];
    for (id, point, entrance_aligned) in expected {
        let (longitude, latitude, aligned): (Option<f64>, Option<f64>, Option<bool>) =
            sqlx::query_as(&format!(
                "SELECT ST_X(geog::geometry), ST_Y(geog::geometry), geog_entrance_aligned
                 FROM {} WHERE id = $1",
                get_full_combined_addresses_table()
            ))
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(longitude.zip(latitude), point, "{id}");
        assert_eq!(aligned, entrance_aligned, "{id}");
    }

    cleanup(&pool).await;
}
