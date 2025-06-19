mod common;
use backend::db::openstreetmap::connection::{
    get_localized_tags_table, get_schema, get_streets_table,
};
use backend::db::openstreetmap::queries::fetch_osm_streets_by_municipality_code_with_pool;
use sqlx::{Pool, Postgres};

/// Insert test street data for testing
async fn insert_test_street(pool: &Pool<Postgres>) -> Result<i32, sqlx::Error> {
    let schema = get_schema();
    let streets_table = get_streets_table();
    let localized_tags_table = get_localized_tags_table();

    let mut tx = pool.begin().await?;

    // Insert a test street
    let street_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            osm_id, element_type, element_id, municipality_code, highway,
            name, official_name, geog
        ) VALUES (
            'way/12345', 'way', 12345, '98765', 'residential',
            'Rue de Test', 'Rue de Test', 
            ST_GeomFromText('LINESTRING(-73.5456 45.5088,-73.5432 45.5076)', 4326)
        ) RETURNING id
        "#,
        schema, streets_table
    ))
    .fetch_one(&mut *tx)
    .await?;

    // Insert some localized tags
    sqlx::query(&format!(
        r#"
        INSERT INTO "{}"."{}" (street_id, language, tag, value) VALUES
        ($1, 'fr', 'name', 'Rue de Test'),
        ($1, 'en', 'name', 'Test Street'),
        ($1, 'fr', 'alt_name', 'Rue Test')
        "#,
        schema, localized_tags_table
    ))
    .bind(street_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(street_id)
}

/// Clean up test data
async fn cleanup_test_data(pool: &Pool<Postgres>) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    let streets_table = get_streets_table();

    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE osm_id LIKE 'way/12345%'"#,
        schema, streets_table
    ))
    .execute(pool)
    .await?;

    Ok(())
}

/// Integration tests for OpenStreetMap queries
/// These tests require a real database connection and should be run with:
/// RUN_INTEGRATION_TESTS=true cargo test --test openstreetmap_integration_tests
/// Or all tests: RUN_INTEGRATION_TESTS=true cargo test
#[tokio::test]
async fn test_fetch_osm_streets_by_municipality_code_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Setup test data
    let street_id = insert_test_street(&pool)
        .await
        .expect("Failed to insert test street");

    // Test the query function
    let result = fetch_osm_streets_by_municipality_code_with_pool(98765, Some(&pool)).await;

    // Cleanup test data
    cleanup_test_data(&pool)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(result.is_ok(), "Query should succeed: {:?}", result.err());
    let streets = result.unwrap();

    // Find our test street
    let test_street = streets.iter().find(|s| s.id == street_id);
    assert!(test_street.is_some(), "Test street should be found");

    let street = test_street.unwrap();
    assert_eq!(street.osm_id, "way/12345");
    assert_eq!(street.element_type, "way");
    assert_eq!(street.element_id, 12345);
    assert_eq!(street.municipality_code, Some(98765));
    assert_eq!(street.highway, Some("residential".to_string()));
    assert_eq!(street.name, Some("Rue de Test".to_string()));
    assert_eq!(street.official_name, Some("Rue de Test".to_string()));

    // Test localized tags structure
    assert_eq!(
        street.localized_tags.len(),
        2,
        "Should have French and English tags"
    );

    // Test French tags
    let fr_tags = street.localized_tags.get("fr").unwrap();
    assert_eq!(fr_tags.get("name").unwrap(), "Rue de Test");
    assert_eq!(fr_tags.get("alt_name").unwrap(), "Rue Test");

    // Test English tags
    let en_tags = street.localized_tags.get("en").unwrap();
    assert_eq!(en_tags.get("name").unwrap(), "Test Street");

    // Test geometry - the geog field should be a LineString
    assert!(street.geog.is_some(), "Geometry should be present");
    let line_string = street.geog.as_ref().unwrap();
    assert_eq!(line_string.0.len(), 2, "LineString should have 2 points");
    assert!(
        (line_string.0[0].x - (-73.5456)).abs() < 0.0001,
        "First point x coordinate should be -73.5456"
    );
    assert!(
        (line_string.0[0].y - 45.5088).abs() < 0.0001,
        "First point y coordinate should be 45.5088"
    );
    assert!(
        (line_string.0[1].x - (-73.5432)).abs() < 0.0001,
        "Second point x coordinate should be -73.5432"
    );
    assert!(
        (line_string.0[1].y - 45.5076).abs() < 0.0001,
        "Second point y coordinate should be 45.5076"
    );
}

#[tokio::test]
async fn test_fetch_osm_streets_by_municipality_code_no_results() {
    skip_if_no_integration_tests!();

    // Test with a municipality code that doesn't exist
    let pool = common::create_test_pool().await;
    let result = fetch_osm_streets_by_municipality_code_with_pool(99999, Some(&pool)).await;

    // Close the pool
    pool.close().await;

    assert!(
        result.is_ok(),
        "Query should succeed even with no results: {:?}",
        result.err()
    );
    let streets = result.unwrap();
    assert_eq!(
        streets.len(),
        0,
        "Should return empty vector for non-existent municipality"
    );
}

#[tokio::test]
async fn test_fetch_osm_streets_localized_tags_structure() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let streets_table = get_streets_table();

    // Setup test data - insert a street without localized tags
    let mut tx = pool.begin().await.expect("Failed to start transaction");

    let street_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            osm_id, element_type, element_id, municipality_code, highway, name
        ) VALUES (
            'way/12346', 'way', 12346, '98765', 'primary', 'Test Boulevard'
        ) RETURNING id
        "#,
        schema, streets_table
    ))
    .fetch_one(&mut *tx)
    .await
    .expect("Failed to insert test street");

    tx.commit().await.expect("Failed to commit transaction");

    // Test the query function
    let result = fetch_osm_streets_by_municipality_code_with_pool(98765, Some(&pool)).await;

    // Cleanup
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE osm_id = 'way/12346'"#,
        schema, streets_table
    ))
    .execute(&pool)
    .await
    .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(result.is_ok(), "Query should succeed: {:?}", result.err());
    let streets = result.unwrap();

    let test_street = streets.iter().find(|s| s.id == street_id);
    assert!(test_street.is_some(), "Test street should be found");

    let street = test_street.unwrap();
    assert_eq!(
        street.localized_tags.len(),
        0,
        "Should have no localized tags"
    );
}
