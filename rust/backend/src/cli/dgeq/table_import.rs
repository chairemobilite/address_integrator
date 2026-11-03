use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use sqlx::query_builder::Separated;
use sqlx::{Pool, Postgres, QueryBuilder, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::time::Instant;

use crate::cli::import_common::{count_lines, create_progress_bar, format_time};

/// A DGEQ CSV file (delimiter `;`, with headers) imported into one table of the DGEQ schema.
///
/// Each implementor is the record type deserialized from a CSV row; the constants describe the
/// messages, the target columns and the per-file import options.
pub trait DgeqCsvTable: DeserializeOwned {
    /// Prefix of the progress bar, e.g. `"Odonym components"`
    const PROGRESS_LABEL: &'static str;
    /// Plural noun used in messages, e.g. `"odonym components"`
    const PLURAL: &'static str;
    /// Singular noun used in the commit summary, e.g. `"odonym component"`
    const SINGULAR: &'static str;
    /// Header line expected in the CSV file; a mismatch only prints a warning
    const EXPECTED_HEADERS: &'static str;
    /// Table columns, in the order of the values bound by [`DgeqCsvTable::bind_values`]
    const COLUMNS: &'static [&'static str];
    /// Set the transaction to `session_replication_role = 'replica'` (constraints ignored until commit)
    const REPLICA_MODE: bool = true;
    /// Count the table rows after the commit and print the total
    const VERIFY_COMMIT_COUNT: bool = true;
    /// In dry run mode, report the processed records as inserted
    const DRY_RUN_COUNTS_AS_INSERTED: bool = false;

    /// Push the values of this record, one per column of [`DgeqCsvTable::COLUMNS`].
    ///
    /// # Arguments
    /// * `row` - Separated builder of the current `VALUES` tuple
    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()>;
}

/// Import a DGEQ CSV file into its table, in batches, within one transaction.
///
/// # Arguments
/// * `file_path` - Path of the CSV file
/// * `batch_size` - Number of records per multi-row insert
/// * `dry_run` - Parse the file without writing to the database
/// * `table_name` - Target table
/// * `schema` - Schema of the target table
/// * `pool` - Database pool; nothing is written when `None`
///
/// # Returns
/// The numbers of processed and inserted records
pub async fn process_dgeq_file<T: DgeqCsvTable>(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    let start_time = Instant::now();
    let mut total_processed = 0;
    let mut total_inserted = 0;

    // Get total lines for progress bar
    let total_lines = count_lines(file_path)?;
    let progress_bar = create_progress_bar(total_lines, T::PROGRESS_LABEL);

    // Print header info to diagnose any issues
    println!("Opening {} file: {}", T::PLURAL, file_path);

    // Read the first line to check headers
    let file = File::open(file_path).context("Failed to open file")?;
    let header = BufReader::new(file)
        .lines()
        .next()
        .context("File is empty")?
        .context("Failed to read header line")?;
    println!("CSV Headers: {}", header);
    if header.trim() != T::EXPECTED_HEADERS {
        println!("Warning: CSV headers don't match expected format");
        println!("Expected: {}", T::EXPECTED_HEADERS);
        println!("Actual:   {}", header.trim());
    }

    // Create CSV reader with more flexible settings
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .flexible(true)
        .trim(csv::Trim::All)
        .has_headers(true)
        .from_path(file_path)
        .context("Failed to create CSV reader")?;

    // Begin transaction if not in dry run mode
    let mut transaction = match pool {
        Some(p) if !dry_run => {
            let mut tx = p.begin().await.context("Failed to start transaction")?;
            if T::REPLICA_MODE {
                // Constraints ignored until the commit or rollback, on the connection of the transaction
                sqlx::query("SET LOCAL session_replication_role = 'replica'")
                    .execute(&mut *tx)
                    .await
                    .context(
                        "Failed to set the transaction to replica mode (disables constraints)",
                    )?;
            }
            Some(tx)
        }
        _ => None,
    };

    let mut records: Vec<T> = Vec::with_capacity(batch_size);
    let mut rows = reader.deserialize::<T>();
    loop {
        let is_last = match rows.next() {
            Some(Ok(record)) => {
                records.push(record);
                total_processed += 1;
                progress_bar.inc(1);
                false
            }
            Some(Err(e)) => {
                let line_number = rows.reader().position().line();
                return Err(anyhow::anyhow!(
                    "Failed to deserialize CSV record at line {}: {}",
                    line_number,
                    e
                ));
            }
            None => true,
        };

        // Insert batch when it reaches the batch size, and the remaining records at the end
        if records.len() >= batch_size || (is_last && !records.is_empty()) {
            if dry_run {
                if T::DRY_RUN_COUNTS_AS_INSERTED {
                    total_inserted += records.len();
                }
            } else if let Some(tx) = transaction.as_mut() {
                total_inserted += insert_dgeq_batch(&records, table_name, schema, tx).await?;
            }
            records.clear();
        }
        if is_last {
            break;
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        println!("Committing transaction for {}...", T::PLURAL);
        tx.commit().await.context("Failed to commit transaction")?;

        if let (true, Some(p)) = (T::VERIFY_COMMIT_COUNT, pool) {
            // First verify the transaction was committed successfully
            println!("Validating all data was successfully committed...");
            let count: i64 = sqlx::query_scalar(&format!(
                "SELECT COUNT(*) FROM \"{}\".\"{}\"",
                schema, table_name
            ))
            .fetch_one(p)
            .await
            .with_context(|| format!("Failed to count {}", T::PLURAL))?;
            println!("Successfully committed {} {} records", count, T::SINGULAR);
        }
    }

    // Finalize progress bar
    let elapsed = start_time.elapsed();
    let records_per_sec = if elapsed.as_secs() > 0 {
        total_processed as f64 / elapsed.as_secs_f64()
    } else {
        total_processed as f64
    };

    progress_bar.finish_with_message(format!(
        "Processed {} records in {} ({:.1} records/sec)",
        total_processed,
        format_time(elapsed.as_secs_f64()),
        records_per_sec
    ));

    Ok((total_processed, total_inserted))
}

/// Insert a batch of records with one multi-row insert, triggers of the table disabled meanwhile.
///
/// # Arguments
/// * `records` - Records to insert
/// * `table_name` - Target table
/// * `schema` - Schema of the target table
/// * `transaction` - Transaction in which to insert
///
/// # Returns
/// The number of inserted rows
pub async fn insert_dgeq_batch<T: DgeqCsvTable>(
    records: &[T],
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Temporarily disable constraints on this table
    sqlx::query(&format!(
        "ALTER TABLE \"{}\".\"{}\" DISABLE TRIGGER ALL",
        schema, table_name
    ))
    .execute(&mut **transaction)
    .await
    .with_context(|| format!("Failed to disable triggers on {} table", T::PLURAL))?;

    let inserted = build_insert_query(records, table_name, schema)?
        .build()
        .execute(&mut **transaction)
        .await
        .with_context(|| format!("Failed to insert {} batch", T::PLURAL))?
        .rows_affected() as usize;

    // Re-enable constraints
    sqlx::query(&format!(
        "ALTER TABLE \"{}\".\"{}\" ENABLE TRIGGER ALL",
        schema, table_name
    ))
    .execute(&mut **transaction)
    .await
    .with_context(|| format!("Failed to re-enable triggers on {} table", T::PLURAL))?;

    Ok(inserted)
}

/// Build the multi-row `INSERT` of `records`, stopping at the first record that fails to bind.
fn build_insert_query<'a, T: DgeqCsvTable>(
    records: &'a [T],
    table_name: &str,
    schema: &str,
) -> Result<QueryBuilder<'a, Postgres>> {
    let mut query_builder = QueryBuilder::new(format!(
        "INSERT INTO \"{}\".\"{}\" ({}) ",
        schema,
        table_name,
        T::COLUMNS.join(", ")
    ));
    let mut bind_error = None;
    query_builder.push_values(records, |mut row, record| {
        if bind_error.is_none() {
            bind_error = record.bind_values(&mut row).err();
        }
    });
    match bind_error {
        Some(e) => Err(e),
        None => Ok(query_builder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::types::dgeq::*;

    /// Number of values in the first `VALUES` tuple (no value expression contains `, `)
    fn first_tuple_value_count<T: DgeqCsvTable>(record: &T) -> usize {
        let query = build_insert_query(std::slice::from_ref(record), "t", "s").unwrap();
        let sql = query.sql();
        let tuple = &sql[sql.find("VALUES (").unwrap() + "VALUES (".len()..sql.len() - 1];
        tuple.split(", ").count()
    }

    fn header_count<T: DgeqCsvTable>() -> usize {
        T::EXPECTED_HEADERS.split(';').count()
    }

    fn sample_address() -> AddressDbRecord {
        AddressDbRecord {
            no_sequence: 1,
            no_sequence_odonym: 2,
            last_update: "2023-01-15 10:30:00".to_string(),
            postal_code: Some("H3A 1B2".to_string()),
            civic_number: "1234".to_string(),
            civic_number_suffix: None,
            unit_number: Some("101".to_string()),
            unit_number_suffix: None,
            address_category: Some("RES".to_string()),
            address_validity: Some("1".to_string()),
        }
    }

    fn sample_odonym(official_no_sequence: Option<i32>) -> OdonymDbRecord {
        OdonymDbRecord {
            no_sequence: 1,
            no_sequence_municipality: 2,
            name: "Pins".to_string(),
            sortable_name: "PINS".to_string(),
            component_code: Some("RU".to_string()),
            last_update: Some("23-1-15".to_string()),
            component_format: None,
            is_officialized: None,
            type_odonym: None,
            code_liaison: Some("DES".to_string()),
            orientation: None,
            official_no_sequence,
            full_name_indexing: "PINS, RUE DES".to_string(),
            full_name_normal: None,
            full_name_postal_abbreviated: None,
        }
    }

    /// (table label, values in the first tuple, column count, expected header count)
    fn value_counts() -> Vec<(&'static str, usize, usize, usize)> {
        fn case<T: DgeqCsvTable>(record: T) -> (&'static str, usize, usize, usize) {
            (
                T::PLURAL,
                first_tuple_value_count(&record),
                T::COLUMNS.len(),
                header_count::<T>(),
            )
        }
        vec![
            case(AdministrativeRegionDbRecord {
                id: 1,
                code: "06".to_string(),
                name: "Montréal".to_string(),
                sortable_name: "MONTREAL".to_string(),
            }),
            case(MrcDbRecord {
                id: 1,
                name: "Les Moulins".to_string(),
                sortable_name: "MOULINS".to_string(),
                code: 64,
                category: "MRC".to_string(),
            }),
            case(MunicipalityDbRecord {
                no_sequence: 1,
                name: "Terrebonne".to_string(),
                sortable_name: "TERREBONNE".to_string(),
                last_update: Some("23-1-15".to_string()),
                code: Some("64008".to_string()),
                code_designation: None,
                code_status: None,
                code_region_administrative: Some("14".to_string()),
                parent_no_sequence: None,
                mrc_id: Some(1),
            }),
            case(ElementCodeDbRecord {
                shortname: "CO_DIRCT".to_string(),
                description: "Direction".to_string(),
                max_length: 2,
                max_length_description: 20,
            }),
            case(ElementCodeValueDbRecord {
                shortname: "CO_DIRCT".to_string(),
                value: "N".to_string(),
                active: "O".to_string(),
                start_date: "97-8-16".to_string(),
                description: "Nord".to_string(),
            }),
            case(OdonymComponentDbRecord {
                code: "RU".to_string(),
                format: "1".to_string(),
                name: Some("Rue".to_string()),
                position: None,
                prefix_alone: None,
                prefix_first: None,
                prefix_second: None,
                is_street: None,
                postal_name: None,
                language: "F".to_string(),
            }),
            case(sample_odonym(Some(3))),
            case(sample_odonym(None)),
            case(sample_address()),
            case(PostalCodeDbRecord {
                no_sequence: 1,
                postal_code: "H3A 1B2".to_string(),
                no_sequence_municipality: 2,
                no_sequence_postal: 3,
                no_sequence_odonym: 4,
                municipality_name: "Montréal".to_string(),
                municipality_sortable_name: "MONTREAL".to_string(),
                municipality_code_designation: "V".to_string(),
                odonym_name: "Pins".to_string(),
                odonym_sortable_name: "PINS".to_string(),
                odonym_component_code: None,
                odonym_code_liaison: None,
                odonym_orientation: None,
                municipality_name_postal: None,
            }),
        ]
    }

    #[test]
    fn test_bound_values_match_columns() {
        for (label, values, columns, _) in value_counts() {
            assert_eq!(values, columns, "{}", label);
        }
    }

    #[test]
    fn test_expected_headers_match_columns() {
        // The odonyms file has more columns than its expected header line lists
        for (label, _, columns, headers) in value_counts() {
            let expected = if label == OdonymDbRecord::PLURAL {
                9
            } else {
                columns
            };
            assert_eq!(headers, expected, "{}", label);
        }
    }

    #[test]
    fn test_insert_query_sql() {
        let cases: [(&[MrcDbRecord], &str); 1] = [(
            &[
                MrcDbRecord {
                    id: 1,
                    name: "A".to_string(),
                    sortable_name: "A".to_string(),
                    code: 1,
                    category: "MRC".to_string(),
                },
                MrcDbRecord {
                    id: 2,
                    name: "B".to_string(),
                    sortable_name: "B".to_string(),
                    code: 2,
                    category: "MRC".to_string(),
                },
            ],
            "INSERT INTO \"s\".\"t\" (id, name, sortable_name, code, category) VALUES ($1, $2, $3, $4, $5), ($6, $7, $8, $9, $10)",
        )];
        for (records, expected) in cases {
            assert_eq!(
                build_insert_query(records, "t", "s").unwrap().sql(),
                expected
            );
        }
    }

    #[test]
    fn test_value_expressions() {
        let cases = [
            (
                build_insert_query(&[sample_odonym(Some(3))], "t", "s")
                    .unwrap()
                    .sql()
                    .to_string(),
                "$6::date, $7, $8, $9, $10, $11, (CASE WHEN $12 = '' THEN NULL ELSE $13::integer END), $14",
            ),
            (
                build_insert_query(&[sample_address()], "t", "s")
                    .unwrap()
                    .sql()
                    .to_string(),
                "VALUES ($1, $2, $3, $4,",
            ),
        ];
        for (sql, expected) in cases {
            assert!(
                sql.contains(expected),
                "{} should contain {}",
                sql,
                expected
            );
        }
    }

    #[test]
    fn test_address_with_invalid_date_fails_to_bind() {
        let record = AddressDbRecord {
            last_update: "not a date".to_string(),
            ..sample_address()
        };
        assert!(build_insert_query(&[record], "t", "s").is_err());
    }
}
