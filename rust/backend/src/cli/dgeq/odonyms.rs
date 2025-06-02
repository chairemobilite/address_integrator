use anyhow::{Context, Result};
use shared::types::dgeq::OdonymDbRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::time::Instant;

use crate::cli::dgeq::process_date_field;
use crate::cli::import_dgeq::{count_lines, create_progress_bar, format_time};

/// Process odonyms file
pub async fn process_odonyms_file(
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
    let progress_bar = create_progress_bar(total_lines, "Odonyms");

    // Print header info to diagnose any issues
    println!("Opening odonyms file: {}", file_path);

    // Read the first line to check headers
    let file = File::open(file_path).context("Failed to open file")?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();
    if let Some(header_line) = lines.next() {
        let header = header_line.context("Failed to read header line")?;
        println!("CSV Headers: {}", header);

        // Check if headers match expected format
        let expected_headers = "NO_SEQNC_ODONM;NO_SEQNC_MUNCP;NM_SPECF_ODONM;NM_TRI_ODONM;CO_GENRQ_ODONM;DH_MAJ;CO_FORMT_GENRQ;CO_INDIC_OFFCL;CO_TYPE_ODONM";
        if header.trim() != expected_headers {
            println!("Warning: CSV headers don't match expected format");
            println!("Expected: {}", expected_headers);
            println!("Actual:   {}", header.trim());
        }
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
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            // Set session to ignore constraints before starting transaction
            sqlx::query("SET session_replication_role = 'replica'")
                .execute(p)
                .await
                .context("Failed to set session to replica mode (disables constraints)")?;

            // Start transaction normally
            let tx = p.begin().await.context("Failed to start transaction")?;
            Some(tx)
        } else {
            None
        }
    } else {
        None
    };

    let mut records: Vec<OdonymDbRecord> = Vec::with_capacity(batch_size);

    // Process the CSV file row by row
    for (_row_index, result) in reader.deserialize::<OdonymDbRecord>().enumerate() {
        match result {
            Ok(record) => {
                records.push(record);
                total_processed += 1;
            }
            Err(e) => {
                // Attempt to get the raw record to provide better diagnostics
                let position = reader.position();
                let line_number = position.line();

                // Print more detailed error info
                let error_context = format!(
                    "Failed to deserialize CSV record at line {}: {}",
                    line_number, e
                );
                return Err(anyhow::anyhow!(error_context));
            }
        }

        progress_bar.inc(1);

        // Insert batch when it reaches the batch size
        if records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    total_inserted +=
                        insert_odonyms_batch(&mut records, table_name, schema, tx).await?;
                }
            }
            records.clear();
        }
    }

    // Insert any remaining records
    if !records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            total_inserted += insert_odonyms_batch(&mut records, table_name, schema, tx).await?;
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        if !dry_run {
            println!("Committing transaction for odonyms...");
        }

        tx.commit().await.context("Failed to commit transaction")?;

        // Reset constraints if needed
        if !dry_run && pool.is_some() {
            if let Some(p) = pool {
                // First verify the transaction was committed successfully
                println!("Validating all data was successfully committed...");
                let count: i64 = sqlx::query_scalar(&format!(
                    "SELECT COUNT(*) FROM \"{}\".\"{}\"",
                    schema, table_name
                ))
                .fetch_one(p)
                .await
                .context("Failed to count odonyms")?;
                println!("Successfully committed {} odonym records", count);

                // Reset session to normal mode to restore constraints
                sqlx::query("SET session_replication_role = 'origin'")
                    .execute(p)
                    .await
                    .context(
                        "Failed to reset session to normal mode (which enables constraints)",
                    )?;
                println!("Constraints re-enabled after successful import.");
            }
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

/// Insert a batch of odonyms
pub async fn insert_odonyms_batch(
    records: &mut Vec<OdonymDbRecord>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Temporarily disable constraints on this table
    let disable_trigger_query = format!(
        "ALTER TABLE \"{}\".\"{}\" DISABLE TRIGGER ALL",
        schema, table_name
    );
    sqlx::query(&disable_trigger_query)
        .execute(&mut **transaction)
        .await
        .context("Failed to disable triggers on odonyms table")?;

    // Create a multi-row insert query
    let mut query_builder = format!("INSERT INTO \"{}\".\"{}\"", schema, table_name);
    query_builder.push_str(" (no_sequence, no_sequence_municipality, name, sortable_name, component_code, last_update, component_format, is_officialized, type_odonym, code_liaison, orientation, official_no_sequence, full_name_indexing, full_name_normal, full_name_postal_abbreviated) VALUES ");

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..records.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}::date, ${}, ${}, ${}, ${}, ${}, (CASE WHEN ${} = '' THEN NULL ELSE ${}::integer END), ${}, ${}, ${})",
            param_index,     // no_sequence
            param_index + 1, // no_sequence_municipality
            param_index + 2, // name
            param_index + 3, // sortable_name
            param_index + 4, // component_code
            param_index + 5, // last_update
            param_index + 6, // component_format
            param_index + 7, // is_officialized
            param_index + 8, // type_odonym
            param_index + 9, // code_liaison
            param_index + 10, // orientation
            param_index + 11, // Check if empty string for official_no_sequence
            param_index + 11, // Cast to integer if not empty
            param_index + 12, // full_name_indexing
            param_index + 13, // full_name_normal
            param_index + 14, // full_name_postal_abbreviated
        );
        value_placeholders.push(placeholders);
        param_index += 15;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for record in records.iter() {
        // Format the date field
        let formatted_last_update = process_date_field(&record.last_update);

        query = query
            .bind(record.no_sequence)
            .bind(record.no_sequence_municipality)
            .bind(&record.name)
            .bind(&record.sortable_name)
            .bind(&record.component_code)
            .bind(formatted_last_update)
            .bind(&record.component_format)
            .bind(&record.is_officialized)
            .bind(&record.type_odonym)
            .bind(&record.code_liaison)
            .bind(&record.orientation)
            // Pass empty string for None values, the CASE WHEN in the SQL will handle it
            .bind(
                record
                    .official_no_sequence
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            )
            .bind(&record.full_name_indexing)
            .bind(&record.full_name_normal)
            .bind(&record.full_name_postal_abbreviated);
    }

    // Execute the query
    let result = query
        .execute(&mut **transaction)
        .await
        .context("Failed to insert odonyms batch")?;
    let inserted = result.rows_affected() as usize;

    // Re-enable constraints
    let enable_trigger_query = format!(
        "ALTER TABLE \"{}\".\"{}\" ENABLE TRIGGER ALL",
        schema, table_name
    );
    sqlx::query(&enable_trigger_query)
        .execute(&mut **transaction)
        .await
        .context("Failed to re-enable triggers on odonyms table")?;

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}
