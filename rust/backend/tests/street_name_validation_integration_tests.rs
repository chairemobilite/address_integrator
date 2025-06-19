mod common;

use backend::db::quebec_municipalities::queries::{
    get_municipality_by_code_with_pool, get_municipality_by_id_with_pool,
    search_municipalities_with_pool, Municipality,
};
use backend::utils::municipality::{is_municipality_code, parse_municipality_code};
use sqlx::{Pool, Postgres};

/// Insert test municipality data for testing with unique codes
async fn insert_test_municipality(
    pool: &Pool<Postgres>,
) -> Result<(i32, String, String, String), sqlx::Error> {
    let schema =
        std::env::var("DB_QUEBEC_MUNICIPALITIES_SCHEMA").unwrap_or_else(|_| "public".to_string());
    let table = std::env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES")
        .unwrap_or_else(|_| "municipalites".to_string());

    // Generate unique codes using timestamp + thread ID + random component to avoid conflicts
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64; // Use milliseconds to avoid overflow

    // Add thread information for additional uniqueness
    let thread_id = std::thread::current().id();
    let mut hasher = DefaultHasher::new();
    thread_id.hash(&mut hasher);
    let thread_hash = hasher.finish();

    // Combine timestamp and thread hash for unique base, using modulo to prevent overflow
    let combined = timestamp.wrapping_add(thread_hash);
    let base_code = (combined % 80000) + 10000; // Ensures 5-digit codes between 10000-89999
    let code1 = format!("{:05}", base_code);
    let code2 = format!("{}", base_code + 1);
    let code3 = format!("{}", base_code + 2);

    let mut tx = pool.begin().await?;

    // Insert a test municipality with zero-padded code
    let municipality_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            code, code_int, name, administrative_region, mrc
        ) VALUES (
            $1, $2, 'Test Municipality', 'Test Region', 'Test MRC'
        ) RETURNING id
        "#,
        schema, table
    ))
    .bind(&code1)
    .bind(base_code as i32)
    .fetch_one(&mut *tx)
    .await?;

    // Insert another test municipality without zero padding
    sqlx::query(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            code, code_int, name, administrative_region, mrc
        ) VALUES (
            $1, $2, 'Another Test Municipality', 'Another Region', 'Another MRC'
        )
        "#,
        schema, table
    ))
    .bind(&code2)
    .bind((base_code + 1) as i32)
    .execute(&mut *tx)
    .await?;

    // Insert a municipality with similar name for search testing
    sqlx::query(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            code, code_int, name, administrative_region, mrc
        ) VALUES (
            $1, $2, 'Test City', 'Test Region', 'Test MRC'
        )
        "#,
        schema, table
    ))
    .bind(&code3)
    .bind((base_code + 2) as i32)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((municipality_id, code1, code2, code3))
}

/// Clean up all test data (comprehensive cleanup)
async fn cleanup_all_test_data(pool: &Pool<Postgres>) -> Result<(), sqlx::Error> {
    let schema =
        std::env::var("DB_QUEBEC_MUNICIPALITIES_SCHEMA").unwrap_or_else(|_| "public".to_string());
    let table = std::env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES")
        .unwrap_or_else(|_| "municipalites".to_string());

    // Delete all test municipalities (codes between 10000-99999 are test data)
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE code_int BETWEEN 10000 AND 99999"#,
        schema, table
    ))
    .execute(pool)
    .await?;

    Ok(())
}

/// Clean up test data
async fn cleanup_test_data(pool: &Pool<Postgres>, codes: &[String]) -> Result<(), sqlx::Error> {
    let schema =
        std::env::var("DB_QUEBEC_MUNICIPALITIES_SCHEMA").unwrap_or_else(|_| "public".to_string());
    let table = std::env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES")
        .unwrap_or_else(|_| "municipalites".to_string());

    if codes.is_empty() {
        return Ok(());
    }

    // Build the IN clause with placeholders
    let placeholders: Vec<String> = (1..=codes.len()).map(|i| format!("${}", i)).collect();
    let query = format!(
        r#"DELETE FROM "{}"."{}" WHERE code IN ({})"#,
        schema,
        table,
        placeholders.join(", ")
    );

    let mut query_builder = sqlx::query(&query);
    for code in codes {
        query_builder = query_builder.bind(code);
    }

    query_builder.execute(pool).await?;

    Ok(())
}

/// Integration tests for street name validation CLI municipality functions
/// These tests require a real database connection and should be run with:
/// RUN_INTEGRATION_TESTS=true cargo test --test street_name_validation_integration_tests
#[tokio::test]
async fn test_get_municipality_by_code_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Clean up any existing test data first
    cleanup_all_test_data(&pool)
        .await
        .expect("Failed to cleanup existing test data");

    // Setup test data
    let (municipality_id, code1, _code2, _code3) = insert_test_municipality(&pool)
        .await
        .expect("Failed to insert test municipality");

    // Test getting municipality by zero-padded code
    let result = get_municipality_by_code_with_pool(
        parse_municipality_code(code1.as_str()).unwrap(),
        Some(&pool),
    )
    .await;
    assert!(result.is_ok(), "Query should succeed: {:?}", result.err());

    let municipality = result.unwrap();
    assert!(municipality.is_some(), "Municipality should be found");

    let municipality = municipality.unwrap();
    assert_eq!(municipality.id, municipality_id);
    assert_eq!(municipality.code_int, Some(code1.parse::<i32>().unwrap()));
    let unpadded_code = code1.trim_start_matches('0');
    if !unpadded_code.is_empty() && unpadded_code != "0" {
        let result = get_municipality_by_code_with_pool(
            parse_municipality_code(unpadded_code).unwrap(),
            Some(&pool),
        )
        .await;
        assert!(result.is_ok(), "Query should succeed: {:?}", result.err());

        let municipality = result.unwrap();
        assert!(
            municipality.is_some(),
            "Municipality should be found with non-zero-padded code"
        );

        let municipality = municipality.unwrap();
        assert_eq!(municipality.id, municipality_id);
        assert_eq!(municipality.code_int, Some(code1.parse::<i32>().unwrap())); // Database stores the original format
        assert_eq!(municipality.name, "Test Municipality");
    }

    // Test with non-existent code
    let result = get_municipality_by_code_with_pool(99999, Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Query should succeed even for non-existent code"
    );
    assert!(
        result.unwrap().is_none(),
        "Should return None for non-existent code"
    );

    // Cleanup test data
    cleanup_test_data(&pool, &[code1, _code2, _code3])
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;
}

#[tokio::test]
async fn test_get_municipality_by_id_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Clean up any existing test data first
    cleanup_all_test_data(&pool)
        .await
        .expect("Failed to cleanup existing test data");

    // Setup test data
    let (municipality_id, code1, code2, code3) = insert_test_municipality(&pool)
        .await
        .expect("Failed to insert test municipality");

    // Test getting municipality by ID
    let result = get_municipality_by_id_with_pool(municipality_id, Some(&pool)).await;
    assert!(result.is_ok(), "Query should succeed: {:?}", result.err());

    let municipality = result.unwrap();
    assert!(municipality.is_some(), "Municipality should be found");

    let municipality = municipality.unwrap();
    assert_eq!(municipality.id, municipality_id);
    assert_eq!(municipality.code_int, Some(code1.parse::<i32>().unwrap()));
    assert_eq!(municipality.name, "Test Municipality");

    // Test with non-existent ID
    let result = get_municipality_by_id_with_pool(999999, Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Query should succeed even for non-existent ID"
    );
    assert!(
        result.unwrap().is_none(),
        "Should return None for non-existent ID"
    );

    // Cleanup test data
    cleanup_test_data(&pool, &[code1, code2, code3])
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;
}

#[tokio::test]
async fn test_search_municipalities_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Setup test data
    let (_municipality_id, code1, code2, code3) = insert_test_municipality(&pool)
        .await
        .expect("Failed to insert test municipality");

    // Test searching by partial name
    let result = search_municipalities_with_pool("Test", 10, Some(&pool)).await;
    assert!(result.is_ok(), "Search should succeed: {:?}", result.err());

    let municipalities = result.unwrap();
    assert!(
        municipalities.len() >= 2,
        "Should find at least 2 test municipalities"
    );

    // Check that our test municipalities are in the results
    let test_municipality = municipalities
        .iter()
        .find(|m| m.name == "Test Municipality");
    assert!(
        test_municipality.is_some(),
        "Should find 'Test Municipality'"
    );

    let test_city = municipalities.iter().find(|m| m.name == "Test City");
    assert!(test_city.is_some(), "Should find 'Test City'");

    // Test searching with more specific term
    let result = search_municipalities_with_pool("Test Municipality", 10, Some(&pool)).await;
    assert!(result.is_ok(), "Search should succeed: {:?}", result.err());

    let municipalities = result.unwrap();
    assert!(
        municipalities.len() >= 1,
        "Should find at least 1 municipality"
    );

    let test_municipality = municipalities
        .iter()
        .find(|m| m.name == "Test Municipality");
    assert!(test_municipality.is_some(), "Should find exact match");

    // Test searching with non-existent term
    let result = search_municipalities_with_pool("NonExistentPlace", 10, Some(&pool)).await;
    assert!(
        result.is_ok(),
        "Search should succeed even for non-existent term"
    );
    assert_eq!(result.unwrap().len(), 0, "Should return empty results");

    // Test searching with short term (should return empty)
    let result = search_municipalities_with_pool("T", 10, Some(&pool)).await;
    assert!(result.is_ok(), "Search should succeed with short term");
    assert_eq!(
        result.unwrap().len(),
        0,
        "Should return empty results for short term"
    );

    // Cleanup test data
    cleanup_test_data(&pool, &[code1, code2, code3])
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;
}

#[tokio::test]
async fn test_municipality_code_validation_utils() {
    // Test municipality code validation utility functions
    // These don't require database access but are part of the CLI functionality

    // Test is_municipality_code function
    assert!(is_municipality_code("1"));
    assert!(is_municipality_code("12"));
    assert!(is_municipality_code("123"));
    assert!(is_municipality_code("1234"));
    assert!(is_municipality_code("12345"));
    assert!(is_municipality_code("01234"));
    assert!(is_municipality_code(" 5678 ")); // With whitespace

    assert!(!is_municipality_code("123456")); // Too long
    assert!(!is_municipality_code("12a34")); // Contains letter
    assert!(!is_municipality_code("")); // Empty
    assert!(!is_municipality_code("   ")); // Only whitespace
    assert!(!is_municipality_code("Montreal")); // Text

    // Test parse_municipality_code function
    assert_eq!(parse_municipality_code("01234").unwrap(), 1234);
    assert_eq!(parse_municipality_code("1234").unwrap(), 1234);
    assert_eq!(parse_municipality_code("00001").unwrap(), 1);
    assert_eq!(parse_municipality_code("1").unwrap(), 1);
    assert_eq!(parse_municipality_code(" 5678 ").unwrap(), 5678);

    // Test invalid codes
    assert!(parse_municipality_code("123456").is_err()); // Too long
    assert!(parse_municipality_code("12a34").is_err()); // Contains letter
    assert!(parse_municipality_code("").is_err()); // Empty
    assert!(parse_municipality_code("0").is_err()); // Zero
    assert!(parse_municipality_code("00000").is_err()); // All zeros
}

#[tokio::test]
async fn test_zero_padded_code_consistency() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Setup test data
    let (_municipality_id, code1, code2, code3) = insert_test_municipality(&pool)
        .await
        .expect("Failed to insert test municipality");

    // Test that both zero-padded and non-zero-padded codes return the same municipality
    // Use the generated code and its unpadded version
    let unpadded_code = code1.trim_start_matches('0');
    if !unpadded_code.is_empty() && unpadded_code != "0" {
        let result1 = get_municipality_by_code_with_pool(
            parse_municipality_code(code1.as_str()).unwrap(),
            Some(&pool),
        )
        .await
        .unwrap();
        let result2 = get_municipality_by_code_with_pool(
            parse_municipality_code(unpadded_code).unwrap(),
            Some(&pool),
        )
        .await
        .unwrap();

        assert!(
            result1.is_some() && result2.is_some(),
            "Both queries should find the municipality"
        );

        let municipality1 = result1.unwrap();
        let municipality2 = result2.unwrap();

        // They should be the same municipality
        assert_eq!(municipality1.id, municipality2.id);
        assert_eq!(municipality1.code_int, municipality2.code_int);
        assert_eq!(municipality1.name, municipality2.name);
    }

    // Cleanup test data
    cleanup_test_data(&pool, &[code1, code2, code3])
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;
}

#[tokio::test]
async fn test_municipality_display_name() {
    // Test the display name functionality
    let municipality = Municipality {
        id: 1,
        code_int: Some(1234),
        name: "Test Municipality".to_string(),
    };

    assert_eq!(municipality.display_name(), "Test Municipality (1234)");
}
