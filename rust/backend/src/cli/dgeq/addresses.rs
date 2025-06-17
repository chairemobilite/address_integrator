use anyhow::{Context, Result};
use chrono::NaiveDate;
use shared::types::dgeq::AddressDbRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::cli::import_dgeq::{count_lines, create_progress_bar};

/// Process addresses file
pub async fn process_addresses_file(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    println!("Processing addresses file: {}", file_path);

    // Count lines in file for progress bar
    let total_lines =
        count_lines(file_path).context(format!("Failed to count lines in {}", file_path))?;

    // Create progress bar
    let pb = create_progress_bar(total_lines, "Addresses");

    // Check headers first
    let file = File::open(file_path).context(format!("Failed to open {}", file_path))?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();
    let header_line = lines.next().context("File is empty")??;

    // Expected headers for addresses CSV
    let expected_header_columns = [
        "NO_SEQNC_NO_CIVQ",
        "NO_SEQNC_ODONM",
        "DH_MAJ",
        "CO_POSTL",
        "NO_CIVQ",
        "NO_CIVQ_SUFFX",
        "NO_APPRT",
        "NO_APPRT_SUFFX",
        "CO_CATGR_ADRS",
        "CO_INDIC_ADRS_VALD",
    ];

    // Check all expected headers are present
    for header_column in &expected_header_columns {
        if !header_line.contains(header_column) {
            println!(
                "WARNING: Missing header in addresses file: {}",
                header_column
            );
        }
    }

    // Create CSV reader
    let mut csv_reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .flexible(true)
        .trim(csv::Trim::All)
        .has_headers(true)
        .from_path(file_path)
        .context("Failed to create CSV reader")?;

    // Set up counters
    let mut records_processed = 0;
    let mut records_inserted = 0;
    let mut batch = Vec::with_capacity(batch_size);
    let mut transaction: Option<Transaction<'_, Postgres>> = None;

    // Process each CSV record directly to AddressDbRecord
    for (i, result) in csv_reader.deserialize::<AddressDbRecord>().enumerate() {
        let record = result.context(format!("Error reading CSV record at line {}", i + 2))?;

        // Update progress
        records_processed += 1;
        pb.set_position(records_processed as u64);

        // Add to batch
        batch.push(record);

        // Process batch if it's full or if this is the last record
        if batch.len() >= batch_size || i == total_lines as usize - 2 {
            // Update progress message
            pb.set_message(format!("Batch size: {}", batch.len()));

            // Insert batch if not dry run
            if !dry_run {
                if let Some(pool) = pool {
                    // Get or start a transaction
                    if transaction.is_none() {
                        transaction = Some(
                            pool.begin()
                                .await
                                .context("Failed to start transaction for addresses")?,
                        );
                    }

                    // Insert batch
                    let inserted = insert_addresses_batch(
                        transaction.as_mut().unwrap(),
                        &batch,
                        schema,
                        table_name,
                    )
                    .await
                    .context("Failed to insert addresses batch")?;

                    // Update inserted count
                    records_inserted += inserted;
                }
            } else {
                // In dry run mode, just count all records as inserted
                records_inserted += batch.len();
            }

            // Clear batch
            batch.clear();
        }
    }

    // Commit transaction if exists
    if let Some(mut tx) = transaction {
        // Print commit message
        println!("Committing transaction for addresses...");

        // Reset session to normal mode to re-enable constraints
        let reset_query = "SET session_replication_role = 'origin'";
        sqlx::query(reset_query)
            .execute(&mut *tx)
            .await
            .context("Failed to reset session replication role")?;

        // Commit the transaction
        tx.commit()
            .await
            .context("Failed to commit transaction for addresses")?;

        println!("Constraints re-enabled and transaction committed successfully");
    }

    // Finish progress bar
    pb.finish_with_message(format!(
        "Processed {} records, inserted {}",
        records_processed, records_inserted
    ));

    Ok((records_processed, records_inserted))
}

/// Insert a batch of addresses
pub async fn insert_addresses_batch(
    transaction: &mut Transaction<'_, Postgres>,
    records: &[AddressDbRecord],
    schema: &str,
    table_name: &str,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Disable triggers temporarily to bypass foreign key constraints
    let disable_triggers_query = format!(
        "ALTER TABLE \"{}\".\"{}\" DISABLE TRIGGER ALL",
        schema, table_name
    );

    sqlx::query(&disable_triggers_query)
        .execute(&mut **transaction)
        .await
        .context("Failed to disable triggers on addresses table")?;

    // Construct multi-row insert query
    let query = format!(
        "INSERT INTO \"{}\".\"{}\" (no_sequence, no_sequence_odonym, last_update, postal_code, civic_number, civic_number_suffix, unit_number, unit_number_suffix, address_category, address_validity) VALUES ",
        schema, table_name
    );

    let mut query_builder = sqlx::QueryBuilder::new(&query);
    let mut first = true;

    for record in records.iter() {
        if !first {
            query_builder.push(", ");
        }
        first = false;

        // Parse the date string into a NaiveDate
        // The date might include time component, so extract just the date part
        let date = if record.last_update.contains(' ') {
            // Split on space and take the date part only
            let date_part = record
                .last_update
                .split(' ')
                .next()
                .unwrap_or(&record.last_update);
            NaiveDate::parse_from_str(date_part, "%Y-%m-%d").context(format!(
                "Failed to parse date part from: {}",
                record.last_update
            ))?
        } else {
            NaiveDate::parse_from_str(&record.last_update, "%Y-%m-%d")
                .context(format!("Failed to parse date: {}", record.last_update))?
        };

        query_builder.push("(");
        query_builder.push_bind(record.no_sequence);
        query_builder.push(", ");
        query_builder.push_bind(record.no_sequence_odonym);
        query_builder.push(", ");
        query_builder.push_bind(date);
        query_builder.push(", ");
        query_builder.push_bind(&record.postal_code);
        query_builder.push(", ");
        query_builder.push_bind(&record.civic_number);
        query_builder.push(", ");
        query_builder.push_bind(&record.civic_number_suffix);
        query_builder.push(", ");
        query_builder.push_bind(&record.unit_number);
        query_builder.push(", ");
        query_builder.push_bind(&record.unit_number_suffix);
        query_builder.push(", ");
        query_builder.push_bind(&record.address_category);
        query_builder.push(", ");
        query_builder.push_bind(&record.address_validity);
        query_builder.push(")");
    }

    // Execute query
    let result = match query_builder.build().execute(&mut **transaction).await {
        Ok(result) => result,
        Err(e) => {
            println!("SQL Error: {}", e);
            println!("Table schema: {}.{}", schema, table_name);
            return Err(anyhow::anyhow!("Failed to insert addresses batch: {}", e));
        }
    };

    // Re-enable triggers
    let enable_triggers_query = format!(
        "ALTER TABLE \"{}\".\"{}\" ENABLE TRIGGER ALL",
        schema, table_name
    );

    sqlx::query(&enable_triggers_query)
        .execute(&mut **transaction)
        .await
        .context("Failed to re-enable triggers on addresses table")?;

    Ok(result.rows_affected() as usize)
}
