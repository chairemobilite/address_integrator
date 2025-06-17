mod common;

use backend::cli::import_osm::{
    build_addresses_query_by_municipality_code, build_streets_query_by_municipality_code,
    check_existing_osm_data_with_pool, delete_existing_osm_data_with_pool, ImportOsmOptions,
};
use backend::db::openstreetmap::connection::{
    get_addresses_table, get_localized_tags_table, get_schema, get_streets_table,
};
use backend::utils::municipality::{is_municipality_code, parse_municipality_code};
use common::get_test_pool;
use sqlx::{Pool, Postgres};

/// Insert test OSM data for testing
async fn insert_test_osm_data(
    pool: &Pool<Postgres>,
    municipality_code: &str,
) -> Result<(i32, i32), sqlx::Error> {
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();
    let localized_tags_table = get_localized_tags_table();

    // Generate unique OSM IDs using timestamp and municipality code hash to avoid conflicts
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&municipality_code, &mut hasher);
    let code_hash = std::hash::Hasher::finish(&hasher);

    let street_suffix = (timestamp % 100000) + (code_hash % 1000);
    let address_suffix = street_suffix + 1;

    let street_osm_id = format!("way/999{}", street_suffix);
    let street_element_id = 999000000 + street_suffix as i64;
    let address_osm_id = format!("node/998{}", address_suffix);
    let address_element_id = 998000000 + address_suffix as i64;

    let mut tx = pool.begin().await?;

    // Insert a test street
    let street_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            osm_id, element_type, element_id, municipality_code, highway,
            name, official_name, geog
        ) VALUES (
            $1, 'way', $2, $3, 'residential',
            'Test Street', 'Test Street Official', 
            ST_GeomFromText('LINESTRING(-73.5456 45.5088,-73.5432 45.5076)', 4326)
        ) RETURNING id
        "#,
        schema, streets_table
    ))
    .bind(&street_osm_id)
    .bind(street_element_id)
    .bind(municipality_code)
    .fetch_one(&mut *tx)
    .await?;

    // Insert localized tags for the street
    sqlx::query(&format!(
        r#"
        INSERT INTO "{}"."{}" (street_id, language, tag, value) VALUES
        ($1, 'fr', 'name', 'Rue Test'),
        ($1, 'en', 'name', 'Test Street')
        "#,
        schema, localized_tags_table
    ))
    .bind(street_id)
    .execute(&mut *tx)
    .await?;

    // Insert a test address
    let address_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            osm_id, element_type, element_id, municipality_code, 
            housenumber, street, geog
        ) VALUES (
            $1, 'node', $2, $3,
            '123', 'Test Street',
            ST_GeomFromText('POINT(-73.5444 45.5082)', 4326)
        ) RETURNING id
        "#,
        schema, addresses_table
    ))
    .bind(&address_osm_id)
    .bind(address_element_id)
    .bind(municipality_code)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((street_id, address_id))
}

/// Clean up all test OSM data (comprehensive cleanup for all test municipality codes)
async fn cleanup_all_test_osm_data(pool: &Pool<Postgres>) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();
    let localized_tags_table = get_localized_tags_table();

    let mut tx = pool.begin().await?;

    // Delete all test localized tags
    sqlx::query(&format!(
        r#"
        DELETE FROM "{}"."{}" 
        WHERE street_id IN (
            SELECT id FROM "{}"."{}" 
            WHERE osm_id LIKE 'way/999%' OR osm_id LIKE 'way/998%'
        )
        "#,
        schema, localized_tags_table, schema, streets_table
    ))
    .execute(&mut *tx)
    .await?;

    // Delete all test streets
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE osm_id LIKE 'way/999%' OR osm_id LIKE 'way/998%'"#,
        schema, streets_table
    ))
    .execute(&mut *tx)
    .await?;

    // Delete all test addresses
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE osm_id LIKE 'node/999%' OR osm_id LIKE 'node/998%'"#,
        schema, addresses_table
    ))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Clean up test OSM data
async fn cleanup_test_osm_data(
    pool: &Pool<Postgres>,
    municipality_code: &str,
) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();
    let localized_tags_table = get_localized_tags_table();

    let mut tx = pool.begin().await?;

    // Delete localized tags for test streets (broader pattern to catch all test data)
    sqlx::query(&format!(
        r#"
        DELETE FROM "{}"."{}" 
        WHERE street_id IN (
            SELECT id FROM "{}"."{}" 
            WHERE municipality_code = $1 AND (osm_id LIKE 'way/999%' OR osm_id LIKE 'way/998%')
        )
        "#,
        schema, localized_tags_table, schema, streets_table
    ))
    .bind(municipality_code)
    .execute(&mut *tx)
    .await?;

    // Delete test streets (broader pattern)
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE municipality_code = $1 AND (osm_id LIKE 'way/999%' OR osm_id LIKE 'way/998%')"#,
        schema, streets_table
    ))
    .bind(municipality_code)
    .execute(&mut *tx)
    .await?;

    // Delete test addresses (broader pattern)
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE municipality_code = $1 AND (osm_id LIKE 'node/999%' OR osm_id LIKE 'node/998%')"#,
        schema, addresses_table
    ))
    .bind(municipality_code)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Integration tests for import CLI municipality code handling
/// These tests require a real database connection and should be run with:
/// RUN_INTEGRATION_TESTS=true cargo test --test import_cli_integration_tests
#[tokio::test]
async fn test_municipality_code_validation_in_import_cli() {
    // Test municipality code validation utility functions
    // These are used by import CLIs to validate input

    // Valid municipality codes
    assert!(is_municipality_code("1"));
    assert!(is_municipality_code("12"));
    assert!(is_municipality_code("123"));
    assert!(is_municipality_code("1234"));
    assert!(is_municipality_code("12345"));
    assert!(is_municipality_code("01234")); // Zero-padded
    assert!(is_municipality_code(" 5678 ")); // With whitespace

    // Invalid municipality codes
    assert!(!is_municipality_code("123456")); // Too long
    assert!(!is_municipality_code("12a34")); // Contains letter
    assert!(!is_municipality_code("")); // Empty
    assert!(!is_municipality_code("   ")); // Only whitespace
    assert!(!is_municipality_code("Montreal")); // Text

    // Test parsing municipality codes
    assert_eq!(parse_municipality_code("01234").unwrap(), 1234);
    assert_eq!(parse_municipality_code("1234").unwrap(), 1234);
    assert_eq!(parse_municipality_code("00001").unwrap(), 1);
    assert_eq!(parse_municipality_code("1").unwrap(), 1);
    assert_eq!(parse_municipality_code(" 5678 ").unwrap(), 5678);

    // Test invalid parsing
    assert!(parse_municipality_code("123456").is_err()); // Too long
    assert!(parse_municipality_code("12a34").is_err()); // Contains letter
    assert!(parse_municipality_code("").is_err()); // Empty
    assert!(parse_municipality_code("0").is_err()); // Zero
}

#[tokio::test]
async fn test_osm_query_building_with_municipality_codes() {
    // Test that OSM query building functions work with different municipality code formats

    // Test streets query building
    let streets_query_1 = build_streets_query_by_municipality_code("1234");
    let streets_query_2 = build_streets_query_by_municipality_code("01234");

    // Both should contain the municipality code in the query
    assert!(streets_query_1.contains("\"1234\""));
    assert!(streets_query_2.contains("\"01234\""));
    assert!(streets_query_1.contains("ref:qc"));
    assert!(streets_query_2.contains("ref:qc"));
    assert!(streets_query_1.contains("highway"));
    assert!(streets_query_2.contains("highway"));

    // Test addresses query building
    let addresses_query_1 = build_addresses_query_by_municipality_code("1234");
    let addresses_query_2 = build_addresses_query_by_municipality_code("01234");

    // Both should contain the municipality code in the query
    assert!(addresses_query_1.contains("\"1234\""));
    assert!(addresses_query_2.contains("\"01234\""));
    assert!(addresses_query_1.contains("ref:qc"));
    assert!(addresses_query_2.contains("ref:qc"));
    assert!(addresses_query_1.contains("entrance"));
    assert!(addresses_query_2.contains("entrance"));
    assert!(addresses_query_1.contains("addr:housenumber"));
    assert!(addresses_query_2.contains("addr:housenumber"));
}

#[tokio::test]
async fn test_check_existing_osm_data_integration() {
    skip_if_no_integration_tests!();

    let pool = get_test_pool().await;
    let test_municipality_code = "99901";

    // Clean up any existing test data first
    cleanup_all_test_osm_data(&pool)
        .await
        .expect("Failed to cleanup existing test data");

    // Setup test data
    let (_street_id, _address_id) = insert_test_osm_data(&pool, test_municipality_code)
        .await
        .expect("Failed to insert test OSM data");

    // Test checking existing data
    let result = check_existing_osm_data_with_pool(test_municipality_code, Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Check existing data should succeed: {:?}",
        result.err()
    );

    let (streets_count, addresses_count) = result.unwrap();
    assert_eq!(streets_count, 1, "Should find 1 test street");
    assert_eq!(addresses_count, 1, "Should find 1 test address");

    // Test with non-existent municipality code
    let result = check_existing_osm_data_with_pool("99999", Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Check should succeed for non-existent municipality"
    );

    let (streets_count, addresses_count) = result.unwrap();
    assert_eq!(
        streets_count, 0,
        "Should find 0 streets for non-existent municipality"
    );
    assert_eq!(
        addresses_count, 0,
        "Should find 0 addresses for non-existent municipality"
    );

    // Cleanup test data
    cleanup_test_osm_data(&pool, test_municipality_code)
        .await
        .expect("Failed to cleanup test OSM data");
}

#[tokio::test]
async fn test_delete_existing_osm_data_integration() {
    skip_if_no_integration_tests!();

    let pool = get_test_pool().await;
    let test_municipality_code = "99902";

    // Clean up any existing test data first
    cleanup_all_test_osm_data(&pool)
        .await
        .expect("Failed to cleanup existing test data");

    // Setup test data
    let (_street_id, _address_id) = insert_test_osm_data(&pool, test_municipality_code)
        .await
        .expect("Failed to insert test OSM data");

    // Verify data exists
    let (streets_count, addresses_count) =
        check_existing_osm_data_with_pool(test_municipality_code, Some(&pool))
            .await
            .expect("Failed to check existing data");
    assert_eq!(
        streets_count, 1,
        "Should have 1 test street before deletion"
    );
    assert_eq!(
        addresses_count, 1,
        "Should have 1 test address before deletion"
    );

    // Test deleting existing data
    let result = delete_existing_osm_data_with_pool(test_municipality_code, Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Delete existing data should succeed: {:?}",
        result.err()
    );

    let (deleted_streets, deleted_addresses) = result.unwrap();
    assert_eq!(deleted_streets, 1, "Should delete 1 street");
    assert_eq!(deleted_addresses, 1, "Should delete 1 address");

    // Verify data is deleted
    let (streets_count, addresses_count) =
        check_existing_osm_data_with_pool(test_municipality_code, Some(&pool))
            .await
            .expect("Failed to check data after deletion");
    assert_eq!(streets_count, 0, "Should have 0 streets after deletion");
    assert_eq!(addresses_count, 0, "Should have 0 addresses after deletion");

    // Test deleting from non-existent municipality (should not error)
    let result = delete_existing_osm_data_with_pool("99999", Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Delete should succeed for non-existent municipality"
    );

    let (deleted_streets, deleted_addresses) = result.unwrap();
    assert_eq!(
        deleted_streets, 0,
        "Should delete 0 streets for non-existent municipality"
    );
    assert_eq!(
        deleted_addresses, 0,
        "Should delete 0 addresses for non-existent municipality"
    );
}

#[tokio::test]
async fn test_municipality_code_zero_padding_consistency() {
    skip_if_no_integration_tests!();

    let pool = get_test_pool().await;
    let test_municipality_code_padded = "01234";
    let test_municipality_code_unpadded = "1234";

    // Insert data with zero-padded code
    let (_street_id, _address_id) = insert_test_osm_data(&pool, test_municipality_code_padded)
        .await
        .expect("Failed to insert test OSM data with padded code");

    // Check data with zero-padded code
    let (streets_count_padded, addresses_count_padded) =
        check_existing_osm_data_with_pool(test_municipality_code_padded, Some(&pool))
            .await
            .expect("Failed to check data with padded code");

    assert_eq!(
        streets_count_padded, 1,
        "Should find 1 street with padded code"
    );
    assert_eq!(
        addresses_count_padded, 1,
        "Should find 1 address with padded code"
    );

    // Check data with non-padded code (should find nothing since we store exact strings)
    let (streets_count_unpadded, addresses_count_unpadded) =
        check_existing_osm_data_with_pool(test_municipality_code_unpadded, Some(&pool))
            .await
            .expect("Failed to check data with unpadded code");

    assert_eq!(
        streets_count_unpadded, 0,
        "Should find 0 streets with unpadded code (different string)"
    );
    assert_eq!(
        addresses_count_unpadded, 0,
        "Should find 0 addresses with unpadded code (different string)"
    );

    // Cleanup
    cleanup_test_osm_data(&pool, test_municipality_code_padded)
        .await
        .expect("Failed to cleanup test OSM data");
}

#[tokio::test]
async fn test_import_osm_options_validation() {
    // Test ImportOsmOptions structure and validation logic

    // Test valid options
    let options = ImportOsmOptions {
        relation_id: None,
        municipality_code: Some("12345".to_string()),
        geojson_polygon_file: None,
        import_streets: true,
        import_addresses: false,
        batch_size: 1000,
        dry_run: true,
        truncate: false,
        skip_db: false,
        output_file: None,
        timeout: 120,
    };

    assert_eq!(options.municipality_code, Some("12345".to_string()));
    assert!(options.import_streets);
    assert!(!options.import_addresses);
    assert!(options.dry_run);

    // Test with zero-padded municipality code
    let options_padded = ImportOsmOptions {
        relation_id: None,
        municipality_code: Some("01234".to_string()),
        geojson_polygon_file: None,
        import_streets: true,
        import_addresses: true,
        batch_size: 500,
        dry_run: false,
        truncate: false,
        skip_db: true,
        output_file: Some("test_output".to_string()),
        timeout: 60,
    };

    assert_eq!(options_padded.municipality_code, Some("01234".to_string()));
    assert!(options_padded.import_streets);
    assert!(options_padded.import_addresses);
    assert!(!options_padded.dry_run);
    assert!(options_padded.skip_db);
}

#[tokio::test]
async fn test_overpass_query_structure() {
    // Test that the generated Overpass queries have the correct structure

    let municipality_code = "12345";

    // Test streets query
    let streets_query = build_streets_query_by_municipality_code(municipality_code);

    // Should be valid Overpass QL
    assert!(streets_query.starts_with("[out:json];"));
    assert!(streets_query.contains("relation['admin_level'='8']"));
    assert!(streets_query.contains(&format!("['ref:qc'=\"{}\"]", municipality_code)));
    assert!(streets_query.contains("map_to_area->.municipality;"));
    assert!(streets_query.contains("way(area.municipality)"));
    assert!(streets_query.contains("\"highway\""));
    assert!(streets_query.contains("\"name\""));
    assert!(streets_query.ends_with("out body; >; out body;"));

    // Test addresses query
    let addresses_query = build_addresses_query_by_municipality_code(municipality_code);

    // Should be valid Overpass QL
    assert!(addresses_query.starts_with("[out:json];"));
    assert!(addresses_query.contains("relation['admin_level'='8']"));
    assert!(addresses_query.contains(&format!("['ref:qc'=\"{}\"]", municipality_code)));
    assert!(addresses_query.contains("map_to_area->.municipality;"));
    assert!(addresses_query.contains("node(area.municipality)"));
    assert!(addresses_query.contains("\"entrance\""));
    assert!(addresses_query.contains("\"addr:housenumber\""));
    assert!(addresses_query.contains("\"addr:street\""));
    assert!(addresses_query.ends_with("out body; >; out body;"));
}

#[tokio::test]
async fn test_error_handling_for_invalid_municipality_codes() {
    // Test how the system handles invalid municipality codes

    // These should be caught by validation before being used in queries
    let invalid_codes = vec![
        "123456",   // Too long
        "12a34",    // Contains letter
        "",         // Empty
        "   ",      // Only whitespace
        "Montreal", // Text
        "0",        // Zero
        "00000",    // All zeros
    ];

    for invalid_code in invalid_codes {
        // Some codes are invalid at validation level, others at parsing level
        match invalid_code {
            "0" | "00000" => {
                // These pass format validation but fail parsing (zero values)
                assert!(
                    is_municipality_code(invalid_code),
                    "Code '{}' should pass format validation",
                    invalid_code
                );
                assert!(
                    parse_municipality_code(invalid_code).is_err(),
                    "Parsing '{}' should fail (zero value)",
                    invalid_code
                );
            }
            "" | "   " => {
                // Empty strings fail format validation
                assert!(
                    !is_municipality_code(invalid_code),
                    "Code '{}' should be invalid",
                    invalid_code
                );
                // Don't test parsing for empty strings
            }
            _ => {
                // Other invalid formats fail validation
                assert!(
                    !is_municipality_code(invalid_code),
                    "Code '{}' should be invalid",
                    invalid_code
                );
                assert!(
                    parse_municipality_code(invalid_code).is_err(),
                    "Parsing '{}' should fail",
                    invalid_code
                );
            }
        }

        // But the query building functions will still work (they don't validate)
        // This is by design - validation should happen at the CLI level
        let query = build_streets_query_by_municipality_code(invalid_code);
        assert!(query.contains(invalid_code) || invalid_code.trim().is_empty());
    }
}

#[tokio::test]
async fn test_municipality_code_formats_in_queries() {
    // Test that different municipality code formats generate appropriate queries

    let test_cases = vec![
        ("1", "1"),
        ("12", "12"),
        ("123", "123"),
        ("1234", "1234"),
        ("12345", "12345"),
        ("01234", "01234"), // Zero-padded should be preserved in query
    ];

    for (input_code, expected_in_query) in test_cases {
        let streets_query = build_streets_query_by_municipality_code(input_code);
        let addresses_query = build_addresses_query_by_municipality_code(input_code);

        // The exact input should appear in the query (no normalization at query level)
        assert!(
            streets_query.contains(&format!("\"{}\"", expected_in_query)),
            "Streets query should contain '{}' for input '{}'",
            expected_in_query,
            input_code
        );
        assert!(
            addresses_query.contains(&format!("\"{}\"", expected_in_query)),
            "Addresses query should contain '{}' for input '{}'",
            expected_in_query,
            input_code
        );
    }
}
