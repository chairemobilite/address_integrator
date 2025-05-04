use anyhow::{Context, Result};
use shared::types::dgeq::OdonymComponentDbRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::cli::import_dgeq::{count_lines, create_progress_bar};

/// Process odonym components file
pub async fn process_odonym_components_file(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    println!("Processing odonym components file: {}", file_path);

    // Count lines in file for progress bar
    let total_lines =
        count_lines(file_path).context(format!("Failed to count lines in {}", file_path))?;

    // Create progress bar
    let pb = create_progress_bar(total_lines, "Odonym components");

    // Open file
    let file = File::open(file_path).context(format!("Failed to open {}", file_path))?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();

    // Check headers
    let header_line = lines.next().context("File is empty")??;

    // Expected headers for odonym components CSV
    let expected_headers = [
        "CO_GENRQ_ODONM",
        "CO_FORMT_GENRQ",
        "NM_GENRQ",
        "CO_INDIC_IMPRS_ODONM",
        "DE_COMPS_DESGN",
        "DE_COMPS_DE",
        "DE_COMPS_A",
        "CO_INDIC_VOIE",
        "NM_ABRVT_POSTL",
        "CO_LANG",
    ];

    // Check all expected headers are present
    for header in &expected_headers {
        if !header_line.contains(header) {
            return Err(anyhow::anyhow!(
                "Missing header in odonym components file: {}",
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
        let record = parse_odonym_component_line(&line).context(format!(
            "Error parsing line {}: {}",
            i + 2,
            line
        ))?;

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
                                .context("Failed to start transaction for odonym components")?,
                        );
                    }

                    // Insert batch
                    let inserted = insert_odonym_components_batch(
                        transaction.as_mut().unwrap(),
                        &batch,
                        schema,
                        table_name,
                    )
                    .await
                    .context("Failed to insert odonym components batch")?;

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
        println!("Committing transaction for odonym components...");

        // Reset session to normal mode to re-enable constraints
        let reset_query = "SET session_replication_role = 'origin'";
        sqlx::query(reset_query)
            .execute(&mut *tx)
            .await
            .context("Failed to reset session replication role")?;

        // Commit the transaction
        tx.commit()
            .await
            .context("Failed to commit transaction for odonym components")?;

        println!("Constraints re-enabled and transaction committed successfully");
    }

    // Finish progress bar
    pb.finish_with_message(format!(
        "Processed {} records, inserted {}",
        records_processed, records_inserted
    ));

    Ok((records_processed, records_inserted))
}

/// Parse a line from the odonym components CSV file
fn parse_odonym_component_line(line: &str) -> Result<OdonymComponentDbRecord> {
    let parts: Vec<&str> = line.split(';').collect();

    if parts.len() < 10 {
        return Err(anyhow::anyhow!(
            "Invalid odonym component line, expected at least 10 fields, got {}",
            parts.len()
        ));
    }

    let record = OdonymComponentDbRecord {
        code: parts[0].to_string(),
        format: parts[1].to_string(),
        name: if parts[2].is_empty() {
            None
        } else {
            Some(parts[2].to_string())
        },
        position: if parts[3].is_empty() {
            None
        } else {
            Some(parts[3].to_string())
        },
        prefix_alone: if parts[4].is_empty() {
            None
        } else {
            Some(parts[4].to_string())
        },
        prefix_first: if parts[5].is_empty() {
            None
        } else {
            Some(parts[5].to_string())
        },
        prefix_second: if parts[6].is_empty() {
            None
        } else {
            Some(parts[6].to_string())
        },
        is_street: if parts[7].is_empty() {
            None
        } else {
            Some(parts[7].to_string())
        },
        postal_name: if parts[8].is_empty() {
            None
        } else {
            Some(parts[8].to_string())
        },
        language: parts[9].to_string(),
    };

    Ok(record)
}

/// Insert a batch of odonym components
pub async fn insert_odonym_components_batch(
    transaction: &mut Transaction<'_, Postgres>,
    records: &[OdonymComponentDbRecord],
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
        .context("Failed to disable triggers on odonym components table")?;

    // Construct multi-row insert query
    let mut query = format!(
        "INSERT INTO \"{}\".\"{}\" (code_generique, format, name, position, prefix_alone, prefix_first, prefix_second, is_street, postal_name, language) VALUES ",
        schema, table_name
    );

    let mut params = Vec::new();
    let mut param_idx = 1;

    for (i, record) in records.iter().enumerate() {
        if i > 0 {
            query.push_str(", ");
        }

        query.push_str(&format!(
            "(${},${},${},${},${},${},${},${},${},${})",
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

        params.push(record.code.to_string());
        params.push(record.format.to_string());
        params.push(record.name.as_ref().map_or(String::new(), |s| s.clone()));
        params.push(
            record
                .position
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .prefix_alone
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .prefix_first
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .prefix_second
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .is_street
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(
            record
                .postal_name
                .as_ref()
                .map_or(String::new(), |s| s.clone()),
        );
        params.push(record.language.to_string());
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
            return Err(anyhow::anyhow!(
                "Failed to insert odonym components batch: {}",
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
        .context("Failed to re-enable triggers on odonym components table")?;

    Ok(result.rows_affected() as usize)
}
