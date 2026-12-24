mod common;

// Report of a municipality. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test municipality_report_integration_tests

use backend::db::combined::municipality_report::get_municipality_report;
use backend::db::openstreetmap::connection::get_full_address_interpolations_table;

/// Municipality of the test, without streets nor addresses
const MUNICIPALITY_CODE: i32 = 98792;

#[tokio::test]
async fn test_report_has_the_address_interpolation_lines() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    let table = get_full_address_interpolations_table();
    let delete = async || {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(&pool)
            .await
            .unwrap();
    };
    delete().await;
    sqlx::query(&format!(
        "INSERT INTO {table} (osm_id, element_id, municipality_code, interpolation, node_ids, housenumbers, \
         street, geog) VALUES ('way/990000000041', 990000000041, $1, 'odd', '{{1,2}}', '{{1,NULL}}', 'Rue A', \
         ST_GeogFromText('LINESTRING(-73.58 45.55, -73.57 45.55)'))"
    ))
    .bind(MUNICIPALITY_CODE)
    .execute(&pool)
    .await
    .unwrap();

    let report = get_municipality_report(MUNICIPALITY_CODE).await.unwrap();
    delete().await;

    let section = report
        .sections
        .iter()
        .find(|section| section.title == "Lignes d’interpolation d’adresses d’OSM")
        .expect("section of the address interpolation lines");
    // To delete, to keep, to check: the line has a single housenumber and no address
    let counts: Vec<&str> = section.tables[0]
        .rows
        .iter()
        .map(|row| row[1].as_str())
        .collect();
    assert_eq!(counts, ["0", "0", "1"]);
}
