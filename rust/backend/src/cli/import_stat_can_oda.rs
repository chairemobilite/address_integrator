use crate::db::stat_can_oda::connection::get_pool;
use crate::mappers::stat_can_oda_mapper::csv_to_db_as_text;
use anyhow::{Context, Result};
use chrono;
use colored::Colorize;
use csv::ReaderBuilder;
use indicatif::{ProgressBar, ProgressStyle};
use shared::types::stat_can_oda::{DbStatCanOdaRecordGeogAsText, StatCanOdaCsvRecord};
use sqlx::{Pool, Postgres, Transaction};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

pub struct ImportStatCanOdaOptions {
    pub file: String,
    pub batch_size: usize,
    pub table: String,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
}

/// Main import function, performs the full import process
pub async fn import_stat_can_oda(options: ImportStatCanOdaOptions) -> Result<()> {
    let file_path = &options.file;
    let batch_size = options.batch_size;

    // Use provided table name or get the default from env config
    let mut table_name = options.table;
    let dry_run = options.dry_run;
    let truncate = options.truncate;
    let skip_db = options.skip_db;

    // Validate file exists
    let path = Path::new(file_path);

    // Print full table path information
    println!("Using table: {}", table_name);

    // Check if table_name already includes schema
    if !table_name.contains('.') {
        println!("WARNING: Table name does not include schema. You may need to use fully qualified name.");
        println!("Current table reference: {}", table_name);
        println!("Suggesting: \"2024\".\"{}\"", table_name);
        println!("Attempting to prepend schema '2024' to table name");
        table_name = format!("\"2024\".\"{}\"", table_name);
        println!("Using fully qualified table name: {}", table_name);
    }

    // Get database connection info even if we don't have a file, just to verify the settings
    if !skip_db {
        println!("Establishing database connection...");
        println!("Database connection parameters loaded");
    } else {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    if !path.exists() {
        let err = format!("File not found: {}", file_path);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    // Get database connection if not skipping DB operations
    let mut db_pool = None;

    if !skip_db {
        println!("Establishing database connection...");
        let pool = get_pool().await;

        // Test database connection with timeout
        println!("Testing database connection...");
        match tokio::time::timeout(
            Duration::from_secs(5),
            sqlx::query("SELECT 1").execute(pool),
        )
        .await
        {
            Ok(result) => match result {
                Ok(_) => {
                    println!("Database connection test successful");

                    // Get database and schema information
                    println!("Getting database connection details...");
                    let db_info = sqlx::query_scalar::<_, String>(
                        "SELECT current_database() || '.' || current_schema()",
                    )
                    .fetch_optional(pool)
                    .await;

                    match db_info {
                        Ok(Some(info)) => println!("Connected to database.schema: {}", info),
                        Ok(None) => {
                            println!("Connected but couldn't determine database and schema")
                        }
                        Err(e) => println!("Error getting database info: {}", e),
                    }

                    // Test table exists using more sophisticated approach
                    println!("Testing if table {} exists...", table_name);

                    // Split the table name if it contains a schema
                    let (schema_name, table_only_name) = if table_name.contains('.') {
                        let parts: Vec<&str> = table_name.split('.').collect();
                        (parts[0].to_string(), parts[1].to_string())
                    } else {
                        ("current_schema()".to_string(), table_name.clone())
                    };

                    // Show complete query for finding the table
                    let query = if schema_name == "current_schema()" {
                        format!(
                            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = current_schema() AND table_name = '{}'",
                            table_only_name.trim_matches('"')
                        )
                    } else {
                        // Remove any quotes for the information_schema query
                        let schema_for_query = schema_name.trim_matches('"');
                        let table_for_query = table_only_name.trim_matches('"');
                        format!(
                            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = '{}' AND table_name = '{}'",
                            schema_for_query, table_for_query
                        )
                    };

                    println!("Table existence query: {}", query);

                    // Test table exists
                    match tokio::time::timeout(
                        Duration::from_secs(5),
                        sqlx::query_scalar::<_, i64>(&query).fetch_one(pool),
                    )
                    .await
                    {
                        Ok(result) => match result {
                            Ok(count) => {
                                if count > 0 {
                                    println!("Table {} exists", table_name);
                                } else {
                                    let err = format!("Table {} does not exist", table_name);
                                    println!("{}", err.red());
                                    return Err(anyhow::anyhow!(err));
                                }
                            }
                            Err(e) => {
                                let err = format!("Failed to check if table exists: {}", e);
                                println!("{}", err.red());
                                return Err(anyhow::anyhow!(err));
                            }
                        },
                        Err(_) => {
                            let err = format!("Table existence check timed out after 5 seconds");
                            println!("{}", err.red());
                            return Err(anyhow::anyhow!(err));
                        }
                    }

                    // Truncate table if requested
                    if truncate && !dry_run {
                        println!(
                            "{}",
                            format!("Truncating table {} as requested", table_name).red()
                        );

                        match tokio::time::timeout(
                            Duration::from_secs(10),
                            sqlx::query(&format!("TRUNCATE TABLE {}", table_name)).execute(pool),
                        )
                        .await
                        {
                            Ok(result) => match result {
                                Ok(_) => println!("Table truncated successfully"),
                                Err(e) => {
                                    let err = format!("Failed to truncate table: {}", e);
                                    println!("{}", err.red());
                                    return Err(anyhow::anyhow!(err));
                                }
                            },
                            Err(_) => {
                                let err =
                                    "Truncate operation timed out after 10 seconds".to_string();
                                println!("{}", err.red());
                                return Err(anyhow::anyhow!(err));
                            }
                        }
                    }

                    db_pool = Some(pool);
                }
                Err(e) => {
                    let err = format!("Database connection test failed: {}", e);
                    println!("{}", err.red());
                    return Err(anyhow::anyhow!(err));
                }
            },
            Err(_) => {
                let err = "Database connection test timed out after 5 seconds".to_string();
                println!("{}", err.red());
                return Err(anyhow::anyhow!(err));
            }
        }
    } else {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    println!(
        "{}",
        format!("Importing data from {} to table {}", file_path, table_name).blue()
    );

    if dry_run {
        println!(
            "{}",
            "DRY RUN: No data will be inserted into the database".yellow()
        );
    }

    // Get total lines in file (for progress bar)
    let total_lines = count_lines(file_path)?;

    // Initialize progress bar
    let progress_bar = create_progress_bar(total_lines);

    // Start timer
    let start_time = Instant::now();

    // Process the file
    let records = process_csv_file(
        file_path,
        batch_size,
        Some(progress_bar.clone()), // Wrap in Some() since the function expects Option<ProgressBar>
        dry_run || skip_db,         // Treat skip_db the same as dry_run
        &table_name,
        db_pool.map(|p| p.clone()), // Clone the pool reference to pass ownership
    )
    .await?;

    // Display summary
    let elapsed_seconds = start_time.elapsed().as_secs_f64();
    let records_per_second = records.0 as f64 / elapsed_seconds;

    println!("{}", "\nImport completed successfully!".green());
    println!("Total records processed: {}", records.0.to_string().cyan());
    println!("Total records inserted: {}", records.1.to_string().cyan());
    println!("Time elapsed: {}", format_time(elapsed_seconds).cyan());
    println!(
        "Performance: {} records/second",
        (records_per_second as u64).to_string().cyan()
    );

    // Create a summary file with information about the import
    let summary_file_path = format!("{}.summary.log", file_path);
    if let Ok(mut file) = std::fs::File::create(&summary_file_path) {
        use std::io::Write;
        writeln!(file, "Import Summary").ok();
        writeln!(file, "==============").ok();
        writeln!(file, "CSV file: {}", file_path).ok();
        writeln!(file, "Expected records: {}", total_lines).ok();
        writeln!(file, "Actual records processed: {}", records.0).ok();
        writeln!(file, "Records inserted: {}", records.1).ok();
        writeln!(file, "Time elapsed: {}", format_time(elapsed_seconds)).ok();
        writeln!(file, "Records per second: {:.2}", records_per_second).ok();
        writeln!(file, "Import completed at: {}", chrono::Local::now()).ok();
        println!("Summary written to {}", summary_file_path);
    } else {
        println!("Warning: Could not create summary file");
    }

    Ok(())
}

/// Process the CSV file and insert records into the database
async fn process_csv_file(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    dry_run: bool,
    table_name: &str,
    pool: Option<Pool<Postgres>>,
) -> Result<(usize, usize)> {
    println!("Opening CSV file...");
    let file = File::open(file_path).context("Failed to open CSV file")?;
    let reader = BufReader::new(file);

    println!("Setting up CSV reader...");
    let mut csv_reader = ReaderBuilder::new()
        .has_headers(true)
        .trim(csv::Trim::All) // Trim whitespace
        .flexible(true) // Allow missing fields
        .double_quote(true)
        .quoting(true)
        .from_reader(reader);

    // Print headers to verify structure
    let headers = csv_reader
        .headers()
        .context("Failed to read CSV headers")?
        .clone();
    println!("CSV Headers: {:?}", headers);

    // Count total lines for progress reporting
    let total_lines = match count_lines(file_path) {
        Ok(count) => count as usize,
        Err(e) => {
            println!("Warning: Could not count CSV lines: {}", e);
            0 // Fallback to not knowing the total
        }
    };

    let mut records: Vec<DbStatCanOdaRecordGeogAsText> = Vec::new();
    let mut total_processed = 0;
    let mut total_inserted = 0;

    // Check if we have database access
    let has_db_access = !dry_run && pool.is_some();

    // Process records
    for (i, raw_result) in csv_reader.records().enumerate() {
        // Update progress bar periodically
        if (i + 1) % 100 == 0 || i == total_lines - 1 {
            let progress_pct = ((i + 1) as f64 / total_lines as f64) * 100.0;
            if let Some(pb) = &progress_bar {
                pb.set_position((i + 1) as u64);
                pb.set_message(format!(
                    "{}/{} records ({:.1}%)",
                    i + 1,
                    total_lines,
                    progress_pct
                ));
            }
        }

        // Process this record, but don't fail the whole import on a single record error
        let result = match raw_result {
            Ok(raw_record) => {
                // Create a HashMap of field name -> value for reliable access
                let mut field_map = HashMap::new();
                for (i, field_name) in headers.iter().enumerate() {
                    if i < raw_record.len() {
                        field_map.insert(field_name, raw_record.get(i).unwrap_or(""));
                    }
                }

                // Create the CSV record directly with manually parsed values
                let id = field_map.get("id").unwrap_or(&"").to_string();
                let latitude = field_map
                    .get("latitude")
                    .unwrap_or(&"0")
                    .parse::<f64>()
                    .unwrap_or(0.0);
                let longitude = field_map
                    .get("longitude")
                    .unwrap_or(&"0")
                    .parse::<f64>()
                    .unwrap_or(0.0);

                // Construct record manually - add fields based on your needs
                let csv_record = StatCanOdaCsvRecord {
                    id,
                    latitude: Some(latitude),
                    longitude: Some(longitude),
                    // Map remaining fields from field_map
                    group_id: field_map
                        .get("group_id")
                        .and_then(|s| s.parse::<i32>().ok()),
                    source_id: field_map
                        .get("source_id")
                        .and_then(|s| s.parse::<i32>().ok()),
                    pruid: field_map.get("pruid").and_then(|s| s.parse::<i32>().ok()),
                    provider: field_map
                        .get("provider")
                        .and_then(|s| s.parse::<String>().ok()),
                    csduid: field_map.get("csduid").and_then(|s| s.parse::<i32>().ok()),
                    csdname: field_map
                        .get("csdname")
                        .and_then(|s| s.parse::<String>().ok()),
                    unit: field_map.get("unit").and_then(|s| s.parse::<String>().ok()),
                    street_no: field_map
                        .get("street_no")
                        .and_then(|s| s.parse::<String>().ok()),
                    street: field_map
                        .get("street")
                        .and_then(|s| s.parse::<String>().ok()),
                    str_name: field_map
                        .get("str_name")
                        .and_then(|s| s.parse::<String>().ok()),
                    str_type: field_map
                        .get("str_type")
                        .and_then(|s| s.parse::<String>().ok()),
                    str_dir: field_map
                        .get("str_dir")
                        .and_then(|s| s.parse::<String>().ok()),
                    full_addr: field_map
                        .get("full_addr")
                        .and_then(|s| s.parse::<String>().ok()),
                    city: field_map.get("city").and_then(|s| s.parse::<String>().ok()),
                    city_pcs: field_map
                        .get("city_pcs")
                        .and_then(|s| s.parse::<String>().ok()),
                    str_name_pcs: field_map
                        .get("str_name_pcs")
                        .and_then(|s| s.parse::<String>().ok()),
                    str_type_pcs: field_map
                        .get("str_type_pcs")
                        .and_then(|s| s.parse::<String>().ok()),
                    str_dir_pcs: field_map
                        .get("str_dir_pcs")
                        .and_then(|s| s.parse::<String>().ok()),
                    postal_code: field_map
                        .get("postal_code")
                        .and_then(|s| s.parse::<String>().ok()),
                };

                // Convert to database record
                let db_record = csv_to_db_as_text(&csv_record, None);
                records.push(db_record);
                total_processed += 1;

                // Insert batch if needed
                if records.len() >= batch_size && has_db_access {
                    if let Some(ref db_pool) = pool {
                        match db_pool.begin().await {
                            Ok(mut tx) => {
                                match insert_batch(&mut records, table_name, &mut tx).await {
                                    Ok(count) => match tx.commit().await {
                                        Ok(_) => {
                                            total_inserted += count;
                                        }
                                        Err(e) => {
                                            println!("ERROR: Failed to commit transaction: {}", e);
                                        }
                                    },
                                    Err(e) => {
                                        println!("ERROR: Failed to insert batch: {}", e);
                                        if let Err(rb_err) = tx.rollback().await {
                                            println!(
                                                "ERROR: Failed to rollback transaction: {}",
                                                rb_err
                                            );
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                println!("ERROR: Failed to begin transaction: {}", e);
                            }
                        }
                        records.clear();
                    }
                }
                Ok(())
            }
            Err(err) => {
                println!("Error reading record {}: {}", i + 1, err);
                Ok(()) // Continue processing other records
            }
        };

        // Handle any critical errors
        if let Err(e) = result {
            eprintln!("Critical error processing record {}: {}", i + 1, e);
            return Err(e);
        }

        // Update progress bar
        if let Some(pb) = &progress_bar {
            pb.inc(1);
        }
    }

    // Insert any remaining records
    if !records.is_empty() && has_db_access {
        if let Some(ref db_pool) = pool {
            match db_pool.begin().await {
                Ok(mut tx) => {
                    println!(
                        "Started transaction for final batch of {} records",
                        records.len()
                    );

                    match insert_batch(&mut records, table_name, &mut tx).await {
                        Ok(count) => match tx.commit().await {
                            Ok(_) => {
                                total_inserted += count;
                                println!("Inserted and committed final {} records", count);
                            }
                            Err(e) => {
                                println!("ERROR: Failed to commit final transaction: {}", e);
                            }
                        },
                        Err(e) => {
                            println!("ERROR: Failed to insert final batch: {}", e);
                            if let Err(rb_err) = tx.rollback().await {
                                println!("ERROR: Failed to rollback final transaction: {}", rb_err);
                            }
                        }
                    }
                }
                Err(e) => {
                    println!("ERROR: Failed to begin final transaction: {}", e);
                }
            }
        }
    }

    if let Some(pb) = &progress_bar {
        pb.finish_with_message(format!("Processed {} records", total_lines));
    }
    println!("CSV processing complete");
    Ok((total_processed, total_inserted))
}

/// Insert a batch of records into the database
async fn insert_batch(
    records: &mut Vec<DbStatCanOdaRecordGeogAsText>,
    table_name: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Build the insert query with ON CONFLICT DO UPDATE
    let mut query = format!("INSERT INTO {} (", table_name);

    // Add all columns except id
    query.push_str(
        "original_id, group_id, source_id, provider_id, provider, csd_id, csd_name, \
        unit_number_with_suffix, civic_number_with_suffix, full_street_name, \
        street_name, street_type, street_direction, full_address, city, \
        city_imputed, street_name_imputed, street_type_imputed, street_direction_imputed, \
        postal_code, geog",
    );

    query.push_str(") VALUES ");

    // Generate placeholders for each record
    let batch_size = records.len();
    for i in 0..batch_size {
        let offset = i * 21; // 21 columns
        query.push('(');
        for j in 1..=20 {
            query.push_str(&format!("${}", offset + j));
            query.push_str(", ");
        }
        // For geog column, use ST_GeogFromWKB to properly convert hex to geography
        query.push_str(&format!("ST_GeogFromWKB(decode(${}, 'hex'))", offset + 21));
        query.push(')');
        if i < batch_size - 1 {
            query.push_str(", ");
        }
    }

    // Add ON CONFLICT clause
    query.push_str(" ON CONFLICT (original_id) DO UPDATE SET ");
    query.push_str(
        "group_id = EXCLUDED.group_id, \
        source_id = EXCLUDED.source_id, \
        provider_id = EXCLUDED.provider_id, \
        provider = EXCLUDED.provider, \
        csd_id = EXCLUDED.csd_id, \
        csd_name = EXCLUDED.csd_name, \
        unit_number_with_suffix = EXCLUDED.unit_number_with_suffix, \
        civic_number_with_suffix = EXCLUDED.civic_number_with_suffix, \
        full_street_name = EXCLUDED.full_street_name, \
        street_name = EXCLUDED.street_name, \
        street_type = EXCLUDED.street_type, \
        street_direction = EXCLUDED.street_direction, \
        full_address = EXCLUDED.full_address, \
        city = EXCLUDED.city, \
        city_imputed = EXCLUDED.city_imputed, \
        street_name_imputed = EXCLUDED.street_name_imputed, \
        street_type_imputed = EXCLUDED.street_type_imputed, \
        street_direction_imputed = EXCLUDED.street_direction_imputed, \
        postal_code = EXCLUDED.postal_code, \
        geog = EXCLUDED.geog",
    );

    // Helper function to create and bind the query
    fn create_query<'a>(
        query: &'a str,
        records: &'a [DbStatCanOdaRecordGeogAsText],
    ) -> sqlx::query::Query<'a, sqlx::Postgres, sqlx::postgres::PgArguments> {
        let mut query_builder = sqlx::query(query);

        // Add parameters for each record
        for record in records.iter() {
            query_builder = query_builder
                .bind(&record.base.original_id)
                .bind(record.base.group_id)
                .bind(record.base.source_id)
                .bind(record.base.provider_id)
                .bind(&record.base.provider)
                .bind(record.base.csd_id)
                .bind(&record.base.csd_name)
                .bind(&record.base.unit_number_with_suffix)
                .bind(&record.base.civic_number_with_suffix)
                .bind(&record.base.full_street_name)
                .bind(&record.base.street_name)
                .bind(&record.base.street_type)
                .bind(&record.base.street_direction)
                .bind(&record.base.full_address)
                .bind(&record.base.city)
                .bind(&record.base.city_imputed)
                .bind(&record.base.street_name_imputed)
                .bind(&record.base.street_type_imputed)
                .bind(&record.base.street_direction_imputed)
                .bind(&record.base.postal_code)
                .bind(&record.geog);
        }

        query_builder
    }

    // Build and execute the query
    let query_with_params = create_query(&query, records);

    // Need to get the inner PgConnection to use as Executor
    let conn = &mut **transaction;

    // Use tokio::time::timeout to execute with a warning after a delay
    let timeout_duration = Duration::from_secs(3);
    let query_result =
        tokio::time::timeout(timeout_duration, query_with_params.execute(conn)).await;

    // Handle the timeout or query result
    let result = match query_result {
        // Query completed within the timeout
        Ok(result) => {
            match result {
                Ok(result) => result,
                Err(e) => {
                    // Provide detailed error information
                    println!("ERROR: Failed to insert batch. Database error: {}", e);
                    // Optionally log the first record that might be causing issues
                    if !records.is_empty() {
                        println!(
                            "ERROR: First record in failed batch - ID: {}",
                            records[0].base.original_id
                        );
                    }
                    return Err(anyhow::anyhow!("Database insertion error: {}", e));
                }
            }
        }
        // Timeout occurred - issue warning and continue waiting
        Err(_) => {
            println!(
                "Query still executing after {} seconds, waiting for completion...",
                timeout_duration.as_secs()
            );
            // Continue waiting for the query to complete (rebuild the query since the original was moved)
            let conn = &mut **transaction;
            match create_query(&query, records).execute(conn).await {
                Ok(result) => {
                    println!("Database query completed successfully");
                    result
                }
                Err(e) => {
                    // Provide detailed error information
                    println!("ERROR: Failed to insert batch. Database error: {}", e);
                    // Check for specific error types that might be helpful
                    if let Some(db_error) = e.as_database_error() {
                        println!("ERROR: Database error details: {:?}", db_error);
                        println!("ERROR: SQL Error Code: {:?}", db_error.code());
                        println!("ERROR: SQL Error Message: {}", db_error.message());
                    }
                    return Err(anyhow::anyhow!("Database insertion error: {}", e));
                }
            }
        }
    };

    Ok(result.rows_affected() as usize)
}

/// Count the number of lines in a file
fn count_lines(file_path: &str) -> Result<u64> {
    println!("Counting lines in CSV file: {}", file_path);

    // Try using wc command for efficiency
    let output = Command::new("wc").args(["-l", file_path]).output();

    match output {
        Ok(output) if output.status.success() => {
            let output_str = String::from_utf8_lossy(&output.stdout);

            let line_count = output_str
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);

            // Subtract 1 for header
            let count = line_count.saturating_sub(1);
            println!("Counted {} data lines (excluding header)", count);

            if count == 0 {
                println!("WARNING: No data lines found in the file!");
            }

            Ok(count)
        }
        _ => {
            println!("wc command failed, counting lines manually...");

            // Fallback: count lines manually
            let file = File::open(file_path)?;
            let reader = BufReader::new(file);
            let count = reader
                .bytes()
                .filter(|b| b.as_ref().map(|&b| b == b'\n').unwrap_or(false))
                .count() as u64;

            // Subtract 1 for header
            let count = count.saturating_sub(1);
            println!("Manually counted {} data lines (excluding header)", count);

            if count == 0 {
                println!("WARNING: No data lines found in the file!");
            }

            Ok(count)
        }
    }
}

/// Create a progress bar with appropriate style
fn create_progress_bar(total_lines: u64) -> ProgressBar {
    let progress_bar = ProgressBar::new(total_lines);
    progress_bar.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{bar:40.cyan/blue}] {percent}% | ETA: {eta} | {pos}/{len} lines",
            )
            .expect("Invalid progress bar template")
            .progress_chars("=> "),
    );
    progress_bar.enable_steady_tick(Duration::from_millis(100));
    progress_bar
}

/// Format time in HH:MM:SS
fn format_time(seconds: f64) -> String {
    let hours = (seconds / 3600.0) as u64;
    let minutes = ((seconds % 3600.0) / 60.0) as u64;
    let secs = (seconds % 60.0) as u64;
    format!("{:02}:{:02}:{:02}", hours, minutes, secs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mockall::mock;
    use mockall::predicate::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    // Create a temporary CSV file for testing
    fn create_test_csv() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "id,latitude,longitude,group_id,source_id,pruid,provider,csduid,csdname,unit,street_no,street,str_name,str_type,str_dir,full_addr,city,city_pcs,str_name_pcs,str_type_pcs,str_dir_pcs,postal_code").unwrap();
        writeln!(file, "test1,45.5,-75.0,1,2,3,TestProvider,4,TestCSD,Unit1,123,Street One,One,Ave,N,123 One Ave N,Ottawa,,,,,K1A0A1").unwrap();
        writeln!(file, "test2,45.6,-75.1,1,2,3,TestProvider,4,TestCSD,Unit2,456,Street Two,Two,St,S,456 Two St S,Ottawa,,,,,K1A0A2").unwrap();
        file
    }

    #[test]
    fn test_count_lines() {
        let file = create_test_csv();
        let path = file.path().to_str().unwrap().to_string();
        let count = count_lines(&path).unwrap();
        assert_eq!(count, 2); // 2 data lines, not counting header
    }

    #[test]
    fn test_format_time() {
        assert_eq!(format_time(0.0), "00:00:00");
        assert_eq!(format_time(61.0), "00:01:01");
        assert_eq!(format_time(3661.0), "01:01:01");
        assert_eq!(format_time(86399.0), "23:59:59"); // Just under a day
    }

    #[test]
    fn test_create_progress_bar() {
        let pb = create_progress_bar(100);
        assert_eq!(pb.length().unwrap(), 100);
    }

    // Mock for database pool
    mock! {
        Pool {}

        impl Clone for Pool {
            fn clone(&self) -> Self;
        }
    }

    // Testing process_csv_file function (with mocks)
    #[tokio::test]
    async fn test_process_csv_file_dry_run() {
        let file = create_test_csv();
        let path = file.path().to_str().unwrap().to_string();

        let (processed, inserted) = process_csv_file(
            &path,
            10,
            None,
            true, // dry_run
            "test_table",
            None, // no pool needed for dry run
        )
        .await
        .unwrap();

        assert_eq!(processed, 2);
        assert_eq!(inserted, 0); // No records inserted in dry run
    }

    // Testing CSV record parsing
    #[test]
    fn test_csv_to_db_record_conversion() {
        use crate::mappers::stat_can_oda_mapper::csv_to_db_as_text;
        use shared::types::stat_can_oda::StatCanOdaCsvRecord;

        let csv_record = StatCanOdaCsvRecord {
            id: "test1".to_string(),
            latitude: Some(45.5),
            longitude: Some(-75.0),
            group_id: Some(1),
            source_id: Some(2),
            pruid: Some(3),
            provider: Some("TestProvider".to_string()),
            csduid: Some(4),
            csdname: Some("TestCSD".to_string()),
            unit: Some("Unit1".to_string()),
            street_no: Some("123".to_string()),
            street: Some("Street One".to_string()),
            str_name: Some("One".to_string()),
            str_type: Some("Ave".to_string()),
            str_dir: Some("N".to_string()),
            full_addr: Some("123 One Ave N".to_string()),
            city: Some("Ottawa".to_string()),
            city_pcs: None,
            str_name_pcs: None,
            str_type_pcs: None,
            str_dir_pcs: None,
            postal_code: Some("K1A0A1".to_string()),
        };

        let db_record = csv_to_db_as_text(&csv_record, None);

        assert_eq!(db_record.base.original_id, "test1");
        assert_eq!(db_record.base.group_id, Some(1));
        assert_eq!(db_record.base.postal_code, Some("K1A0A1".to_string()));
        // ... check other field conversions as needed
    }
}
