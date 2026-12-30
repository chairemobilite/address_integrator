mod common;

// Own file: an import locks the DGEQ tables until its end, and cargo runs the test files one after the
// other, unlike the tests of a file.
// The municipalities, odonyms and addresses of the test have the ids 700001 and 700002.
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test import_dgeq_integration_tests

use backend::cli::dgeq::DgeqCsvTable;
use backend::cli::import_dgeq::{import_dgeq, ImportDgeqOptions};
use backend::db::dgeq::connection::{
    get_full_addresses_table, get_municipalities_table, get_odonyms_table, get_schema,
};
use shared::types::dgeq::{
    AddressDbRecord, AdministrativeRegionDbRecord, ElementCodeDbRecord, ElementCodeValueDbRecord,
    MrcDbRecord, MunicipalityDbRecord, OdonymComponentDbRecord, OdonymDbRecord, PostalCodeDbRecord,
};
use sqlx::{Pool, Postgres};
use std::path::Path;

const PREVIOUS_ID: i32 = 700001;
const NEXT_ID: i32 = 700002;

/// Name of a DGEQ table with its schema
fn full_name(table: &str) -> String {
    format!("\"{}\".\"{table}\"", get_schema())
}

/// Delete the municipalities, odonyms and addresses of the test
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [
        get_full_addresses_table(),
        full_name(get_odonyms_table()),
        full_name(get_municipalities_table()),
    ] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE no_sequence IN ($1, $2)"
        ))
        .bind(PREVIOUS_ID)
        .bind(NEXT_ID)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Write the DGEQ file of the records of type `T`, returning its path
fn write_file<T: DgeqCsvTable>(directory: &Path, rows: &[String]) -> String {
    let path = directory.join(format!("{}.csv", T::PLURAL));
    let contents = format!("{}\n{}\n", T::EXPECTED_HEADERS, rows.join("\n"));
    std::fs::write(&path, contents).unwrap();
    path.to_str().unwrap().to_string()
}

/// Row of the addresses file, on the odonym of the same id
fn address_row(id: i32, civic_number: &str) -> String {
    format!("{id};{id};2023-01-15;;{civic_number};;;;;")
}

/// Import a municipality and its only odonym, both with this id, and the rows of an addresses file, one
/// row per batch. The other files have no row.
async fn import(
    id: i32,
    municipality_name: &str,
    address_rows: &[String],
    truncate: bool,
) -> anyhow::Result<()> {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    let municipality_row = format!("{id};{municipality_name};{municipality_name};;;;;;;");
    let odonym_row = format!("{id};{id};Pins;PINS;;;;;;;;;PINS, RUE DES;;");
    import_dgeq(ImportDgeqOptions {
        municipalities_file: write_file::<MunicipalityDbRecord>(path, &[municipality_row]),
        odonyms_file: write_file::<OdonymDbRecord>(path, &[odonym_row]),
        odonym_components_file: write_file::<OdonymComponentDbRecord>(path, &[]),
        addresses_file: write_file::<AddressDbRecord>(path, address_rows),
        element_codes_file: write_file::<ElementCodeDbRecord>(path, &[]),
        element_code_values_file: write_file::<ElementCodeValueDbRecord>(path, &[]),
        postal_codes_file: write_file::<PostalCodeDbRecord>(path, &[]),
        mrcs_file: write_file::<MrcDbRecord>(path, &[]),
        administrative_regions_file: write_file::<AdministrativeRegionDbRecord>(path, &[]),
        batch_size: 1,
        dry_run: false,
        truncate,
        skip_db: false,
    })
    .await
}

/// Names of the municipalities and civic numbers of the addresses of the test
async fn imported_names(pool: &Pool<Postgres>) -> Vec<String> {
    sqlx::query_scalar(&format!(
        "SELECT name FROM {} WHERE no_sequence IN ($1, $2) \
         UNION ALL SELECT civic_number FROM {} WHERE no_sequence IN ($1, $2) ORDER BY 1",
        full_name(get_municipalities_table()),
        get_full_addresses_table()
    ))
    .bind(PREVIOUS_ID)
    .bind(NEXT_ID)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_failed_import_keeps_previous_dgeq_data() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    import(
        PREVIOUS_ID,
        "Previous",
        &[address_row(PREVIOUS_ID, "1")],
        false,
    )
    .await
    .unwrap();
    let previous_names = imported_names(&pool).await;

    // (label, truncate, id of the new rows): they have the id of the previous rows when the tables are
    // emptied, a duplicate otherwise
    let cases = [
        ("tables emptied", true, PREVIOUS_ID),
        ("rows added to the previous ones", false, NEXT_ID),
    ];
    let mut results = Vec::new();
    for (label, truncate, id) in cases {
        let address_rows = [address_row(id, "2"), "invalid;;;;;;;;;".to_string()];
        let result = import(id, "New", &address_rows, truncate).await;
        results.push((label, result, imported_names(&pool).await));
    }
    cleanup(&pool).await;
    pool.close().await;

    assert_eq!(previous_names, ["1", "Previous"]);
    for (label, result, names) in results {
        let error = result.unwrap_err().to_string();
        assert!(
            error.starts_with("Failed to deserialize CSV record"),
            "{label}: {error}"
        );
        assert_eq!(names, previous_names, "{label}");
    }
}
