mod common;

use backend::db::quebec_municipalities::queries::get_municipality_by_code_with_pool;
use backend::utils::municipality::parse_municipality_code;
use sqlx::{Pool, Postgres};

/// Insert test municipality data for testing with unique codes
async fn insert_test_municipality(pool: &Pool<Postgres>) -> Result<(i32, String), sqlx::Error> {
    let schema =
        std::env::var("DB_QUEBEC_MUNICIPALITIES_SCHEMA").unwrap_or_else(|_| "public".to_string());
    let table = std::env::var("DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES")
        .unwrap_or_else(|_| "municipalites".to_string());

    // Generate unique code using timestamp + thread ID to avoid conflicts
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;

    let thread_id = std::thread::current().id();
    let mut hasher = DefaultHasher::new();
    thread_id.hash(&mut hasher);
    let thread_hash = hasher.finish();

    let combined = timestamp.wrapping_add(thread_hash);
    let base_code = (combined % 80000) + 10000; // Ensures 5-digit codes between 10000-89999
    let code = format!("{:05}", base_code);

    let mut tx = pool.begin().await?;

    // Insert a test municipality
    let municipality_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            code, code_int, name, administrative_region, mrc
        ) VALUES (
            $1, $2, 'Test Municipality for Address Validation', 'Test Region', 'Test MRC'
        ) RETURNING id
        "#,
        schema, table
    ))
    .bind(&code)
    .bind(base_code as i32)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((municipality_id, code))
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

#[tokio::test]
async fn test_run_address_validator_cli_with_valid_municipality_code() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Clean up any existing test data first
    cleanup_all_test_data(&pool)
        .await
        .expect("Failed to cleanup existing test data");

    // Setup test data
    let (_, test_code) = insert_test_municipality(&pool)
        .await
        .expect("Failed to insert test municipality");

    let municipality_code = parse_municipality_code(&test_code).unwrap();

    // Verify the municipality exists in the database
    let municipality = get_municipality_by_code_with_pool(municipality_code, Some(&pool)).await;
    assert!(
        municipality.is_ok(),
        "Failed to query municipality from database"
    );
    assert!(
        municipality.unwrap().is_some(),
        "Municipality {} not found in database",
        municipality_code
    );

    println!(
        "Successfully verified municipality {} exists for address validation",
        municipality_code
    );

    // Cleanup test data
    cleanup_test_data(&pool, &[test_code])
        .await
        .expect("Failed to cleanup test data");

    // Close the pool when done
    pool.close().await;

    // Note: We can't easily test the full run_address_validator_cli function
    // in an automated test because it requires user interaction.
    // This test mainly verifies that the database connectivity works
    // and the municipality can be created and found.
}

#[tokio::test]
async fn test_run_address_validator_cli_with_invalid_municipality_code() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Test with an invalid municipality code that should not exist
    let invalid_municipality_code = 99999;

    // Verify the municipality does not exist in the database
    let municipality =
        get_municipality_by_code_with_pool(invalid_municipality_code, Some(&pool)).await;
    assert!(
        municipality.is_ok(),
        "Failed to query municipality from database"
    );
    assert!(
        municipality.unwrap().is_none(),
        "Invalid municipality {} should not exist in database",
        invalid_municipality_code
    );

    println!(
        "Successfully verified municipality {} does not exist",
        invalid_municipality_code
    );

    // Close the pool when done
    pool.close().await;
}

#[tokio::test]
async fn test_municipality_display_name_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Clean up any existing test data first
    cleanup_all_test_data(&pool)
        .await
        .expect("Failed to cleanup existing test data");

    // Setup test data
    let (municipality_id, test_code) = insert_test_municipality(&pool)
        .await
        .expect("Failed to insert test municipality");

    let municipality_code = parse_municipality_code(&test_code).unwrap();

    // Get the municipality from the database
    let municipality_result =
        get_municipality_by_code_with_pool(municipality_code, Some(&pool)).await;

    assert!(
        municipality_result.is_ok(),
        "Failed to query municipality from database"
    );

    let municipality_option = municipality_result.unwrap();
    assert!(
        municipality_option.is_some(),
        "Municipality {} not found in database",
        municipality_code
    );

    let municipality = municipality_option.unwrap();

    // Verify the municipality details
    assert_eq!(municipality.id, municipality_id);
    assert_eq!(municipality.code_int, Some(municipality_code));
    assert_eq!(
        municipality.name,
        "Test Municipality for Address Validation"
    );

    // Test the display_name method
    let display_name = municipality.display_name();
    assert!(
        display_name.contains(&municipality.name),
        "Display name should contain municipality name"
    );
    assert!(
        display_name.contains(&municipality_code.to_string()),
        "Display name should contain municipality code"
    );

    println!("Municipality display name: {}", display_name);

    // Cleanup test data
    cleanup_test_data(&pool, &[test_code])
        .await
        .expect("Failed to cleanup test data");

    // Close the pool when done
    pool.close().await;
}

// Note: Full end-to-end testing of run_address_validator_cli would require
// mocking user input, which is complex. These tests focus on the database
// integration aspects that can be tested automatically.
