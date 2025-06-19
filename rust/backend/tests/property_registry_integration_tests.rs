//! Property Registry Integration Tests
//!
//! Tests for Property Registry database operations including:
//! - Property Registry main table CRUD operations
//! - Property Registry addresses table CRUD operations
//! - PostGIS spatial operations (ST_GeogFromText, ST_Distance, ST_DWithin, etc.)
//! - Business logic query functions
//! - Proper test isolation with unique ID ranges
//!
//! Test ID Ranges:
//! - Property Registry records: 2000000-2000999
//! - Property Registry addresses: 2001000-2001999
//! - Spatial operations: 2002000-2002999
//! - Query functions: 2003000-2003999
//! - Lookup table operations: 2004000-2004999
//! - Complex queries: 2005000-2005999
//! - Comprehensive cleanup: 2006000-2006999

mod common;

use backend::db::property_registry::connection::get_full_property_registry_table;
use sqlx::{Pool, Postgres, Row};

/// Fast minimal insert with only essential fields
async fn insert_minimal_property_registry_record(
    pool: &Pool<Postgres>,
    id_provinc: &str,
    addresses_text: &str,
    code_mun: Option<&str>,
    longitude: f64,
    latitude: f64,
) -> Result<(), sqlx::Error> {
    let table_name = get_full_property_registry_table();
    let point_wkt = format!("POINT({} {})", longitude, latitude);

    // Minimal insert with only required fields
    let query = format!(
        r#"INSERT INTO {} (id_provinc, geog, addresses_text, code_mun) 
           VALUES ($1, ST_GeogFromText($2), $3, $4)"#,
        table_name
    );

    sqlx::query(&query)
        .bind(id_provinc)
        .bind(&point_wkt)
        .bind(addresses_text)
        .bind(code_mun)
        .execute(pool)
        .await?;

    Ok(())
}

/// Fast cleanup using simple DELETE
async fn fast_cleanup_test_data(pool: &Pool<Postgres>) -> Result<(), sqlx::Error> {
    let property_table = get_full_property_registry_table();

    // Use simple DELETE with LIKE pattern
    sqlx::query(&format!(
        "DELETE FROM {} WHERE id_provinc LIKE 'TEST-%'",
        property_table
    ))
    .execute(pool)
    .await?;

    Ok(())
}

#[tokio::test]
async fn test_property_registry_fast_basic_operations() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await; // Use test pool

    // Fast cleanup first
    fast_cleanup_test_data(&pool).await.ok(); // Ignore errors if tables are empty

    let id_provinc = "TEST-001";
    let addresses_text = "123 Test Street";
    let code_mun = Some("66023");
    let coords = (-73.5656, 45.5088);

    println!("🔄 Fast INSERT test...");
    insert_minimal_property_registry_record(
        &pool,
        id_provinc,
        addresses_text,
        code_mun,
        coords.0,
        coords.1,
    )
    .await
    .expect("Failed to insert minimal record");
    println!("✅ Fast INSERT successful");

    println!("🔄 Fast SELECT test...");
    let table_name = get_full_property_registry_table();
    let row = sqlx::query(&format!(
        "SELECT id_provinc, addresses_text FROM {} WHERE id_provinc = $1",
        table_name
    ))
    .bind(id_provinc)
    .fetch_one(&pool)
    .await
    .expect("Failed to select record");

    assert_eq!(row.get::<String, _>("id_provinc"), id_provinc);
    println!("✅ Fast SELECT successful");

    println!("🔄 Fast UPDATE test...");
    sqlx::query(&format!(
        "UPDATE {} SET addresses_text = $1 WHERE id_provinc = $2",
        table_name
    ))
    .bind("Updated Address")
    .bind(id_provinc)
    .execute(&pool)
    .await
    .expect("Failed to update record");
    println!("✅ Fast UPDATE successful");

    println!("🔄 Fast DELETE test...");
    sqlx::query(&format!("DELETE FROM {} WHERE id_provinc = $1", table_name))
        .bind(id_provinc)
        .execute(&pool)
        .await
        .expect("Failed to delete record");
    println!("✅ Fast DELETE successful");

    // Close the pool
    pool.close().await;

    println!("✅ Fast basic operations completed in minimal time!");
}

#[tokio::test]
async fn test_property_registry_spatial_operations() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    let id_provinc = "TEST-002";
    let coords = (-73.5656, 45.5088);

    // Insert test record
    insert_minimal_property_registry_record(
        &pool,
        id_provinc,
        "Spatial Test Address",
        Some("66023"),
        coords.0,
        coords.1,
    )
    .await
    .expect("Failed to insert spatial test record");

    let table_name = get_full_property_registry_table();

    // Test spatial query
    let spatial_row = sqlx::query(&format!(
        "SELECT id_provinc, ST_X(geog::geometry) as lon, ST_Y(geog::geometry) as lat FROM {} WHERE id_provinc = $1",
        table_name
    ))
    .bind(id_provinc)
    .fetch_one(&pool)
    .await
    .expect("Failed to execute spatial query");

    let lon: f64 = spatial_row.get("lon");
    let lat: f64 = spatial_row.get("lat");

    assert!((lon - coords.0).abs() < 0.0001);
    assert!((lat - coords.1).abs() < 0.0001);

    // Cleanup
    sqlx::query(&format!("DELETE FROM {} WHERE id_provinc = $1", table_name))
        .bind(id_provinc)
        .execute(&pool)
        .await
        .expect("Failed to cleanup spatial test");

    // Close the pool
    pool.close().await;

    println!("✅ Spatial operations test completed successfully!");
}

#[tokio::test]
async fn test_property_registry_cleanup_all_data() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    fast_cleanup_test_data(&pool)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    println!("✅ Cleanup completed successfully!");
}
