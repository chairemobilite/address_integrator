mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses its own municipality code, and OSM ids derived from it (way/<code>...):
// - test_fetch_osm_streets_by_municipality_code_integration: 98701
// - test_fetch_osm_streets_localized_tags_structure: 98702
// - test_update_osm_names_in_combined_streets: 98703
// - test_update_osm_names_empty_osm_data: 98704
// - test_check_existing_osm_data_with_streets: 98705
// - test_update_osm_names_multiple_streets: 98706
// - read-only tests without data: 99999
use backend::cli::osm::existing_data::check_existing_osm_data;
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::osm_sync_queries::update_osm_names_in_combined_streets;
use backend::db::openstreetmap::connection::{
    get_localized_tags_table, get_schema, get_streets_table,
};
use backend::db::openstreetmap::queries::fetch_osm_streets_by_municipality_code;
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};

/// Insert the test street `way/<municipality_code>` of the municipality
async fn insert_test_street(
    pool: &Pool<Postgres>,
    municipality_code: i32,
) -> Result<i32, sqlx::Error> {
    let element_id = i64::from(municipality_code);
    insert_test_street_with_osm_id(
        pool,
        &format!("way/{element_id}"),
        element_id,
        municipality_code,
    )
    .await
}

/// Insert test street data with specific OSM ID and municipality code
async fn insert_test_street_with_osm_id(
    pool: &Pool<Postgres>,
    osm_id: &str,
    element_id: i64,
    municipality_code: i32,
) -> Result<i32, sqlx::Error> {
    // Ensure municipality exists first
    ensure_test_municipality_exists(pool, municipality_code).await?;

    let schema = get_schema();
    let streets_table = get_streets_table();
    let localized_tags_table = get_localized_tags_table();

    // Check if OSM street already exists
    if let Ok(Some(Some(existing_id))) = sqlx::query_scalar::<_, Option<i32>>(&format!(
        r#"SELECT id FROM "{}"."{}" WHERE osm_id = $1"#,
        schema, streets_table
    ))
    .bind(osm_id)
    .fetch_optional(pool)
    .await
    {
        return Ok(existing_id);
    }

    let mut tx = pool.begin().await?;

    // Insert a test street
    let street_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            osm_id, element_type, element_id, municipality_code, highway,
            name, official_name
        ) VALUES (
            $1, 'way', $2, $3, 'residential',
            'Rue de Test', 'Rue de Test'
        ) RETURNING id
        "#,
        schema, streets_table
    ))
    .bind(osm_id)
    .bind(element_id)
    .bind(municipality_code)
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

/// Clean up the test streets of the municipality (their localized tags are deleted by cascade)
async fn cleanup_test_data(
    pool: &Pool<Postgres>,
    municipality_code: i32,
) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    let streets_table = get_streets_table();

    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE municipality_code = $1"#,
        schema, streets_table
    ))
    .bind(municipality_code)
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

    // Setup test data - also ensure municipality exists
    ensure_test_municipality_exists(&pool, 98701)
        .await
        .expect("Failed to ensure test municipality exists");

    let street_id = insert_test_street(&pool, 98701)
        .await
        .expect("Failed to insert test street");

    // Test the query function
    let result = fetch_osm_streets_by_municipality_code(98701).await;

    // Cleanup test data
    cleanup_test_data(&pool, 98701)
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
    assert_eq!(street.osm_id, "way/98701");
    assert_eq!(street.element_type, "way");
    assert_eq!(street.element_id, 98701);
    assert_eq!(street.municipality_code, Some(98701));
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
}

#[tokio::test]
async fn test_fetch_osm_streets_by_municipality_code_no_results() {
    skip_if_no_integration_tests!();

    // Test with a municipality code that doesn't exist
    let pool = common::create_test_pool().await;
    let result = fetch_osm_streets_by_municipality_code(99999).await;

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

    // Setup test data - ensure municipality exists and insert a street without localized tags
    ensure_test_municipality_exists(&pool, 98702)
        .await
        .expect("Failed to ensure test municipality exists");

    let mut tx = pool.begin().await.expect("Failed to start transaction");

    let street_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            osm_id, element_type, element_id, municipality_code, highway, name
        ) VALUES (
            'way/98702', 'way', 98702, 98702, 'primary', 'Test Boulevard'
        ) RETURNING id
        "#,
        schema, streets_table
    ))
    .fetch_one(&mut *tx)
    .await
    .expect("Failed to insert test street");

    tx.commit().await.expect("Failed to commit transaction");

    // Test the query function
    let result = fetch_osm_streets_by_municipality_code(98702).await;

    // Cleanup
    cleanup_test_data(&pool, 98702)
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

/// Insert test municipality data if not exists
async fn ensure_test_municipality_exists(
    pool: &Pool<Postgres>,
    municipality_code: i32,
) -> Result<(), sqlx::Error> {
    // Try to insert municipality with ON CONFLICT DO NOTHING for code_int constraint
    // This should handle the case where municipality already exists
    let result = sqlx::query(&format!(
        r#"
        INSERT INTO {} (code_int, name, code)
        VALUES ($1, $2, $3)
        ON CONFLICT (code_int) DO NOTHING
        "#,
        backend::db::quebec_municipalities::connection::get_full_municipalities_table()
    ))
    .bind(municipality_code)
    .bind(format!("Test Municipality {}", municipality_code))
    .bind(format!("TEST{}", municipality_code)) // Use a different code format to avoid code constraint
    .execute(pool)
    .await;

    // If we get a code constraint violation, just ignore it - the municipality exists
    if let Err(sqlx::Error::Database(db_err)) = &result {
        if db_err.code() == Some(std::borrow::Cow::Borrowed("23505")) {
            // Unique constraint violation - municipality already exists, which is fine
            return Ok(());
        }
    }

    // Re-throw any other errors
    result?;

    Ok(())
}

/// Insert test combined street data for testing OSM updates
async fn insert_test_combined_street(
    pool: &Pool<Postgres>,
    municipality_code: i32,
    street_name: &str,
    normalized: &str,
    osm_name: Option<&str>,
    in_osm: bool,
) -> Result<i32, sqlx::Error> {
    // Ensure municipality exists first
    ensure_test_municipality_exists(pool, municipality_code).await?;

    let combined_table = get_full_combined_streets_table();

    let id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO {} (
            municipality_code, corrected, normalized, osm_name, is_in_osm,
            is_ignored, is_errored, is_missing_discriminator
        ) VALUES (
            $1, $2, $3, $4, $5, false, false, false
        ) RETURNING id
        "#,
        combined_table
    ))
    .bind(municipality_code)
    .bind(street_name)
    .bind(normalized)
    .bind(osm_name)
    .bind(in_osm)
    .fetch_one(pool)
    .await?;

    Ok(id)
}

/// Clean up the test combined streets and the test municipality
async fn cleanup_test_combined_streets(
    pool: &Pool<Postgres>,
    municipality_code: i32,
) -> Result<(), sqlx::Error> {
    let combined_table = get_full_combined_streets_table();
    let municipalities_table =
        backend::db::quebec_municipalities::connection::get_full_municipalities_table();

    // Clean up combined streets first (due to foreign key constraint)
    sqlx::query(&format!(
        r#"DELETE FROM {} WHERE municipality_code = $1"#,
        combined_table
    ))
    .bind(municipality_code)
    .execute(pool)
    .await?;

    // Clean up test municipalities
    sqlx::query(&format!(
        r#"DELETE FROM {} WHERE code_int = $1"#,
        municipalities_table
    ))
    .bind(municipality_code)
    .execute(pool)
    .await?;

    Ok(())
}

#[tokio::test]
async fn test_update_osm_names_in_combined_streets() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Test municipality code
    let municipality_code = 98703;

    // Clean up any existing test data
    cleanup_test_data(&pool, municipality_code)
        .await
        .expect("Failed to cleanup test data");
    cleanup_test_combined_streets(&pool, municipality_code)
        .await
        .expect("Failed to cleanup combined streets test data");

    // Insert OSM test street data
    let _street_id = insert_test_street(&pool, municipality_code)
        .await
        .expect("Failed to insert test street");

    // Parse the test street to get normalized name
    let parsed_street = parse_street("Rue de Test", municipality_code).unwrap();
    let normalized = parsed_street.normalized.clone();

    // Insert combined street data that should be updated
    let _combined_id_1 = insert_test_combined_street(
        &pool,
        municipality_code,
        "Rue de Test",
        &normalized,
        None,  // No OSM name set yet
        false, // Not marked as in OSM
    )
    .await
    .expect("Failed to insert combined street");

    // Insert another combined street that should be cleared (doesn't exist in OSM)
    let _combined_id_2 = insert_test_combined_street(
        &pool,
        municipality_code,
        "Rue Inexistante",
        "rue inexistante",
        Some("Old OSM Name"), // Has old OSM name
        true,                 // Marked as in OSM
    )
    .await
    .expect("Failed to insert combined street");

    // Run the update function
    let result = update_osm_names_in_combined_streets(municipality_code).await;

    // Cleanup test data
    cleanup_test_data(&pool, municipality_code)
        .await
        .expect("Failed to cleanup test data");
    cleanup_test_combined_streets(&pool, municipality_code)
        .await
        .expect("Failed to cleanup combined streets test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(
        result.is_ok(),
        "Update function should succeed: {:?}",
        result.err()
    );
    let (updated_count, cleared_count) = result.unwrap();

    assert_eq!(updated_count, 1, "Should update 1 record");
    assert_eq!(cleared_count, 1, "Should clear 1 record");
}

#[tokio::test]
async fn test_update_osm_names_empty_osm_data() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Test with municipality that has no OSM data
    let municipality_code = 98704;

    // Clean up any existing test data first
    cleanup_test_combined_streets(&pool, municipality_code)
        .await
        .expect("Failed to cleanup combined streets test data");

    // Insert combined street data
    let _combined_id = insert_test_combined_street(
        &pool,
        municipality_code,
        "Rue Test",
        "rue test",
        Some("Old OSM Name"),
        true,
    )
    .await
    .expect("Failed to insert combined street");

    // Run the update function with empty OSM data
    let result = update_osm_names_in_combined_streets(municipality_code).await;

    // Cleanup
    cleanup_test_combined_streets(&pool, municipality_code)
        .await
        .expect("Failed to cleanup combined streets test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(
        result.is_ok(),
        "Update function should succeed with empty OSM data"
    );
    let (updated_count, cleared_count) = result.unwrap();

    // When OSM data is empty, nothing should be updated or cleared (to avoid data loss)
    assert_eq!(
        updated_count, 0,
        "Should not update any records when OSM data is empty"
    );
    assert_eq!(
        cleared_count, 0,
        "Should not clear any records when OSM data is empty"
    );
}

#[tokio::test]
async fn test_check_existing_osm_data_with_streets() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Clean up any existing test data
    cleanup_test_data(&pool, 98705)
        .await
        .expect("Failed to cleanup test data");

    // Ensure municipality exists and insert test street data
    ensure_test_municipality_exists(&pool, 98705)
        .await
        .expect("Failed to ensure test municipality exists");

    let _street_id = insert_test_street(&pool, 98705)
        .await
        .expect("Failed to insert test street");

    // Test the check function
    let result = check_existing_osm_data(98705).await;

    // Cleanup
    cleanup_test_data(&pool, 98705)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(
        result.is_ok(),
        "Check function should succeed: {:?}",
        result.err()
    );
    let (streets_count, addresses_count) = result.unwrap();

    assert!(streets_count > 0, "Should find the test street");
    assert_eq!(
        addresses_count, 0,
        "Should not find any addresses (we didn't insert any)"
    );
}

#[tokio::test]
async fn test_check_existing_osm_data_empty() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Test with municipality that has no OSM data
    let result = check_existing_osm_data(99999).await;

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(
        result.is_ok(),
        "Check function should succeed even with no data"
    );
    let (streets_count, addresses_count) = result.unwrap();

    assert_eq!(
        streets_count, 0,
        "Should find no streets for non-existent municipality"
    );
    assert_eq!(
        addresses_count, 0,
        "Should find no addresses for non-existent municipality"
    );
}

#[tokio::test]
async fn test_update_osm_names_multiple_streets() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let municipality_code = 98706;

    // Clean up any existing test data
    cleanup_test_data(&pool, municipality_code)
        .await
        .expect("Failed to cleanup test data");
    cleanup_test_combined_streets(&pool, municipality_code)
        .await
        .expect("Failed to cleanup combined streets test data");

    // Insert multiple OSM streets with unique IDs
    let street_id_1 =
        insert_test_street_with_osm_id(&pool, "way/9870601", 9870601, municipality_code)
            .await
            .expect("Failed to insert first test street");

    let street_id_2 =
        insert_test_street_with_osm_id(&pool, "way/9870602", 9870602, municipality_code)
            .await
            .expect("Failed to insert second test street");

    // Update the street names to match the test expectations
    let schema = get_schema();
    let streets_table = get_streets_table();

    sqlx::query(&format!(
        r#"UPDATE "{}"."{}" SET name = 'Rue Premier' WHERE id = $1"#,
        schema, streets_table
    ))
    .bind(street_id_1)
    .execute(&pool)
    .await
    .expect("Failed to update first street name");

    sqlx::query(&format!(
        r#"UPDATE "{}"."{}" SET name = 'Boulevard Second' WHERE id = $1"#,
        schema, streets_table
    ))
    .bind(street_id_2)
    .execute(&pool)
    .await
    .expect("Failed to update second street name");

    // Parse streets to get normalized names
    let parsed_street_1 = parse_street("Rue Premier", municipality_code).unwrap();
    let parsed_street_2 = parse_street("Boulevard Second", municipality_code).unwrap();

    // Insert corresponding combined streets (without OSM names)
    let _combined_id_1 = insert_test_combined_street(
        &pool,
        municipality_code,
        "Rue Premier",
        &parsed_street_1.normalized,
        None,
        false,
    )
    .await
    .expect("Failed to insert first combined street");

    let _combined_id_2 = insert_test_combined_street(
        &pool,
        municipality_code,
        "Boulevard Second",
        &parsed_street_2.normalized,
        None,
        false,
    )
    .await
    .expect("Failed to insert second combined street");

    // Run the update function
    let result = update_osm_names_in_combined_streets(municipality_code).await;

    // Cleanup test data
    cleanup_test_data(&pool, municipality_code)
        .await
        .expect("Failed to cleanup test streets");

    cleanup_test_combined_streets(&pool, municipality_code)
        .await
        .expect("Failed to cleanup combined streets test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(
        result.is_ok(),
        "Update function should succeed: {:?}",
        result.err()
    );
    let (updated_count, cleared_count) = result.unwrap();

    assert_eq!(updated_count, 2, "Should update 2 records");
    assert_eq!(cleared_count, 0, "Should not clear any records");
}
