mod common;

// Import of the OSM data with the `import-osm` CLI. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test import_osm_integration_tests

use axum::routing::post;
use axum::Router;
use backend::cli::import_osm::{import_osm, ImportOsmOptions};
use backend::cli::osm::existing_data::check_existing_osm_data;
use backend::db::openstreetmap::connection::{get_full_addresses_table, get_full_streets_table};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98775;

async fn delete_test_data(pool: &Pool<Postgres>) {
    for table in [get_full_addresses_table(), get_full_streets_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// The streets and the addresses of the municipality are replaced together: all of them are kept when the addresses
/// received cannot be imported, even if the streets, received first, were
#[tokio::test]
async fn test_failed_import_keeps_the_existing_data() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_test_data(&pool).await;
    for sql in [
        format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, highway, name) \
             VALUES ('way/990000000071', 'way', 990000000071, {MUNICIPALITY_CODE}, 'residential', 'Rue A')",
            get_full_streets_table()
        ),
        format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, housenumber, street, geog) \
             VALUES ('node/990000000072', 'node', 990000000072, {MUNICIPALITY_CODE}, '1', 'Rue A', \
             ST_GeogFromText('POINT(-73.58 45.55)'))",
            get_full_addresses_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    // Overpass server without street in the area, and with an invalid answer for its addresses
    let router = Router::new().route(
        "/",
        post(async |query: String| {
            if query.contains("highway") {
                r#"{ "elements": [] }"#
            } else {
                "{}"
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    std::env::set_var(
        "OVERPASS_API_URL",
        format!("http://{}/", listener.local_addr().unwrap()),
    );
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let import = import_osm(ImportOsmOptions {
        relation_id: Some("1".to_string()),
        municipality_code: Some(MUNICIPALITY_CODE),
        geojson_polygon_file: None,
        import_streets: true,
        import_addresses: true,
        import_buildings: false,
        batch_size: 1000,
        dry_run: false,
        truncate: true,
        skip_db: false,
        output_file: None,
        timeout: 10,
        yes: false,
    })
    .await;
    let existing_data = check_existing_osm_data(MUNICIPALITY_CODE).await.unwrap();
    delete_test_data(&pool).await;

    assert_eq!(
        import.unwrap_err().to_string(),
        "No elements found in Overpass API response"
    );
    assert_eq!(existing_data, (1, 1), "streets and addresses");
}
