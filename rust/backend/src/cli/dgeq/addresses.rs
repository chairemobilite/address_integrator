use anyhow::{Context, Result};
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

    // Open file
    let file = File::open(file_path).context(format!("Failed to open {}", file_path))?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();

    // Check headers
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

    // Set up counters
    let mut records_processed = 0;
    let mut records_inserted = 0;
    let mut batch = Vec::with_capacity(batch_size);
    let mut transaction: Option<Transaction<'_, Postgres>> = None;

    // Process each line
    for (i, line_result) in lines.enumerate() {
        let line = line_result.context(format!("Error reading line {}", i + 2))?;
        let record =
            parse_address_line(&line).context(format!("Error parsing line {}: {}", i + 2, line))?;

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

/// Parse a line from the addresses CSV file
fn parse_address_line(line: &str) -> Result<AddressDbRecord> {
    let parts: Vec<&str> = line.split(';').collect();

    // The data appears to have 10 fields, not 14
    if parts.len() < 10 {
        return Err(anyhow::anyhow!(
            "Invalid address line, expected at least 10 fields, got {}",
            parts.len()
        ));
    }

    // Parse integer values with error reporting
    let no_sequence = match parts[0].parse::<i32>() {
        Ok(val) => val,
        Err(e) => {
            println!("Error parsing no_sequence '{}': {}", parts[0], e);
            return Err(anyhow::anyhow!("Failed to parse no_sequence: {}", parts[0]));
        }
    };

    let no_sequence_odonym = match parts[1].parse::<i32>() {
        Ok(val) => val,
        Err(e) => {
            println!("Error parsing no_sequence_odonym '{}': {}", parts[1], e);
            return Err(anyhow::anyhow!(
                "Failed to parse no_sequence_odonym: {}",
                parts[1]
            ));
        }
    };

    // Format date with our utility function
    let last_update = parts[2].to_string();
    let formatted_last_update =
        crate::cli::dgeq::format_dgeq_date(&last_update).unwrap_or(last_update);

    Ok(AddressDbRecord {
        no_sequence,
        no_sequence_odonym,
        last_update: formatted_last_update,
        postal_code: if parts[3].is_empty() {
            None
        } else {
            Some(parts[3].to_string())
        },
        civic_number: parts[4].to_string(),
        civic_number_suffix: if parts.len() > 5 && !parts[5].is_empty() {
            Some(parts[5].to_string())
        } else {
            None
        },
        unit_number: if parts.len() > 6 && !parts[6].is_empty() {
            Some(parts[6].to_string())
        } else {
            None
        },
        unit_number_suffix: if parts.len() > 7 && !parts[7].is_empty() {
            Some(parts[7].to_string())
        } else {
            None
        },
        address_category: if parts.len() > 8 && !parts[8].is_empty() {
            Some(parts[8].to_string())
        } else {
            None
        },
        address_validity: if parts.len() > 9 && !parts[9].is_empty() {
            Some(parts[9].to_string())
        } else {
            None
        },
    })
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
    let mut query = format!(
        "INSERT INTO \"{}\".\"{}\" (no_sequence, no_sequence_odonym, last_update, postal_code, civic_number, civic_number_suffix, unit_number, unit_number_suffix, address_category, address_validity) VALUES ",
        schema, table_name
    );

    let mut params = Vec::new();
    let mut param_idx = 1;

    for (i, record) in records.iter().enumerate() {
        if i > 0 {
            query.push_str(", ");
        }

        query.push_str(&format!(
            "(${}::integer,${}::integer,${}::date,${},${},${},${},${},${},${})",
            param_idx,
            param_idx + 1,
            param_idx + 2,
            param_idx + 3,
            param_idx + 4,
            param_idx + 5,
            param_idx + 6,
            param_idx + 7,
            param_idx + 8,
            param_idx + 9
        ));

        param_idx += 10;

        params.push(record.no_sequence.to_string());
        params.push(record.no_sequence_odonym.to_string());
        params.push(record.last_update.to_string());
        params.push(
            record
                .postal_code
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(record.civic_number.to_string());
        params.push(
            record
                .civic_number_suffix
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .unit_number
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .unit_number_suffix
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .address_category
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .address_validity
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
    }

    // Prepare and execute query
    let mut query_builder = sqlx::query(&query);

    // Add parameters
    for param in params {
        query_builder = query_builder.bind(param);
    }

    // Execute query
    let result = match query_builder.execute(&mut **transaction).await {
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
