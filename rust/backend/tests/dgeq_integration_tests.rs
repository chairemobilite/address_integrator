#[macro_use]
mod common;

// NOTE: These integration tests can now run in parallel!
// Each test uses unique, non-overlapping ID ranges to ensure complete test isolation:
// - test_insert_addresses_batch_integration: 100000-100999
// - test_process_addresses_file_integration: 200000-200999
// - test_address_csv_parsing_with_custom_deserializers: 300000-300999
// - test_process_addresses_file_dry_run: 400000-400999
// - test_address_batch_insertion_error_handling: 500000-500999
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test dgeq_integration_tests
// Or all tests: RUN_INTEGRATION_TESTS=true cargo test

use backend::cli::dgeq::addresses::{insert_addresses_batch, process_addresses_file};
use backend::db::dgeq::connection::{get_addresses_table, get_schema};
use shared::types::dgeq::AddressDbRecord;
use sqlx::{Pool, Postgres};
use std::fs;
use tempfile::NamedTempFile;

/// Insert test address data for testing
async fn insert_test_addresses(
    pool: &Pool<Postgres>,
    base_id: i32,
    municipality_id: i32,
) -> Result<Vec<i32>, sqlx::Error> {
    let schema = get_schema();
    let table_name = get_addresses_table();

    // First ensure we have the required odonyms
    insert_test_odonyms(pool, base_id, municipality_id).await?;

    let test_addresses = vec![
        AddressDbRecord {
            no_sequence: base_id,
            no_sequence_odonym: base_id, // Valid reference to test odonym
            last_update: "2023-01-15".to_string(),
            postal_code: Some("H3B 2C3".to_string()),
            civic_number: "100".to_string(),
            civic_number_suffix: Some("A".to_string()),
            unit_number: Some("201".to_string()),
            unit_number_suffix: None,
            address_category: Some("RES".to_string()),
            address_validity: Some("1".to_string()),
        },
        AddressDbRecord {
            no_sequence: base_id + 1,
            no_sequence_odonym: base_id, // Same street
            last_update: "2023-01-16".to_string(),
            postal_code: None,
            civic_number: "102".to_string(),
            civic_number_suffix: None,
            unit_number: None,
            unit_number_suffix: None,
            address_category: None,
            address_validity: Some("0".to_string()),
        },
    ];

    let mut tx = pool.begin().await?;
    let mut inserted_ids = Vec::new();

    for address in &test_addresses {
        // Parse the date string into a NaiveDate
        let date = chrono::NaiveDate::parse_from_str(&address.last_update, "%Y-%m-%d")
            .map_err(|e| sqlx::Error::Protocol(format!("Failed to parse date: {}", e)))?;

        let id: i32 = sqlx::query_scalar(&format!(
            r#"
            INSERT INTO "{}"."{}" (
                no_sequence, no_sequence_odonym, last_update, postal_code,
                civic_number, civic_number_suffix, unit_number, unit_number_suffix,
                address_category, address_validity
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10
            ) RETURNING no_sequence
            "#,
            schema, table_name
        ))
        .bind(address.no_sequence)
        .bind(address.no_sequence_odonym)
        .bind(date)
        .bind(&address.postal_code)
        .bind(&address.civic_number)
        .bind(&address.civic_number_suffix)
        .bind(&address.unit_number)
        .bind(&address.unit_number_suffix)
        .bind(&address.address_category)
        .bind(&address.address_validity)
        .fetch_one(&mut *tx)
        .await?;

        inserted_ids.push(id);
    }

    tx.commit().await?;
    Ok(inserted_ids)
}

/// Insert test municipality data that odonyms can reference
async fn insert_test_municipality(pool: &Pool<Postgres>, base_id: i32) -> Result<i32, sqlx::Error> {
    let schema = get_schema();

    let mut tx = pool.begin().await?;

    let id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}".municipalities (
            no_sequence, name, sortable_name, last_update
        ) VALUES (
            $1, $2, $3, '2023-01-01'
        ) 
        ON CONFLICT (no_sequence) DO UPDATE SET name = EXCLUDED.name
        RETURNING no_sequence
        "#,
        schema
    ))
    .bind(base_id)
    .bind(format!("Test Municipality {}", base_id))
    .bind(format!("Test Municipality {}", base_id))
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(id)
}

/// Insert test odonym data that addresses can reference
async fn insert_test_odonyms(
    pool: &Pool<Postgres>,
    base_id: i32,
    municipality_id: i32,
) -> Result<Vec<i32>, sqlx::Error> {
    let schema = get_schema();

    // First create test municipality
    insert_test_municipality(pool, municipality_id).await?;

    let test_odonyms = vec![
        (base_id, municipality_id, format!("Test Street {}", base_id)),
        (
            base_id + 1,
            municipality_id,
            format!("Test Street {}", base_id + 1),
        ),
        (
            base_id + 2,
            municipality_id,
            format!("Test Street {}", base_id + 2),
        ),
        (
            base_id + 3,
            municipality_id,
            format!("Test Street {}", base_id + 3),
        ),
    ];

    let mut tx = pool.begin().await?;
    let mut inserted_ids = Vec::new();

    for (odonym_id, municipality_id, street_name) in &test_odonyms {
        let id: i32 = sqlx::query_scalar(&format!(
            r#"
            INSERT INTO "{}".odonyms (
                no_sequence, no_sequence_municipality, name, sortable_name,
                last_update, full_name_indexing
            ) VALUES (
                $1, $2, $3, $4, '2023-01-01', $5
            ) 
            ON CONFLICT (no_sequence) DO UPDATE SET 
                name = EXCLUDED.name,
                no_sequence_municipality = EXCLUDED.no_sequence_municipality
            RETURNING no_sequence
            "#,
            schema
        ))
        .bind(odonym_id)
        .bind(municipality_id)
        .bind(street_name)
        .bind(street_name)
        .bind(street_name)
        .fetch_one(&mut *tx)
        .await?;

        inserted_ids.push(id);
    }

    tx.commit().await?;
    Ok(inserted_ids)
}

/// Clean up test data for a specific ID range
async fn cleanup_test_data_range(
    pool: &Pool<Postgres>,
    start_id: i32,
    end_id: i32,
    municipality_id: i32,
) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Clean up in dependency order: addresses -> odonyms -> municipalities

    // 1. Clean up addresses first
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE no_sequence BETWEEN $1 AND $2"#,
        schema, table_name
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(pool)
    .await?;

    // 2. Clean up odonyms
    sqlx::query(&format!(
        r#"DELETE FROM "{}".odonyms WHERE no_sequence BETWEEN $1 AND $2"#,
        schema
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(pool)
    .await?;

    // 3. Clean up municipality
    sqlx::query(&format!(
        r#"DELETE FROM "{}".municipalities WHERE no_sequence = $1"#,
        schema
    ))
    .bind(municipality_id)
    .execute(pool)
    .await?;

    Ok(())
}

/// Integration tests for DGEQ address import functionality
/// These tests require a real database connection and can run in parallel.
/// Each test uses unique ID ranges to ensure complete isolation.
/// Run with: RUN_INTEGRATION_TESTS=true cargo test --test dgeq_integration_tests
#[tokio::test]
async fn test_insert_addresses_batch_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 100000-100999
    let base_id = 100001;
    let municipality_id = 100001;

    // First ensure we have the required odonyms
    insert_test_odonyms(&pool, base_id, municipality_id)
        .await
        .expect("Failed to insert test odonyms");

    // Prepare test data
    let test_addresses = vec![
        AddressDbRecord {
            no_sequence: base_id,
            no_sequence_odonym: base_id, // Valid reference to test odonym
            last_update: "2023-01-15".to_string(),
            postal_code: Some("H3C 4D5".to_string()),
            civic_number: "500".to_string(),
            civic_number_suffix: Some("B".to_string()),
            unit_number: Some("301".to_string()),
            unit_number_suffix: Some("A".to_string()),
            address_category: Some("COM".to_string()),
            address_validity: Some("1".to_string()),
        },
        AddressDbRecord {
            no_sequence: base_id + 1,
            no_sequence_odonym: base_id, // Same street
            last_update: "2023-01-16".to_string(),
            postal_code: None,
            civic_number: "502".to_string(),
            civic_number_suffix: None,
            unit_number: None,
            unit_number_suffix: None,
            address_category: None,
            address_validity: Some("0".to_string()),
        },
    ];

    // Test batch insertion
    let mut tx = pool.begin().await.expect("Failed to start transaction");
    let result = insert_addresses_batch(&mut tx, &test_addresses, schema, table_name).await;
    tx.commit().await.expect("Failed to commit transaction");

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999, municipality_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(result.is_ok(), "Batch insertion should succeed");
    let inserted_count = result.unwrap();
    assert_eq!(inserted_count, 2, "Should insert 2 addresses");
}

#[tokio::test]
async fn test_process_addresses_file_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 200000-200999
    let base_id = 200001;
    let municipality_id = 200001;

    // First ensure we have the required odonyms
    insert_test_odonyms(&pool, base_id, municipality_id)
        .await
        .expect("Failed to insert test odonyms");

    // Create test CSV file with our unique IDs
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    let csv_content = format!(
        r#"NO_SEQNC_NO_CIVQ;NO_SEQNC_ODONM;DH_MAJ;CO_POSTL;NO_CIVQ;NO_CIVQ_SUFFX;NO_APPRT;NO_APPRT_SUFFX;CO_CATGR_ADRS;CO_INDIC_ADRS_VALD
{};{};23-1-15;H3A 1B2;1234;A;101;;RES;1
{};{};2023-01-15;H3A 1B2;1236;;102;B;RES;1
{};{};0-3-16;;1238;;;;;0
{};{};97-8-16;H3A 1B3;1240;C;;;COM;1"#,
        base_id,
        base_id,
        base_id + 1,
        base_id + 1,
        base_id + 2,
        base_id + 2,
        base_id + 3,
        base_id + 3
    );
    fs::write(temp_file.path(), csv_content).expect("Failed to write test CSV");

    // Test CSV file processing
    let mut transaction = pool.begin().await.unwrap();
    let result = process_addresses_file(
        temp_file.path().to_str().unwrap(),
        10, // batch_size
        table_name,
        schema,
        Some(&mut transaction),
    )
    .await;
    transaction.commit().await.unwrap();

    // Cleanup test data
    cleanup_test_data_range(&pool, base_id, base_id + 999, municipality_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(result.is_ok(), "CSV processing should succeed");
    let (processed, inserted) = result.unwrap();
    assert_eq!(processed, 4, "Should process 4 records from CSV");
    assert_eq!(inserted, 4, "Should insert 4 records");
}

#[tokio::test]
async fn test_address_csv_parsing_with_custom_deserializers() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 300000-300999
    let base_id = 300001;
    let municipality_id = 300001;

    // First ensure we have the required odonyms
    insert_test_odonyms(&pool, base_id, municipality_id)
        .await
        .expect("Failed to insert test odonyms");

    // Create a CSV file with edge cases for custom deserializers
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    let csv_content = format!(
        r#"NO_SEQNC_NO_CIVQ;NO_SEQNC_ODONM;DH_MAJ;CO_POSTL;NO_CIVQ;NO_CIVQ_SUFFX;NO_APPRT;NO_APPRT_SUFFX;CO_CATGR_ADRS;CO_INDIC_ADRS_VALD
{};{};23-1-17;H3D 1E2;1500;A;401;B;RES;1
{};{};97-8-16;;1502;;;;;
{};{};49-12-31;H3D 1E3;1504;C;;;;"#,
        base_id,
        base_id,
        base_id + 1,
        base_id,
        base_id + 2,
        base_id
    );

    fs::write(temp_file.path(), csv_content).expect("Failed to write test CSV");

    // Process the CSV file
    let mut transaction = pool.begin().await.unwrap();
    let result = process_addresses_file(
        temp_file.path().to_str().unwrap(),
        10,
        table_name,
        schema,
        Some(&mut transaction),
    )
    .await;
    transaction.commit().await.unwrap();

    // Assertions
    assert!(result.is_ok(), "CSV processing should succeed");
    let (processed, inserted) = result.unwrap();
    assert_eq!(processed, 3, "Should process 3 records from CSV");
    assert_eq!(inserted, 3, "Should insert 3 records");

    // Query the inserted data to verify custom deserializers worked
    let records: Vec<AddressDbRecord> = sqlx::query_as(&format!(
        r#"
        SELECT no_sequence, no_sequence_odonym, last_update::text, postal_code,
               civic_number, civic_number_suffix, unit_number, unit_number_suffix,
               address_category, address_validity
        FROM "{}"."{}"
        WHERE no_sequence BETWEEN {} AND {}
        ORDER BY no_sequence
        "#,
        schema,
        table_name,
        base_id,
        base_id + 2
    ))
    .fetch_all(&pool)
    .await
    .expect("Failed to query inserted records");

    assert_eq!(records.len(), 3, "Should have 3 records");

    // Test first record (all fields populated)
    let record1 = &records[0];
    assert_eq!(record1.no_sequence, base_id);
    assert_eq!(record1.last_update, "2023-01-17"); // 23 → 2023
    assert_eq!(record1.postal_code, Some("H3D 1E2".to_string()));
    assert_eq!(record1.civic_number_suffix, Some("A".to_string()));
    assert_eq!(record1.unit_number, Some("401".to_string()));
    assert_eq!(record1.unit_number_suffix, Some("B".to_string()));
    assert_eq!(record1.address_category, Some("RES".to_string()));

    // Test second record (empty strings should become None)
    let record2 = &records[1];
    assert_eq!(record2.no_sequence, base_id + 1);
    assert_eq!(record2.last_update, "1997-08-16"); // 97 → 1997
    assert_eq!(record2.postal_code, None); // Empty string → None
    assert_eq!(record2.civic_number_suffix, None); // Empty string → None
    assert_eq!(record2.unit_number, None); // Empty string → None
    assert_eq!(record2.unit_number_suffix, None); // Empty string → None
    assert_eq!(record2.address_category, None); // Empty string → None
    assert_eq!(record2.address_validity, None); // Empty string → None

    // Test third record (mixed empty and populated fields)
    let record3 = &records[2];
    assert_eq!(record3.no_sequence, base_id + 2);
    assert_eq!(record3.last_update, "2049-12-31"); // 49 → 2049 (edge case)
    assert_eq!(record3.postal_code, Some("H3D 1E3".to_string()));
    assert_eq!(record3.civic_number_suffix, Some("C".to_string()));
    assert_eq!(record3.unit_number, None); // Empty string → None
    assert_eq!(record3.unit_number_suffix, None); // Empty string → None
    assert_eq!(record3.address_category, None); // Empty string → None
    assert_eq!(record3.address_validity, None); // Empty string → None

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999, municipality_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;
}

#[tokio::test]
async fn test_process_addresses_file_dry_run() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 400000-400999
    let base_id = 400001;
    let municipality_id = 400001;

    // First ensure we have the required odonyms
    insert_test_odonyms(&pool, base_id, municipality_id)
        .await
        .expect("Failed to insert test odonyms");

    // Create test CSV file with our unique IDs
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    let csv_content = format!(
        r#"NO_SEQNC_NO_CIVQ;NO_SEQNC_ODONM;DH_MAJ;CO_POSTL;NO_CIVQ;NO_CIVQ_SUFFX;NO_APPRT;NO_APPRT_SUFFX;CO_CATGR_ADRS;CO_INDIC_ADRS_VALD
{};{};23-1-15;H3A 1B2;1234;A;101;;RES;1
{};{};2023-01-15;H3A 1B2;1236;;102;B;RES;1
{};{};0-3-16;;1238;;;;;0
{};{};97-8-16;H3A 1B3;1240;C;;;COM;1"#,
        base_id,
        base_id,
        base_id + 1,
        base_id + 1,
        base_id + 2,
        base_id + 2,
        base_id + 3,
        base_id + 3
    );
    fs::write(temp_file.path(), csv_content).expect("Failed to write test CSV");

    // Count records before dry run
    let count_before: i64 = sqlx::query_scalar(&format!(
        r#"SELECT COUNT(*) FROM "{}"."{}" WHERE no_sequence BETWEEN {} AND {}"#,
        schema,
        table_name,
        base_id,
        base_id + 999
    ))
    .fetch_one(&pool)
    .await
    .expect("Failed to count records before");

    // Test dry run (should not insert data)
    let result = process_addresses_file(
        temp_file.path().to_str().unwrap(),
        10,
        table_name,
        schema,
        None, // dry run
    )
    .await;

    // Count records after dry run
    let count_after: i64 = sqlx::query_scalar(&format!(
        r#"SELECT COUNT(*) FROM "{}"."{}" WHERE no_sequence BETWEEN {} AND {}"#,
        schema,
        table_name,
        base_id,
        base_id + 999
    ))
    .fetch_one(&pool)
    .await
    .expect("Failed to count records after");

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999, municipality_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(result.is_ok(), "Dry run should succeed");
    let (processed, inserted) = result.unwrap();
    assert_eq!(processed, 4, "Should process 4 records in dry run");
    assert_eq!(inserted, 4, "Should report 4 'inserted' records in dry run");
    assert_eq!(
        count_before, count_after,
        "No records should actually be inserted in dry run"
    );
}

#[tokio::test]
async fn test_address_batch_insertion_error_handling() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 500000-500999
    let base_id = 500001;
    let municipality_id = 500001;

    // Insert initial test data
    let inserted_ids = insert_test_addresses(&pool, base_id, municipality_id)
        .await
        .expect("Failed to insert test data");

    // Try to insert duplicate data (should fail due to primary key constraint)
    let duplicate_addresses = vec![AddressDbRecord {
        no_sequence: inserted_ids[0], // Duplicate primary key
        no_sequence_odonym: 999999,
        last_update: "2023-01-20".to_string(),
        postal_code: None,
        civic_number: "999".to_string(),
        civic_number_suffix: None,
        unit_number: None,
        unit_number_suffix: None,
        address_category: None,
        address_validity: None,
    }];

    let mut tx = pool.begin().await.expect("Failed to start transaction");
    let result = insert_addresses_batch(&mut tx, &duplicate_addresses, schema, table_name).await;

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999, municipality_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(result.is_err(), "Duplicate insertion should fail");
}

#[tokio::test]
async fn test_address_datetime_parsing_fix() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 600000-600999
    let base_id = 600001;
    let municipality_id = 600001;

    // First ensure we have the required odonyms
    insert_test_odonyms(&pool, base_id, municipality_id)
        .await
        .expect("Failed to insert test odonyms");

    // Create test CSV file with datetime format (the issue we fixed)
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    let csv_content = format!(
        r#"NO_SEQNC_NO_CIVQ;NO_SEQNC_ODONM;DH_MAJ;CO_POSTL;NO_CIVQ;NO_CIVQ_SUFFX;NO_APPRT;NO_APPRT_SUFFX;CO_CATGR_ADRS;CO_INDIC_ADRS_VALD
{};{};07-6-7 23:24:06;H3J1Y9;415;;;;;
{};{};2023-01-15 10:30:45;H3J2P8;417;A;;;RES;1
{};{};97-8-16;H3J2P9;419;;;;;0"#,
        base_id,
        base_id,
        base_id + 1,
        base_id,
        base_id + 2,
        base_id
    );
    fs::write(temp_file.path(), csv_content).expect("Failed to write test CSV");

    // Test CSV file processing with datetime formats
    let mut transaction = pool.begin().await.unwrap();
    let result = process_addresses_file(
        temp_file.path().to_str().unwrap(),
        10, // batch_size
        table_name,
        schema,
        Some(&mut transaction),
    )
    .await;
    transaction.commit().await.unwrap();

    // Assertions
    assert!(
        result.is_ok(),
        "CSV processing with datetime should succeed"
    );
    let (processed, inserted) = result.unwrap();
    assert_eq!(processed, 3, "Should process 3 records from CSV");
    assert_eq!(inserted, 3, "Should insert 3 records");

    // Query the inserted data to verify datetime parsing worked correctly
    let records: Vec<(i32, String)> = sqlx::query_as(&format!(
        r#"
        SELECT no_sequence, last_update::text
        FROM "{}"."{}"
        WHERE no_sequence BETWEEN {} AND {}
        ORDER BY no_sequence
        "#,
        schema,
        table_name,
        base_id,
        base_id + 2
    ))
    .fetch_all(&pool)
    .await
    .expect("Failed to query inserted records");

    assert_eq!(records.len(), 3, "Should have 3 records");

    // Verify the datetime parsing results
    assert_eq!(
        records[0].1, "2007-06-07",
        "First record: '07-6-7 23:24:06' should parse to '2007-06-07'"
    );
    assert_eq!(
        records[1].1, "2023-01-15",
        "Second record: '2023-01-15 10:30:45' should parse to '2023-01-15'"
    );
    assert_eq!(
        records[2].1, "1997-08-16",
        "Third record: '97-8-16' should parse to '1997-08-16'"
    );

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999, municipality_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;
}
