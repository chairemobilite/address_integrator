use backend::cli::import_stat_can_oda::{import_stat_can_oda, ImportStatCanOdaOptions};
use std::env;
use std::io::Write;
use tempfile::NamedTempFile;

#[tokio::test]
#[ignore] // This test requires a running Postgres instance
async fn test_import_workflow() {
    // This test should be run with a real Postgres database
    // Set DATABASE_URL environment variable to run this test

    // Skip if DATABASE_URL not set
    let connection_string = match env::var("DATABASE_URL") {
        Ok(url) => url,
        Err(_) => {
            println!("Skipping test_import_workflow - DATABASE_URL not set");
            return;
        }
    };

    // Create test schema and table
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&connection_string)
        .await
        .expect("Failed to connect to Postgres");

    // Try to create schema, ignore errors if it already exists
    let _ = sqlx::query("CREATE SCHEMA \"2024\"").execute(&pool).await;

    // Drop the table if it exists
    let _ = sqlx::query("DROP TABLE IF EXISTS \"2024\".\"test_table\"")
        .execute(&pool)
        .await;

    // Create the table
    sqlx::query(
        r#"
        CREATE TABLE "2024"."test_table" (
            id SERIAL PRIMARY KEY,
            original_id TEXT UNIQUE,
            group_id INTEGER,
            source_id INTEGER,
            provider_id INTEGER,
            provider TEXT,
            csd_id INTEGER,
            csd_name TEXT,
            unit_number_with_suffix TEXT,
            civic_number_with_suffix TEXT,
            full_street_name TEXT,
            street_name TEXT,
            street_type TEXT,
            street_direction TEXT,
            full_address TEXT,
            city TEXT,
            city_imputed TEXT,
            street_name_imputed TEXT,
            street_type_imputed TEXT,
            street_direction_imputed TEXT,
            postal_code TEXT,
            geog GEOGRAPHY(POINT, 4326)
        )
    "#,
    )
    .execute(&pool)
    .await
    .expect("Failed to create table");

    // Create a test CSV file
    let mut csv_file = NamedTempFile::new().unwrap();
    writeln!(csv_file, "id,latitude,longitude,group_id,source_id,pruid,provider,csduid,csdname,unit,street_no,street,str_name,str_type,str_dir,full_addr,city,city_pcs,str_name_pcs,str_type_pcs,str_dir_pcs,postal_code").unwrap();
    writeln!(csv_file, "test1,45.5,-75.0,1,2,3,TestProvider,4,TestCSD,Unit1,123,Street One,One,Ave,N,123 One Ave N,Ottawa,,,,,K1A0A1").unwrap();
    writeln!(csv_file, "test2,45.6,-75.1,1,2,3,TestProvider,4,TestCSD,Unit2,456,Street Two,Two,St,S,456 Two St S,Ottawa,,,,,K1A0A2").unwrap();

    // Run the import
    let options = ImportStatCanOdaOptions {
        file: csv_file.path().to_str().unwrap().to_string(),
        batch_size: 10,
        table: "\"2024\".\"test_table\"".to_string(),
        dry_run: false,
        truncate: false,
        skip_db: false,
    };

    let result = import_stat_can_oda(options).await;
    assert!(result.is_ok());

    // Verify data was imported
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM \"2024\".\"test_table\"")
        .fetch_one(&pool)
        .await
        .expect("Failed to query table");

    assert_eq!(count.0, 2);
}
