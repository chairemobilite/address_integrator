use anyhow::{Context, Result};
use shared::types::dgeq::OdonymDbRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::cli::dgeq::process_date_field;
use crate::cli::import_dgeq::{count_lines, create_progress_bar};

/// Process odonyms file
pub async fn process_odonyms_file(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    println!("Processing odonyms file: {}", file_path);

    // Count lines in file for progress bar
    let total_lines =
        count_lines(file_path).context(format!("Failed to count lines in {}", file_path))?;

    // Create progress bar
    let pb = create_progress_bar(total_lines, "Odonyms");

    // Open file
    let file = File::open(file_path).context(format!("Failed to open {}", file_path))?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();

    // Check headers
    let header_line = lines.next().context("File is empty")??;

    // Expected headers for odonyms CSV
    let expected_headers = [
        "NO_SEQNC_ODONM",
        "NO_SEQNC_MUNCP",
        "NM_SPECF_ODONM",
        "NM_TRI_ODONM",
        "CO_GENRQ_ODONM",
        "DH_MAJ",
        "CO_FORMT_GENRQ",
        "CO_INDIC_OFFCL",
        "CO_TYPE_ODONM",
    ];

    // Check all expected headers are present
    for header in &expected_headers {
        if !header_line.contains(header) {
            return Err(anyhow::anyhow!(
                "Missing header in odonyms file: {}",
                header
            ));
        }
    }

    // Set up counters
    let mut records_processed = 0;
    let mut records_inserted = 0;
    let mut batch = Vec::with_capacity(batch_size);
    let mut transaction = None;

    // Process each line
    for (i, line_result) in lines.enumerate() {
        let line = line_result.context(format!("Error reading line {}", i + 2))?;
        let record =
            parse_odonym_line(&line).context(format!("Error parsing line {}: {}", i + 2, line))?;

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
                        // Set session to ignore constraints before starting transaction
                        sqlx::query("SET session_replication_role = 'replica'")
                            .execute(pool)
                            .await
                            .context(
                                "Failed to set session to replica mode (disables constraints)",
                            )?;

                        transaction = Some(
                            pool.begin()
                                .await
                                .context("Failed to start transaction for odonyms")?,
                        );
                    }

                    // Insert batch
                    let inserted = insert_odonyms_batch(
                        transaction.as_mut().unwrap(),
                        &batch,
                        schema,
                        table_name,
                    )
                    .await
                    .context("Failed to insert odonyms batch")?;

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
        println!("Committing transaction for odonyms...");

        // Reset session to normal mode to re-enable constraints
        let reset_query = "SET session_replication_role = 'origin'";
        sqlx::query(reset_query)
            .execute(&mut *tx)
            .await
            .context("Failed to reset session replication role")?;

        // Commit the transaction
        tx.commit()
            .await
            .context("Failed to commit transaction for odonyms")?;

        println!("Constraints re-enabled and transaction committed successfully");
    }

    // Finish progress bar
    pb.finish_with_message(format!(
        "Processed {} records, inserted {}",
        records_processed, records_inserted
    ));

    Ok((records_processed, records_inserted))
}

/// Parse a line from the odonyms CSV file
fn parse_odonym_line(line: &str) -> Result<OdonymDbRecord> {
    let parts: Vec<&str> = line.split(';').collect();

    if parts.len() < 9 {
        return Err(anyhow::anyhow!(
            "Invalid odonym line, expected at least 9 fields, got {}",
            parts.len()
        ));
    }

    // Parse integer values
    let no_sequence = parts[0]
        .parse::<i32>()
        .context(format!("Failed to parse no_sequence: {}", parts[0]))?;

    let no_sequence_municipality = parts[1].parse::<i32>().context(format!(
        "Failed to parse no_sequence_municipality: {}",
        parts[1]
    ))?;

    // Parse date
    let last_update = if parts[5].is_empty() {
        None
    } else {
        Some(parts[5].to_string())
    };

    // Parse optional integer
    let official_no_sequence = if parts.len() > 11 && !parts[11].is_empty() {
        Some(parts[11].parse::<i32>().context(format!(
            "Failed to parse official_no_sequence: {}",
            parts[11]
        ))?)
    } else {
        None
    };

    let record = OdonymDbRecord {
        no_sequence,
        no_sequence_municipality,
        name: parts[2].to_string(),
        sortable_name: parts[3].to_string(),
        component_code: if parts[4].is_empty() {
            None
        } else {
            Some(parts[4].to_string())
        },
        last_update,
        component_format: if parts.len() > 6 && !parts[6].is_empty() {
            Some(parts[6].to_string())
        } else {
            None
        },
        is_officialized: if parts.len() > 7 && !parts[7].is_empty() {
            Some(parts[7].to_string())
        } else {
            None
        },
        type_odonym: if parts.len() > 8 && !parts[8].is_empty() {
            Some(parts[8].to_string())
        } else {
            None
        },
        code_liaison: if parts.len() > 9 && !parts[9].is_empty() {
            Some(parts[9].to_string())
        } else {
            None
        },
        orientation: if parts.len() > 10 && !parts[10].is_empty() {
            Some(parts[10].to_string())
        } else {
            None
        },
        official_no_sequence,
        full_name_indexing: if parts.len() > 12 {
            parts[12].to_string()
        } else {
            String::new()
        },
        full_name_normal: if parts.len() > 13 && !parts[13].is_empty() {
            Some(parts[13].to_string())
        } else {
            None
        },
        full_name_postal_abbreviated: if parts.len() > 14 && !parts[14].is_empty() {
            Some(parts[14].to_string())
        } else {
            None
        },
    };

    Ok(record)
}

/// Insert a batch of odonyms
pub async fn insert_odonyms_batch(
    transaction: &mut Transaction<'_, Postgres>,
    records: &[OdonymDbRecord],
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
        .context("Failed to disable triggers on odonyms table")?;

    // Construct multi-row insert query
    let mut query = format!(
        "INSERT INTO \"{}\".\"{}\" (no_sequence, no_sequence_municipality, name, sortable_name, component_code, last_update, component_format, is_officialized, type_odonym, code_liaison, orientation, official_no_sequence, full_name_indexing, full_name_normal, full_name_postal_abbreviated) VALUES ",
        schema, table_name
    );

    let mut params = Vec::new();
    let mut param_idx = 1;

    for (i, record) in records.iter().enumerate() {
        if i > 0 {
            query.push_str(", ");
        }

        query.push_str(&format!(
            "(${}::integer,${}::integer,${},${},${},${}::date,${},${},${},${},${},(CASE WHEN ${} = '' THEN NULL ELSE ${}::integer END),${},${},${})",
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
            param_idx + 11,  // Check if empty string
            param_idx + 11,  // Cast to integer if not empty
            param_idx + 12,
            param_idx + 13,
            param_idx + 14
        ));

        param_idx += 15;

        // Format the date field
        let formatted_last_update = process_date_field(&record.last_update);

        params.push(record.no_sequence.to_string());
        params.push(record.no_sequence_municipality.to_string());
        params.push(record.name.to_string());
        params.push(record.sortable_name.to_string());
        params.push(record.component_code.clone().unwrap_or_default());
        params.push(formatted_last_update.unwrap_or_default());
        params.push(record.component_format.clone().unwrap_or_default());
        params.push(record.is_officialized.clone().unwrap_or_default());
        params.push(record.type_odonym.clone().unwrap_or_default());
        params.push(record.code_liaison.clone().unwrap_or_default());
        params.push(record.orientation.clone().unwrap_or_default());

        // Pass empty string for None values, the CASE WHEN in the SQL will handle it
        params.push(
            record
                .official_no_sequence
                .map(|n| n.to_string())
                .unwrap_or_default(),
        );

        params.push(record.full_name_indexing.to_string());
        params.push(record.full_name_normal.clone().unwrap_or_default());
        params.push(
            record
                .full_name_postal_abbreviated
                .clone()
                .unwrap_or_default(),
        );
    }

    // Prepare and execute query
    let mut query_builder = sqlx::query(&query);

    // Add parameters
    for param in params {
        query_builder = query_builder.bind(param);
    }

    // Execute query with better error handling
    let result = match query_builder.execute(&mut **transaction).await {
        Ok(result) => result,
        Err(e) => {
            println!("SQL Error: {}", e);
            println!("Table schema: {}.{}", schema, table_name);
            return Err(anyhow::anyhow!("Failed to insert odonyms batch: {}", e));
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
        .context("Failed to re-enable triggers on odonyms table")?;

    Ok(result.rows_affected() as usize)
}
