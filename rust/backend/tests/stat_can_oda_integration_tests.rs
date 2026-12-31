mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses unique, non-overlapping ID ranges to ensure complete test isolation:
// - test_stat_can_oda_geojson_roundtrip_integration: 600000-600999
// - test_stat_can_oda_postgis_geojson_query_integration: 700000-700999
// - test_stat_can_oda_geometry_null_handling_integration: 800000-800999
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test stat_can_oda_integration_tests
// Or all tests: RUN_INTEGRATION_TESTS=true cargo test

use backend::cli::import_stat_can_oda::{import_stat_can_oda, ImportStatCanOdaOptions};
use backend::db::stat_can_oda::connection::{
    get_addresses_table, get_full_addresses_table, get_schema,
};
use shared::types::stat_can_oda::StatCanOdaRecord;
use sqlx::{Pool, Postgres, Row};

/// Insert test StatCan ODA record with geometry
async fn insert_test_record_with_geojson(
    pool: &Pool<Postgres>,
    base_id: i32,
    longitude: f64,
    latitude: f64,
) -> Result<i32, sqlx::Error> {
    let schema = get_schema();
    let table_name = get_addresses_table();

    let mut tx = pool.begin().await?;

    // Insert a test record with geometry using ST_GeomFromGeoJSON
    let record_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            original_id, group_id, source_id, provider_id, provider,
            csd_id, csd_name, unit_number_with_suffix, civic_number_with_suffix,
            full_street_name, street_name, street_type, street_direction,
            full_address, city, postal_code, geog
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
            ST_GeomFromGeoJSON($17)
        ) RETURNING id
        "#,
        schema, table_name
    ))
    .bind(format!("test-original-{}", base_id))
    .bind(1)
    .bind(2)
    .bind(3)
    .bind("Test Provider")
    .bind(1001)
    .bind("Test CSD")
    .bind("101")
    .bind("123A")
    .bind("Test Street")
    .bind("Test")
    .bind("Street")
    .bind("N")
    .bind("123A Test Street N")
    .bind("Test City")
    .bind("H3A 1B2")
    .bind(format!(
        r#"{{"type": "Point", "coordinates": [{}, {}]}}"#,
        longitude, latitude
    ))
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(record_id)
}

/// Clean up test data for a specific ID range
async fn cleanup_test_data_range(
    pool: &Pool<Postgres>,
    start_id: i32,
    end_id: i32,
) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    let table_name = get_addresses_table();

    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE id BETWEEN $1 AND $2"#,
        schema, table_name
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(pool)
    .await?;

    Ok(())
}

/// Test that demonstrates complete GeoJSON roundtrip with PostGIS
/// Insert -> Query with ST_AsGeoJSON -> Verify geometry
#[tokio::test]
async fn test_stat_can_oda_geojson_roundtrip_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Use unique ID range: 600000-600999
    let base_id = 600001 + (chrono::Utc::now().timestamp() % 1000) as i32; // Add timestamp for uniqueness
    let test_longitude = -73.5456;
    let test_latitude = 45.5088;

    // Insert test record with geometry using ST_GeomFromGeoJSON
    let record_id = insert_test_record_with_geojson(&pool, base_id, test_longitude, test_latitude)
        .await
        .expect("Failed to insert test record");

    // Simple query to verify the geometry was stored and can be retrieved as GeoJSON
    let query = format!(
        r#"
        SELECT 
            id, original_id,
            ST_AsGeoJSON(geog) as geog_json,
            ST_X(geog::geometry) as longitude,
            ST_Y(geog::geometry) as latitude
        FROM "{}"."{}"
        WHERE id = $1
        "#,
        get_schema(),
        get_addresses_table()
    );

    let row = sqlx::query(&query)
        .bind(record_id)
        .fetch_one(&pool)
        .await
        .expect("Failed to query record");

    // Extract values
    let geojson_str: String = row.get("geog_json");
    let longitude: f64 = row.get("longitude");
    let latitude: f64 = row.get("latitude");

    // Cleanup
    cleanup_test_data_range(&pool, record_id, record_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert_eq!(row.get::<i32, _>("id"), record_id);
    assert_eq!(
        row.get::<String, _>("original_id"),
        format!("test-original-{}", base_id)
    );

    // Verify coordinates match expected values
    assert!((longitude - test_longitude).abs() < 0.0001);
    assert!((latitude - test_latitude).abs() < 0.0001);

    // Test that GeoJSON can be parsed and has correct structure
    let geojson: serde_json::Value =
        serde_json::from_str(&geojson_str).expect("Should be valid GeoJSON");

    assert_eq!(geojson["type"], "Point");
    assert!(geojson["coordinates"].is_array());

    let coords = geojson["coordinates"].as_array().unwrap();
    assert_eq!(coords.len(), 2);

    let geojson_lon = coords[0].as_f64().unwrap();
    let geojson_lat = coords[1].as_f64().unwrap();

    assert!((geojson_lon - test_longitude).abs() < 0.0001);
    assert!((geojson_lat - test_latitude).abs() < 0.0001);

    println!(
        "✅ GeoJSON roundtrip test passed! Geometry correctly stored and retrieved as GeoJSON"
    );
}

/// Test PostGIS queries with GeoJSON output work seamlessly with our types
#[tokio::test]
async fn test_stat_can_oda_postgis_geojson_query_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 700000-700999
    let test_points = [
        (-73.5456, 45.5088), // Montreal area
        (-73.5432, 45.5076), // Nearby point
        (-73.5401, 45.5060), // Another nearby point
    ];

    let mut inserted_ids = Vec::new();

    // Insert multiple test records
    for (i, (lon, lat)) in test_points.iter().enumerate() {
        let record_id = insert_test_record_with_geojson(&pool, 700001 + i as i32, *lon, *lat)
            .await
            .expect("Failed to insert test record");
        inserted_ids.push(record_id);
    }

    // Test spatial query with GeoJSON output - find points within distance
    let spatial_query = format!(
        r#"
        SELECT 
            id, original_id, full_address,
            ST_AsGeoJSON(geog) as geog,
            ST_Distance(geog, ST_GeomFromGeoJSON($1)) as distance_meters
        FROM "{}"."{}"
        WHERE ST_DWithin(geog, ST_GeomFromGeoJSON($1), $2)
        ORDER BY distance_meters
        "#,
        schema, table_name
    );

    let center_point = r#"{"type": "Point", "coordinates": [-73.5456, 45.5088]}"#;
    let radius_meters = 2000.0; // 2km radius

    let rows = sqlx::query(&spatial_query)
        .bind(center_point)
        .bind(radius_meters)
        .fetch_all(&pool)
        .await
        .expect("Failed to execute spatial query");

    // Cleanup
    for record_id in &inserted_ids {
        cleanup_test_data_range(&pool, *record_id, *record_id)
            .await
            .expect("Failed to cleanup test data");
    }

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(
        rows.len() >= 3,
        "Should find at least 3 records within radius"
    );

    // Test that all returned records have valid GeoJSON
    for row in &rows {
        let geojson_str: String = row.get("geog");
        let distance: Option<f64> = row.get("distance_meters");

        // Parse GeoJSON to verify it's valid
        let _geojson: serde_json::Value =
            serde_json::from_str(&geojson_str).expect("Should be valid GeoJSON");

        // Verify distance is within our radius
        if let Some(dist) = distance {
            assert!(
                dist <= radius_meters,
                "Distance {} should be within radius {}",
                dist,
                radius_meters
            );
        }
    }
}

/// Test null geometry handling
#[tokio::test]
async fn test_stat_can_oda_geometry_null_handling_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table_name = get_addresses_table();

    // Use unique ID range: 800000-800999
    let mut tx = pool.begin().await.expect("Failed to start transaction");

    // Insert a record with NULL geometry
    let record_id: i32 = sqlx::query_scalar(&format!(
        r#"
        INSERT INTO "{}"."{}" (
            original_id, group_id, source_id, provider,
            civic_number_with_suffix, full_street_name, city, geog
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, NULL
        ) RETURNING id
        "#,
        schema, table_name
    ))
    .bind("test-null-geog-800001")
    .bind(1)
    .bind(2)
    .bind("Test Provider")
    .bind("123")
    .bind("Test Street")
    .bind("Test City")
    .fetch_one(&mut *tx)
    .await
    .expect("Failed to insert record with NULL geometry");

    tx.commit().await.expect("Failed to commit transaction");

    // Query the record back
    let query = format!(
        r#"
        SELECT 
            id, original_id, group_id, source_id, provider,
            civic_number_with_suffix, full_street_name, city,
            ST_AsGeoJSON(geog) as geog
        FROM "{}"."{}"
        WHERE id = $1
        "#,
        schema, table_name
    );

    let row = sqlx::query(&query)
        .bind(record_id)
        .fetch_one(&pool)
        .await
        .expect("Failed to query record");

    // Test that NULL geometry becomes None in our deserialization
    let geog_value: Option<String> = row.get("geog");

    // Cleanup
    cleanup_test_data_range(&pool, record_id, record_id)
        .await
        .expect("Failed to cleanup test data");

    // Close the pool
    pool.close().await;

    // Assertions
    assert!(geog_value.is_none(), "NULL geometry should be None");

    // Test manual deserialization with null geog
    let record_with_null_geog_json = format!(
        r#"{{"id": {}, "original_id": "test-null-geog-800001", "group_id": 1, "source_id": 2, "provider": "Test Provider", "civic_number_with_suffix": "123", "full_street_name": "Test Street", "city": "Test City", "geog": null}}"#,
        record_id
    );

    let deserialized_record: StatCanOdaRecord = serde_json::from_str(&record_with_null_geog_json)
        .expect("Failed to deserialize record with null GeoJSON");

    assert!(
        deserialized_record.geog.is_none(),
        "Null GeoJSON should deserialize to None"
    );
}

/// Test comprehensive GeoJSON functionality with different geometry types
#[tokio::test]
async fn test_stat_can_oda_comprehensive_geojson_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Test with different coordinate precision levels
    let test_cases = [
        (-73.5456789123, 45.5088123456), // High precision
        (-73.5, 45.5),                   // Low precision
        (-123.456, 56.789),              // Different region
    ];

    let mut inserted_ids = Vec::new();

    for (i, (lon, lat)) in test_cases.iter().enumerate() {
        let record_id = insert_test_record_with_geojson(&pool, 900001 + i as i32, *lon, *lat)
            .await
            .expect("Failed to insert test record");
        inserted_ids.push(record_id);
    }

    // Test bulk query with GeoJSON
    let full_table_name = get_full_addresses_table();
    let bulk_query = format!(
        r#"
        SELECT 
            id, original_id,
            ST_AsGeoJSON(geog) as geog,
            ST_X(geog::geometry) as longitude,
            ST_Y(geog::geometry) as latitude
        FROM {}
        WHERE id = ANY($1)
        ORDER BY id
        "#,
        full_table_name
    );

    let rows = sqlx::query(&bulk_query)
        .bind(&inserted_ids)
        .fetch_all(&pool)
        .await
        .expect("Failed to execute bulk query");

    // Cleanup
    for record_id in &inserted_ids {
        cleanup_test_data_range(&pool, *record_id, *record_id)
            .await
            .expect("Failed to cleanup test data");
    }

    // Close the pool
    pool.close().await;

    // Assertions
    assert_eq!(rows.len(), test_cases.len());

    for (i, row) in rows.iter().enumerate() {
        let geojson_str: String = row.get("geog");
        let longitude: f64 = row.get("longitude");
        let latitude: f64 = row.get("latitude");

        // Verify coordinates match expected values
        let expected = test_cases[i];
        assert!((longitude - expected.0).abs() < 0.0001);
        assert!((latitude - expected.1).abs() < 0.0001);

        // Test that GeoJSON can be parsed
        let geojson: serde_json::Value =
            serde_json::from_str(&geojson_str).expect("Should be valid GeoJSON");

        assert_eq!(geojson["type"], "Point");
        assert!(geojson["coordinates"].is_array());

        let coords = geojson["coordinates"].as_array().unwrap();
        assert_eq!(coords.len(), 2);

        let geojson_lon = coords[0].as_f64().unwrap();
        let geojson_lat = coords[1].as_f64().unwrap();

        assert!((geojson_lon - expected.0).abs() < 0.0001);
        assert!((geojson_lat - expected.1).abs() < 0.0001);
    }
}

/// Test end-to-end GeoJSON functionality using the import CLI
/// This verifies that CSV -> Import -> Database -> GeoJSON roundtrip works correctly
#[tokio::test]
async fn test_stat_can_oda_import_cli_geojson_integration() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Use unique ID range: 1000000-1000999
    let base_timestamp = chrono::Utc::now().timestamp() % 100000;

    // Create test CSV file with StatCan ODA data including coordinates
    let temp_file = tempfile::NamedTempFile::new().expect("Failed to create temp file");
    let csv_content = format!(
        r#"id,group_id,source_id,pruid,provider,csduid,csdname,unit,street_no,street,str_name,str_type,str_dir,full_addr,city,city_pcs,str_name_pcs,str_type_pcs,str_dir_pcs,postal_code,latitude,longitude
test-import-{}-1,1,2,3,Test Provider,1001,Test CSD,101,123A,Main Street,Main,Street,N,123A Main Street N,Test City,TEST CITY,MAIN,STREET,N,H3A 1B2,45.5088,-73.5456
test-import-{}-2,1,2,3,Test Provider,1002,Test CSD 2,102,456B,Oak Avenue,Oak,Avenue,S,456B Oak Avenue S,Test City 2,TEST CITY 2,OAK,AVENUE,S,H3B 2C3,45.5076,-73.5432
test-import-{}-3,1,2,3,Test Provider,1003,Test CSD 3,,789,Pine Boulevard,Pine,Boulevard,E,789 Pine Boulevard E,Test City 3,TEST CITY 3,PINE,BOULEVARD,E,H3C 3D4,45.5060,-73.5401"#,
        base_timestamp, base_timestamp, base_timestamp
    );

    std::fs::write(temp_file.path(), csv_content).expect("Failed to write test CSV");

    // Import using the CLI function with a small batch size
    let import_options = backend::cli::import_stat_can_oda::ImportStatCanOdaOptions {
        file: temp_file.path().to_str().unwrap().to_string(),
        batch_size: 2, // Small batch to test batch processing
        dry_run: false,
        truncate: false,
        skip_db: false,
    };

    // Run the import
    let import_result =
        backend::cli::import_stat_can_oda::import_stat_can_oda(import_options).await;
    assert!(
        import_result.is_ok(),
        "Import should succeed: {:?}",
        import_result.err()
    );

    // Query the imported records using GeoJSON
    let schema = get_schema();
    let table_name = get_addresses_table();
    let query = format!(
        r#"
        SELECT 
            id, original_id, provider, csd_name, civic_number_with_suffix,
            full_street_name, city, postal_code,
            ST_AsGeoJSON(geog) as geog_json,
            ST_X(geog::geometry) as longitude,
            ST_Y(geog::geometry) as latitude
        FROM "{}"."{}"
        WHERE original_id LIKE 'test-import-{}-%'
        ORDER BY original_id
        "#,
        schema, table_name, base_timestamp
    );

    let rows = sqlx::query(&query)
        .fetch_all(&pool)
        .await
        .expect("Failed to query imported records");

    // Expected test data
    let expected_records = [
        (
            format!("test-import-{}-1", base_timestamp),
            "123A",
            "Main Street",
            "H3A 1B2",
            45.5088,
            -73.5456,
        ),
        (
            format!("test-import-{}-2", base_timestamp),
            "456B",
            "Oak Avenue",
            "H3B 2C3",
            45.5076,
            -73.5432,
        ),
        (
            format!("test-import-{}-3", base_timestamp),
            "789",
            "Pine Boulevard",
            "H3C 3D4",
            45.5060,
            -73.5401,
        ),
    ];

    // Collect record IDs for cleanup
    let mut record_ids = Vec::new();

    // Verify imported data
    assert_eq!(rows.len(), 3, "Should have imported 3 records");

    for (i, row) in rows.iter().enumerate() {
        let record_id: i32 = row.get("id");
        record_ids.push(record_id);

        let (
            expected_original_id,
            expected_civic,
            expected_street,
            expected_postal,
            expected_lat,
            expected_lon,
        ) = &expected_records[i];

        // Verify basic data
        assert_eq!(row.get::<String, _>("original_id"), *expected_original_id);
        assert_eq!(
            row.get::<Option<String>, _>("civic_number_with_suffix"),
            Some(expected_civic.to_string())
        );
        assert_eq!(
            row.get::<Option<String>, _>("full_street_name"),
            Some(expected_street.to_string())
        );
        assert_eq!(
            row.get::<Option<String>, _>("postal_code"),
            Some(expected_postal.to_string())
        );
        assert_eq!(
            row.get::<Option<String>, _>("provider"),
            Some("Test Provider".to_string())
        );

        // Verify geometry coordinates
        let longitude: f64 = row.get("longitude");
        let latitude: f64 = row.get("latitude");
        assert!(
            (longitude - expected_lon).abs() < 0.0001,
            "Longitude mismatch for record {}",
            i
        );
        assert!(
            (latitude - expected_lat).abs() < 0.0001,
            "Latitude mismatch for record {}",
            i
        );

        // Verify GeoJSON structure
        let geojson_str: String = row.get("geog_json");
        let geojson: serde_json::Value =
            serde_json::from_str(&geojson_str).expect("Should be valid GeoJSON");

        assert_eq!(geojson["type"], "Point");
        assert!(geojson["coordinates"].is_array());

        let coords = geojson["coordinates"].as_array().unwrap();
        assert_eq!(coords.len(), 2);

        let geojson_lon = coords[0].as_f64().unwrap();
        let geojson_lat = coords[1].as_f64().unwrap();

        assert!(
            (geojson_lon - expected_lon).abs() < 0.0001,
            "GeoJSON longitude mismatch for record {}",
            i
        );
        assert!(
            (geojson_lat - expected_lat).abs() < 0.0001,
            "GeoJSON latitude mismatch for record {}",
            i
        );
    }

    // Test a spatial query to verify the geometry is functional
    let spatial_query = format!(
        r#"
        SELECT 
            COUNT(*) as count,
            AVG(ST_Distance(geog, ST_GeomFromGeoJSON($1))) as avg_distance
        FROM "{}"."{}"
        WHERE original_id LIKE 'test-import-{}-%'
        "#,
        schema, table_name, base_timestamp
    );

    let center_point = r#"{"type": "Point", "coordinates": [-73.5443, 45.5075]}"#;
    let spatial_row = sqlx::query(&spatial_query)
        .bind(center_point)
        .fetch_one(&pool)
        .await
        .expect("Failed to execute spatial query");

    let count: i64 = spatial_row.get("count");
    let avg_distance: Option<f64> = spatial_row.get("avg_distance");

    assert_eq!(count, 3, "Spatial query should find all 3 records");
    assert!(
        avg_distance.is_some(),
        "Average distance should be calculated"
    );
    assert!(
        avg_distance.unwrap() < 5000.0,
        "Average distance should be reasonable (< 5km)"
    );

    // Cleanup
    for record_id in &record_ids {
        cleanup_test_data_range(&pool, *record_id, *record_id)
            .await
            .ok();
    }

    // Close the pool
    pool.close().await;

    println!("✅ Import CLI GeoJSON integration test passed!");
    println!("   • Successfully imported 3 records from CSV");
    println!("   • Verified geometry coordinates are preserved");
    println!("   • Confirmed GeoJSON output is valid");
    println!("   • Tested spatial queries work correctly");
}

/// The addresses are replaced together: the existing ones are kept when one of the file cannot be inserted, even if
/// the former batches were
#[tokio::test]
async fn test_failed_import_keeps_the_existing_addresses() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let table = get_full_addresses_table();
    let delete_test_addresses =
        format!("DELETE FROM {table} WHERE original_id LIKE 'test-failed-import-%'");
    sqlx::query(&delete_test_addresses)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {table} (original_id) VALUES ('test-failed-import-existing')"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let file = tempfile::NamedTempFile::new().unwrap();
    // The ids are unique in the table
    std::fs::write(
        file.path(),
        "id,latitude,longitude\ntest-failed-import-1,45.5,-73.5\ntest-failed-import-1,45.5,-73.5\n",
    )
    .unwrap();

    let import = import_stat_can_oda(ImportStatCanOdaOptions {
        file: file.path().to_str().unwrap().to_string(),
        batch_size: 1,
        dry_run: false,
        truncate: true,
        skip_db: false,
    })
    .await;
    let stored: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT original_id FROM {table} WHERE original_id LIKE 'test-failed-import-%'"
    ))
    .fetch_all(&pool)
    .await
    .unwrap();
    sqlx::query(&delete_test_addresses)
        .execute(&pool)
        .await
        .unwrap();

    assert!(import.is_err());
    assert_eq!(stored, ["test-failed-import-existing"]);
}

/// A batch longer than the delay before the warning is waited for, and inserted once
#[tokio::test]
async fn test_import_of_a_slow_batch() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let table = get_full_addresses_table();
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        "id,latitude,longitude\ntest-slow-batch-1,45.5,-73.5\n",
    )
    .unwrap();
    // The insertion waits for the end of this transaction, which has the same unique id
    let mut other = pool.begin().await.unwrap();
    sqlx::query(&format!(
        "INSERT INTO {table} (original_id) VALUES ('test-slow-batch-1')"
    ))
    .execute(&mut *other)
    .await
    .unwrap();

    let (import, _) = tokio::join!(
        import_stat_can_oda(ImportStatCanOdaOptions {
            file: file.path().to_str().unwrap().to_string(),
            batch_size: 1,
            dry_run: false,
            truncate: false,
            skip_db: false,
        }),
        async {
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            other.rollback().await.unwrap();
        }
    );
    let deleted = sqlx::query(&format!(
        "DELETE FROM {table} WHERE original_id = 'test-slow-batch-1'"
    ))
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(import.err().map(|error| error.to_string()), None);
    assert_eq!(deleted.rows_affected(), 1);
}
