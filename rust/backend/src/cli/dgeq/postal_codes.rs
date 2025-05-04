use crate::cli::import_dgeq::{count_lines, create_progress_bar};
use anyhow::{Context, Result};
use shared::types::dgeq::PostalCodeDbRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};

/// Process postal codes file
pub async fn process_postal_codes_file(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    println!("Processing postal codes file: {}", file_path);

    // Count lines in file for progress bar
    let total_lines =
        count_lines(file_path).context(format!("Failed to count lines in {}", file_path))?;

    println!("File contains {} lines", total_lines);

    // Create progress bar
    let pb = create_progress_bar(total_lines, "Postal codes");

    // Open file
    let file = File::open(file_path).context(format!("Failed to open {}", file_path))?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();

    // Check headers
    let header_line = lines.next().context("File is empty")??;

    // Expected headers for postal codes CSV
    let expected_headers = [
        "NO_SEQNC_CODE_POSTL",
        "CO_POSTL",
        "NO_SEQNC_MUNCP",
        "NO_SEQNC_POSTL",
        "NO_SEQNC_ODONM",
        "NM_MUNCP",
        "NM_TRI_MUNCP",
        "CO_DESGN_MUNCP",
        "NM_SPECF_ODONM",
        "NM_TRI_ODONM",
        "CO_GENRQ_ODONM",
        "CO_PARTC_LIASN",
        "CO_DIRCT",
        "NM_MUNCP_POSTE_CAND",
    ];

    // Check all expected headers are present
    for header in &expected_headers {
        if !header_line.contains(header) {
            println!("WARNING: Expected header '{}' not found in file", header);
        }
    }

    // Set up counters
    let mut records_processed = 0;
    let mut records_inserted = 0;
    let mut batch = Vec::with_capacity(batch_size);
    let mut transaction = None;

    // Process each line
    for (i, line_result) in lines.enumerate() {
        let line_number = i + 2; // +2 because first line is header and lines are 1-indexed
        let line = match line_result {
            Ok(line) => line,
            Err(e) => {
                println!("Error reading line {}: {}", line_number, e);
                return Err(anyhow::anyhow!("Error reading line {}: {}", line_number, e));
            }
        };

        // Try to parse the line
        let record = match parse_postal_code_line(&line) {
            Ok(record) => record,
            Err(e) => {
                println!("Error on line {}: {}", line_number, line);
                println!("Error details: {}", e);
                println!("Detailed inspection of line {}:", line_number);
                let parts: Vec<&str> = line.split(';').collect();
                println!("Line has {} parts:", parts.len());
                for (i, part) in parts.iter().enumerate() {
                    println!("  Part {}: '{}'", i, part);
                }
                return Err(anyhow::anyhow!("Error parsing line {}: {}", line_number, e));
            }
        };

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
                                .context("Failed to start transaction for postal codes")?,
                        );
                    }

                    // Insert batch
                    let inserted = match insert_postal_codes_batch(
                        transaction.as_mut().unwrap(),
                        &batch,
                        schema,
                        table_name,
                    )
                    .await
                    {
                        Ok(count) => count,
                        Err(e) => {
                            println!("Error during batch insert: {}", e);
                            println!("First record in batch: {:?}", batch.first());
                            return Err(anyhow::anyhow!(
                                "Failed to insert postal codes batch: {}",
                                e
                            ));
                        }
                    };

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
        println!("Committing transaction for postal codes...");

        // Reset session to normal mode to re-enable constraints
        let reset_query = "SET session_replication_role = 'origin'";
        sqlx::query(reset_query)
            .execute(&mut *tx)
            .await
            .context("Failed to reset session replication role")?;

        // Commit the transaction
        tx.commit()
            .await
            .context("Failed to commit transaction for postal codes")?;

        println!("Constraints re-enabled and transaction committed successfully");
    }

    // Finish progress bar
    pb.finish_with_message(format!(
        "Processed {} records, inserted {}",
        records_processed, records_inserted
    ));

    Ok((records_processed, records_inserted))
}

/// Parse a line from the postal codes CSV file
fn parse_postal_code_line(line: &str) -> Result<PostalCodeDbRecord> {
    let parts: Vec<&str> = line.split(';').collect();

    if parts.len() < 14 {
        return Err(anyhow::anyhow!(
            "Invalid postal code line, expected at least 14 fields, got {}",
            parts.len()
        ));
    }

    // Parse integer values with detailed error messages
    let no_sequence = match parts[0].parse::<i32>() {
        Ok(value) => value,
        Err(e) => {
            println!("ERROR: Failed to parse no_sequence '{}': {}", parts[0], e);
            return Err(anyhow::anyhow!("Failed to parse no_sequence: {}", parts[0]));
        }
    };

    let no_sequence_municipality = match parts[2].parse::<i32>() {
        Ok(value) => value,
        Err(e) => {
            println!(
                "ERROR: Failed to parse no_sequence_municipality '{}': {}",
                parts[2], e
            );
            return Err(anyhow::anyhow!(
                "Failed to parse no_sequence_municipality: {}",
                parts[2]
            ));
        }
    };

    let no_sequence_postal = match parts[3].parse::<i32>() {
        Ok(value) => value,
        Err(e) => {
            println!(
                "ERROR: Failed to parse no_sequence_postal '{}': {}",
                parts[3], e
            );
            return Err(anyhow::anyhow!(
                "Failed to parse no_sequence_postal: {}",
                parts[3]
            ));
        }
    };

    let no_sequence_odonym = match parts[4].parse::<i32>() {
        Ok(value) => value,
        Err(e) => {
            println!(
                "ERROR: Failed to parse no_sequence_odonym '{}': {}",
                parts[4], e
            );
            return Err(anyhow::anyhow!(
                "Failed to parse no_sequence_odonym: {}",
                parts[4]
            ));
        }
    };

    Ok(PostalCodeDbRecord {
        no_sequence,
        postal_code: parts[1].to_string(),
        no_sequence_municipality,
        no_sequence_postal,
        no_sequence_odonym,
        municipality_name: parts[5].to_string(),
        municipality_sortable_name: parts[6].to_string(),
        municipality_code_designation: parts[7].to_string(),
        odonym_name: parts[8].to_string(),
        odonym_sortable_name: parts[9].to_string(),
        odonym_component_code: if parts.len() > 10 && !parts[10].is_empty() {
            Some(parts[10].to_string())
        } else {
            None
        },
        odonym_code_liaison: if parts.len() > 11 && !parts[11].is_empty() {
            Some(parts[11].to_string())
        } else {
            None
        },
        odonym_orientation: if parts.len() > 12 && !parts[12].is_empty() {
            Some(parts[12].to_string())
        } else {
            None
        },
        municipality_name_postal: if parts.len() > 13 && !parts[13].is_empty() {
            Some(parts[13].to_string())
        } else {
            None
        },
    })
}

/// Insert a batch of postal codes
pub async fn insert_postal_codes_batch(
    transaction: &mut Transaction<'_, Postgres>,
    records: &[PostalCodeDbRecord],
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
        .context("Failed to disable triggers on postal codes table")?;

    // Construct multi-row insert query
    let mut query = format!(
        "INSERT INTO \"{}\".\"{}\" (no_sequence, postal_code, no_sequence_municipality, no_sequence_postal, no_sequence_odonym, municipality_name, municipality_sortable_name, municipality_code_designation, odonym_name, odonym_sortable_name, odonym_component_code, odonym_code_liaison, odonym_orientation, municipality_name_postal) VALUES ",
        schema, table_name
    );

    let mut params = Vec::new();
    let mut param_idx = 1;

    for (i, record) in records.iter().enumerate() {
        if i > 0 {
            query.push_str(", ");
        }

        query.push_str(&format!(
            "(${}::integer,${},${}::integer,${}::integer,${}::integer,${},${},${},${},${},${},${},${},${})",
            param_idx,
            param_idx + 1,
            param_idx + 2,
            param_idx + 3,
            param_idx + 4,
            param_idx + 5,
            param_idx + 6,
            param_idx + 7,
            param_idx + 8,
            param_idx + 9,
            param_idx + 10,
            param_idx + 11,
            param_idx + 12,
            param_idx + 13
        ));

        param_idx += 14;

        params.push(record.no_sequence.to_string());
        params.push(record.postal_code.to_string());
        params.push(record.no_sequence_municipality.to_string());
        params.push(record.no_sequence_postal.to_string());
        params.push(record.no_sequence_odonym.to_string());
        params.push(record.municipality_name.to_string());
        params.push(record.municipality_sortable_name.to_string());
        params.push(record.municipality_code_designation.to_string());
        params.push(record.odonym_name.to_string());
        params.push(record.odonym_sortable_name.to_string());
        params.push(
            record
                .odonym_component_code
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .odonym_code_liaison
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .odonym_orientation
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .municipality_name_postal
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
            println!("SQL ERROR: {}", e);
            println!("Table name: {}.{}", schema, table_name);
            return Err(anyhow::anyhow!(
                "Failed to insert postal codes batch: {}",
                e
            ));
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
        .context("Failed to re-enable triggers on postal codes table")?;

    Ok(result.rows_affected() as usize)
}
