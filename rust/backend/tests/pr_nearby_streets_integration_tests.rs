mod common;

// OSM street near the unit of a property registry street name: its name is the nearby street name of the property
// registry name, also once the street is renamed, and no longer once the unit is moved away. The test OSM street,
// property registry unit and address are deleted before and after, the property registry street names being
// refreshed. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_nearby_streets_integration_tests

use backend::db::openstreetmap::connection::get_full_streets_table;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::property_registry::nearby_streets::get_nearby_street_names;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98791;
const ID_PROVINC: &str = "98791000000000000001";
const OSM_ELEMENT_ID: i64 = 990000000091;
/// Maximum distance between the unit and a nearby street
const DISTANCE_METERS: f64 = 60.0;

/// Delete the test OSM street, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE element_id = $1",
        get_full_streets_table()
    ))
    .bind(OSM_ELEMENT_ID)
    .execute(pool)
    .await
    .unwrap();
    for table in [
        get_full_pr_addresses_table(),
        get_full_property_registry_table(),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE id_provinc = $1"))
            .bind(ID_PROVINC)
            .execute(pool)
            .await
            .unwrap();
    }
    refresh_street_names(pool).await;
}

/// Refresh the street names of the property registry addresses, a materialized view
async fn refresh_street_names(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "REFRESH MATERIALIZED VIEW {}",
        get_full_pr_street_names_view()
    ))
    .execute(pool)
    .await
    .unwrap();
}

/// OSM street names near the units of the property registry street names of the test municipality
async fn nearby_names(pool: &Pool<Postgres>) -> Vec<String> {
    let pr_names: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT street_name FROM {} WHERE municipality_code = $1",
        get_full_pr_street_names_view()
    ))
    .bind(MUNICIPALITY_CODE)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(pr_names.len(), 1, "one property registry street name");
    get_nearby_street_names(MUNICIPALITY_CODE, &pr_names, DISTANCE_METERS)
        .await
        .unwrap()
        .into_iter()
        .map(|(_, name)| name)
        .collect()
}

#[tokio::test]
async fn test_get_nearby_street_names_after_changes() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    // The OSM street passes about 15 m east of the point of the unit
    for sql in [
        format!(
            "INSERT INTO {} (id_provinc, code_int, geog) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, ST_Point(-61.5, 47.5, 4326)::geography)",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, 'ESSAI')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
             VALUES ('way/{OSM_ELEMENT_ID}', 'way', {OSM_ELEMENT_ID}, {MUNICIPALITY_CODE}, 'Rue de l''Essai', \
             ST_GeogFromText('LINESTRING(-61.4998 47.499, -61.4998 47.501)'))",
            get_full_streets_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;
    assert_eq!(nearby_names(&pool).await, ["Rue de l'Essai"]);

    sqlx::query(&format!(
        "UPDATE {} SET name = 'Rue de l''Essai Nord' WHERE element_id = $1",
        get_full_streets_table()
    ))
    .bind(OSM_ELEMENT_ID)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        nearby_names(&pool).await,
        ["Rue de l'Essai Nord"],
        "renamed street"
    );

    // About 1 km north of the street
    sqlx::query(&format!(
        "UPDATE {} SET geog = ST_Point(-61.5, 47.51, 4326)::geography WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        nearby_names(&pool).await,
        Vec::<String>::new(),
        "moved unit"
    );

    cleanup(&pool).await;
}
