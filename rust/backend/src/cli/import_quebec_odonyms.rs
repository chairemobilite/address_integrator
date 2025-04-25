use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::{ProgressBar, ProgressStyle};
use shared::types::quebec_odonyms::{
    DbDesofficializedOdonymRecord, DbOfficialOdonymRecord, DesofficializedOdonymCsvRecord,
    OfficialOdonymCsvRecord,
};
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::db::quebec_odonyms::connection::{
    get_desofficialized_table, get_official_table, get_pool, get_schema,
};
use crate::mappers::quebec_odonyms_mapper::{csv_desofficialized_to_db, csv_official_to_db};

/// Options for importing Quebec Odonyms data
pub struct ImportQuebecOdonymsOptions {
    pub official_file: String,
    pub desofficialized_file: String,
    pub batch_size: usize,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
}

/// Main function to import Quebec Odonyms data
pub async fn import_quebec_odonyms(options: ImportQuebecOdonymsOptions) -> Result<()> {
    let official_file_path = &options.official_file;
    let desofficialized_file_path = &options.desofficialized_file;
    let batch_size = options.batch_size;
    let dry_run = options.dry_run;
    let truncate = options.truncate;
    let skip_db = options.skip_db;

    // Get schema and tables from environment
    let schema = get_schema().to_string();
    let official_table = get_official_table().to_string();
    let desofficialized_table = get_desofficialized_table().to_string();

    // Print full table path information
    println!("Using official table: {}.{}", schema, official_table);
    println!(
        "Using desofficialized table: {}.{}",
        schema, desofficialized_table
    );

    // Validate file paths
    let official_path = Path::new(official_file_path);
    let desofficialized_path = Path::new(desofficialized_file_path);

    if !skip_db {
        println!("Establishing database connection...");
        println!("Database connection parameters loaded");
    } else {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    if !official_path.exists() {
        let err = format!("Official odonyms file not found: {}", official_file_path);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    if !desofficialized_path.exists() {
        let err = format!(
            "Desofficialized odonyms file not found: {}",
            desofficialized_file_path
        );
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

                    // Test tables exist
                    for (table_name, table_label) in [
                        (&official_table, "official"),
                        (&desofficialized_table, "desofficialized"),
                    ] {
                        println!(
                            "Testing if {} table {}.{} exists...",
                            table_label, schema, table_name
                        );

                        // Show complete query for finding the table
                        let query = format!(
                            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = '{}' AND table_name = '{}'",
                            schema, table_name
                        );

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
                                        println!("Table {}.{} exists", schema, table_name);
                                    } else {
                                        let err = format!(
                                            "Table {}.{} does not exist",
                                            schema, table_name
                                        );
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
                                let err =
                                    "Table existence check timed out after 5 seconds".to_string();
                                println!("{}", err.red());
                                return Err(anyhow::anyhow!(err));
                            }
                        }
                    }

                    // Truncate tables if requested
                    if truncate && !dry_run {
                        println!(
                            "{}",
                            format!(
                                "Truncating tables {}.{} and {}.{} as requested",
                                schema, official_table, schema, desofficialized_table
                            )
                            .red()
                        );

                        let truncate_query = format!(
                            "TRUNCATE TABLE \"{}\".\"{}\", \"{}\".\"{}\" CASCADE",
                            schema, official_table, schema, desofficialized_table
                        );

                        // Print the actual SQL query for debugging
                        println!("Executing SQL: {}", truncate_query);

                        match tokio::time::timeout(
                            Duration::from_secs(10),
                            sqlx::query(&truncate_query).execute(pool),
                        )
                        .await
                        {
                            Ok(result) => match result {
                                Ok(_) => println!("Tables truncated successfully"),
                                Err(e) => {
                                    let err = format!("Failed to truncate tables: {}", e);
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

    // Start timer
    let start_time = Instant::now();

    // Process official odonyms file
    println!(
        "{}",
        format!(
            "Importing official odonyms from {} to table {}.{}",
            official_file_path, schema, official_table
        )
        .blue()
    );

    if dry_run {
        println!(
            "{}",
            "DRY RUN: No data will be inserted into the database".yellow()
        );
    }

    // Get total lines in files (for progress bar)
    let official_total_lines = count_lines(official_file_path)?;
    let official_progress_bar = create_progress_bar(official_total_lines, "Official odonyms");

    let (official_processed, official_inserted) = process_official_csv_file(
        official_file_path,
        batch_size,
        Some(official_progress_bar.clone()),
        dry_run || skip_db,
        &official_table,
        &schema,
        db_pool.clone(),
    )
    .await?;

    // Process desofficialized odonyms file
    println!(
        "{}",
        format!(
            "Importing desofficialized odonyms from {} to table {}.{}",
            desofficialized_file_path, schema, desofficialized_table
        )
        .blue()
    );

    // Get total lines in desofficialized file (for progress bar)
    let desofficialized_total_lines = count_lines(desofficialized_file_path)?;
    let desofficialized_progress_bar =
        create_progress_bar(desofficialized_total_lines, "Desofficialized odonyms");

    let (desofficialized_processed, desofficialized_inserted) = process_desofficialized_csv_file(
        desofficialized_file_path,
        batch_size,
        Some(desofficialized_progress_bar.clone()),
        dry_run || skip_db,
        &desofficialized_table,
        &schema,
        db_pool.clone(),
    )
    .await?;

    // Display summary
    let elapsed_seconds = start_time.elapsed().as_secs_f64();
    let total_processed = official_processed + desofficialized_processed;
    let total_inserted = official_inserted + desofficialized_inserted;
    let records_per_second = total_processed as f64 / elapsed_seconds;

    println!("{}", "\nImport completed successfully!".green());
    println!(
        "Official odonyms: {} processed, {} inserted",
        official_processed.to_string().cyan(),
        official_inserted.to_string().cyan()
    );
    println!(
        "Desofficialized odonyms: {} processed, {} inserted",
        desofficialized_processed.to_string().cyan(),
        desofficialized_inserted.to_string().cyan()
    );
    println!(
        "Total: {} processed, {} inserted",
        total_processed.to_string().cyan(),
        total_inserted.to_string().cyan()
    );
    println!("Time elapsed: {}", format_time(elapsed_seconds).cyan());
    println!(
        "Performance: {} records/second",
        (records_per_second as u64).to_string().cyan()
    );

    // Create a summary file with information about the import
    let summary_file_path = format!("{}.summary.log", official_file_path);
    if let Ok(mut file) = std::fs::File::create(&summary_file_path) {
        use std::io::Write;
        writeln!(file, "Import Summary").ok();
        writeln!(file, "==============").ok();
        writeln!(file, "Official CSV file: {}", official_file_path).ok();
        writeln!(
            file,
            "Desofficialized CSV file: {}",
            desofficialized_file_path
        )
        .ok();
        writeln!(file, "Official records processed: {}", official_processed).ok();
        writeln!(file, "Official records inserted: {}", official_inserted).ok();
        writeln!(
            file,
            "Desofficialized records processed: {}",
            desofficialized_processed
        )
        .ok();
        writeln!(
            file,
            "Desofficialized records inserted: {}",
            desofficialized_inserted
        )
        .ok();
        writeln!(file, "Total records processed: {}", total_processed).ok();
        writeln!(file, "Total records inserted: {}", total_inserted).ok();
        writeln!(file, "Time elapsed: {}", format_time(elapsed_seconds)).ok();
        writeln!(file, "Records per second: {:.2}", records_per_second).ok();
        writeln!(file, "Import completed at: {}", chrono::Local::now()).ok();
        println!("Summary written to {}", summary_file_path);
    } else {
        println!("Warning: Could not create summary file");
    }

    Ok(())
}

/// Process official odonyms CSV file
async fn process_official_csv_file(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    let start_time = Instant::now();
    let mut total_processed = 0;
    let mut total_inserted = 0;

    // Create CSV reader
    let mut reader = csv::ReaderBuilder::new()
        .from_path(file_path)
        .context("Failed to create CSV reader")?;

    // Begin transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(p.begin().await.context("Failed to start transaction")?)
        } else {
            None
        }
    } else {
        None
    };

    let mut records: Vec<DbOfficialOdonymRecord> = Vec::with_capacity(batch_size);

    // Process the CSV file row by row
    for result in reader.deserialize() {
        // Convert to OfficialOdonymCsvRecord
        let csv_record: OfficialOdonymCsvRecord =
            result.context("Failed to deserialize CSV record")?;

        let db_record = csv_official_to_db(&csv_record);
        records.push(db_record);
        total_processed += 1;

        if let Some(pb) = &progress_bar {
            pb.inc(1);
        }

        // Insert batch when it reaches the batch size
        if records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    total_inserted +=
                        insert_official_batch(&mut records, table_name, schema, tx).await?;
                }
            }
            records.clear();
        }
    }

    // Insert any remaining records
    if !records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            total_inserted += insert_official_batch(&mut records, table_name, schema, tx).await?;
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    // Finalize progress bar
    if let Some(pb) = progress_bar {
        let elapsed = start_time.elapsed();
        let records_per_sec = if elapsed.as_secs() > 0 {
            total_processed as f64 / elapsed.as_secs_f64()
        } else {
            total_processed as f64
        };

        pb.finish_with_message(format!(
            "Processed {} records in {} ({:.1} records/sec)",
            total_processed,
            format_time(elapsed.as_secs_f64()),
            records_per_sec
        ));
    }

    Ok((total_processed, total_inserted))
}

/// Process desofficialized odonyms CSV file
async fn process_desofficialized_csv_file(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    let start_time = Instant::now();
    let mut total_processed = 0;
    let mut total_inserted = 0;

    // Create CSV reader
    let mut reader = csv::ReaderBuilder::new()
        .from_path(file_path)
        .context("Failed to create CSV reader")?;

    // Begin transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(p.begin().await.context("Failed to start transaction")?)
        } else {
            None
        }
    } else {
        None
    };

    let mut records: Vec<DbDesofficializedOdonymRecord> = Vec::with_capacity(batch_size);

    // Process the CSV file row by row
    for result in reader.deserialize() {
        // Convert to DesofficializedOdonymCsvRecord
        let csv_record: DesofficializedOdonymCsvRecord =
            result.context("Failed to deserialize CSV record")?;

        let db_record = csv_desofficialized_to_db(&csv_record);
        records.push(db_record);
        total_processed += 1;

        if let Some(pb) = &progress_bar {
            pb.inc(1);
        }

        // Insert batch when it reaches the batch size
        if records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    total_inserted +=
                        insert_desofficialized_batch(&mut records, table_name, schema, tx).await?;
                }
            }
            records.clear();
        }
    }

    // Insert any remaining records
    if !records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            total_inserted +=
                insert_desofficialized_batch(&mut records, table_name, schema, tx).await?;
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    // Finalize progress bar
    if let Some(pb) = progress_bar {
        let elapsed = start_time.elapsed();
        let records_per_sec = if elapsed.as_secs() > 0 {
            total_processed as f64 / elapsed.as_secs_f64()
        } else {
            total_processed as f64
        };

        pb.finish_with_message(format!(
            "Processed {} records in {} ({:.1} records/sec)",
            total_processed,
            format_time(elapsed.as_secs_f64()),
            records_per_sec
        ));
    }

    Ok((total_processed, total_inserted))
}

/// Insert a batch of official odonyms records
async fn insert_official_batch(
    records: &mut Vec<DbOfficialOdonymRecord>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Create a multi-row insert query
    let mut query_builder = format!("INSERT INTO \"{}\".\"{}\"", schema, table_name);
    query_builder.push_str(
        " (id, name, mtq_number, entity_type, geographic_code, municipality, designation, ",
    );
    query_builder.push_str(
        "geographic_code_before_merger, municipality_before_merger, designation_before_merger, ",
    );
    query_builder.push_str("decision_date, publication_date, linguistic_origin, specific_part, generic_part, gender) VALUES ");

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..records.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, NULLIF(${},'')::date, NULLIF(${},'')::date, ${}, ${}, ${}, ${})",
            param_index,
            param_index + 1,
            param_index + 2,
            param_index + 3,
            param_index + 4,
            param_index + 5,
            param_index + 6,
            param_index + 7,
            param_index + 8,
            param_index + 9,
            param_index + 10,
            param_index + 11,
            param_index + 12,
            param_index + 13,
            param_index + 14,
            param_index + 15
        );
        value_placeholders.push(placeholders);
        param_index += 16;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for record in records.iter() {
        query = query
            .bind(record.id)
            .bind(&record.name)
            .bind(&record.mtq_number)
            .bind(&record.entity_type)
            .bind(record.geographic_code)
            .bind(&record.municipality)
            .bind(&record.designation)
            .bind(record.geographic_code_before_merger)
            .bind(&record.municipality_before_merger)
            .bind(&record.designation_before_merger)
            .bind(&record.decision_date)
            .bind(&record.publication_date)
            .bind(&record.linguistic_origin)
            .bind(&record.specific_part)
            .bind(&record.generic_part)
            .bind(&record.gender);
    }

    let result = query.execute(&mut **transaction).await?;
    let inserted = result.rows_affected() as usize;

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

/// Insert a batch of desofficialized odonyms records
async fn insert_desofficialized_batch(
    records: &mut Vec<DbDesofficializedOdonymRecord>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Create a multi-row insert query
    let mut query_builder = format!("INSERT INTO \"{}\".\"{}\"", schema, table_name);
    query_builder.push_str(
        " (original_id, former_official_name, official_name_id, official_name, entity_type, ",
    );
    query_builder
        .push_str("geographic_code, municipality, designation, geographic_code_before_merger, ");
    query_builder
        .push_str("municipality_before_merger, designation_before_merger, decision_date, ");
    query_builder.push_str("linguistic_origin, specific_part, generic_part, gender) VALUES ");

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..records.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, NULLIF(${},'')::date, ${}, ${}, ${}, ${})",
            param_index,
            param_index + 1,
            param_index + 2,
            param_index + 3,
            param_index + 4,
            param_index + 5,
            param_index + 6,
            param_index + 7,
            param_index + 8,
            param_index + 9,
            param_index + 10,
            param_index + 11,
            param_index + 12,
            param_index + 13,
            param_index + 14,
            param_index + 15
        );
        value_placeholders.push(placeholders);
        param_index += 16;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for record in records.iter() {
        query = query
            .bind(record.original_id)
            .bind(&record.former_official_name)
            .bind(record.official_name_id)
            .bind(&record.official_name)
            .bind(&record.entity_type)
            .bind(record.geographic_code)
            .bind(&record.municipality)
            .bind(&record.designation)
            .bind(record.geographic_code_before_merger)
            .bind(&record.municipality_before_merger)
            .bind(&record.designation_before_merger)
            .bind(&record.decision_date)
            .bind(&record.linguistic_origin)
            .bind(&record.specific_part)
            .bind(&record.generic_part)
            .bind(&record.gender);
    }

    let result = query.execute(&mut **transaction).await?;
    let inserted = result.rows_affected() as usize;

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

/// Count the number of lines in a file
fn count_lines(file_path: &str) -> Result<u64> {
    let file = File::open(file_path).context("Failed to open file for line counting")?;
    let reader = BufReader::new(file);
    let line_count = reader.lines().count() as u64;
    Ok(line_count)
}

/// Create a progress bar with a specific style
fn create_progress_bar(total_lines: u64, prefix: &str) -> ProgressBar {
    let pb = ProgressBar::new(total_lines);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{prefix:.bold}} [{{bar:40.cyan/blue}}] {{pos}}/{{len}} ({{percent}}%) {{eta}} {{msg}}"
            ))
            .unwrap()
            .progress_chars("█▇▆▅▄▃▂▁  "),
    );
    pb.set_prefix(prefix.to_string());
    pb.enable_steady_tick(Duration::from_millis(100));
    pb
}

/// Format time in hours:minutes:seconds
fn format_time(seconds: f64) -> String {
    let hours = (seconds / 3600.0).floor();
    let minutes = ((seconds % 3600.0) / 60.0).floor();
    let secs = seconds % 60.0;

    format!(
        "{:02}:{:02}:{:02}",
        hours as u32, minutes as u32, secs as u32
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_official_csv() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            "Identifiant,Toponyme,Numero_MTQ,Type_entite,Code_geographique,Municipalite,Designation,Code_geographique_avant_fusion,Municipalite_avant_fusion,Designation_avant_fusion,Date_decision,Date_parution,Origine_linguistique,Partie_specifique,Partie_generique,Sexe"
        )
        .unwrap();
        writeln!(
            file,
            "12345,Rue Sherbrooke,MTQ-123,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-01,2023-01-15,Français,Sherbrooke,Rue,F"
        )
        .unwrap();
        writeln!(
            file,
            "12346,Boulevard Saint-Laurent,MTQ-124,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-02,2023-01-16,Français,Saint-Laurent,Boulevard,M"
        )
        .unwrap();
        file
    }

    fn create_test_desofficialized_csv() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            "Identifiant,Ancien_nom_officiel,Identifiant_du_nom_officiel,Nom_officiel,Type_entite,Code_geographique,Municipalite,Designation,Code_geographique_avant_fusion,Municipalite_avant_fusion,Designation_avant_fusion,Date_decision,Origine_linguistique,Partie_specifique,Partie_generique,Sexe"
        )
        .unwrap();
        writeln!(
            file,
            "456,Rue Dorchester,12345,Rue Sherbrooke,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-01,Français,Dorchester,Rue,F"
        )
        .unwrap();
        writeln!(
            file,
            "457,Boulevard Saint-Laurent Ouest,12346,Boulevard Saint-Laurent,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-02,Français,Saint-Laurent Ouest,Boulevard,M"
        )
        .unwrap();
        file
    }

    #[test]
    fn test_count_lines() {
        let file = create_test_official_csv();
        let count = count_lines(file.path().to_str().unwrap()).unwrap();
        assert_eq!(count, 3); // Header + 2 data rows
    }

    #[test]
    fn test_format_time() {
        assert_eq!(format_time(3661.5), "01:01:01");
        assert_eq!(format_time(7322.0), "02:02:02");
        assert_eq!(format_time(0.0), "00:00:00");
    }

    #[tokio::test]
    async fn test_import_with_dry_run() {
        let official_file = create_test_official_csv();
        let desofficialized_file = create_test_desofficialized_csv();

        let options = ImportQuebecOdonymsOptions {
            official_file: official_file.path().to_str().unwrap().to_string(),
            desofficialized_file: desofficialized_file.path().to_str().unwrap().to_string(),
            batch_size: 100,
            dry_run: true,
            truncate: false,
            skip_db: true, // Skip database operations for this test
        };

        let result = import_quebec_odonyms(options).await;
        assert!(result.is_ok());
    }
}
