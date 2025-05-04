use anyhow::{Context, Result};
use shared::types::dgeq::ElementCodeDbRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::cli::import_dgeq::{count_lines, create_progress_bar};

/// Process element codes file
pub async fn process_element_codes_file(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    println!("Processing element codes file: {}", file_path);

    // Count lines in file for progress bar
    let total_lines =
        count_lines(file_path).context(format!("Failed to count lines in {}", file_path))?;

    // Create progress bar
    let pb = create_progress_bar(total_lines, "Element codes");

    // Open file
    let file = File::open(file_path).context(format!("Failed to open {}", file_path))?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();

    // Check headers
    let header_line = lines.next().context("File is empty")??;

    // Expected headers for element codes CSV
    let expected_headers = [
        "NM_ORGAN_ELEMN_CODE",
        "DE_ELEMN_CODE",
        "LG_MAXMM_ELEMN_CODE",
        "LG_MAXMM_DESCR",
    ];

    // Check all expected headers are present
    for header in &expected_headers {
        if !header_line.contains(header) {
            return Err(anyhow::anyhow!(
                "Missing header in element codes file: {}",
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
        let record = parse_element_code_line(&line).context(format!(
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
                                .context("Failed to start transaction for element codes")?,
                        );
                    }

                    // Insert batch
                    let inserted = insert_element_codes_batch(
                        transaction.as_mut().unwrap(),
                        &batch,
                        schema,
                        table_name,
                    )
                    .await
                    .context("Failed to insert element codes batch")?;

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
        println!("Committing transaction for element codes...");

        // Reset session to normal mode to re-enable constraints
        let reset_query = "SET session_replication_role = 'origin'";
        sqlx::query(reset_query)
            .execute(&mut *tx)
            .await
            .context("Failed to reset session replication role")?;

        // Commit the transaction
        tx.commit()
            .await
            .context("Failed to commit transaction for element codes")?;

        println!("Constraints re-enabled and transaction committed successfully");
    }

    // Finish progress bar
    pb.finish_with_message(format!(
        "Processed {} records, inserted {}",
        records_processed, records_inserted
    ));

    Ok((records_processed, records_inserted))
}

/// Parse a line from the element codes CSV file
fn parse_element_code_line(line: &str) -> Result<ElementCodeDbRecord> {
    let parts: Vec<&str> = line.split(';').collect();
    if parts.len() < 4 {
        return Err(anyhow::anyhow!(
            "Invalid element code line, expected at least 4 fields, got {}",
            parts.len()
        ));
    }

    Ok(ElementCodeDbRecord {
        shortname: parts[0].to_string(),
        description: parts[1].to_string(),
        max_length: parts[2].parse()?,
        max_length_description: parts[3].parse()?,
    })
}

/// Insert a batch of element codes
pub async fn insert_element_codes_batch(
    transaction: &mut Transaction<'_, Postgres>,
    records: &[ElementCodeDbRecord],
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
        .context("Failed to disable triggers on element codes table")?;

    // Construct multi-row insert query
    let mut query = format!(
        "INSERT INTO \"{}\".\"{}\" (shortname, description, max_length, max_length_description) VALUES ",
        schema, table_name
    );

    // Build placeholders for values
    let mut value_placeholders = Vec::new();
    let mut param_idx = 1;
    let mut params = Vec::new();

    for record in records.iter() {
        let placeholder = format!(
            "(${},${},${}::integer,${}::integer)",
            param_idx,
            param_idx + 1,
            param_idx + 2,
            param_idx + 3,
        );
        value_placeholders.push(placeholder);
        param_idx += 4;

        params.push(record.shortname.to_string());
        params.push(record.description.to_string());
        params.push(record.max_length.to_string());
        params.push(record.max_length_description.to_string());
    }

    // Join placeholders with commas
    query.push_str(&value_placeholders.join(", "));

    // DEBUG: Print the query
    println!("Query: {}", query);
    println!("Parameter count: {}", params.len());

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
            println!("Query was: {}", query);
            return Err(anyhow::anyhow!(
                "Failed to insert element codes batch: {}",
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
        .context("Failed to re-enable triggers on element codes table")?;

    Ok(result.rows_affected() as usize)
}
