use crate::cli::import_common::{format_time, test_database_connection, truncate_tables};
use anyhow::{Context, Result};
use colored::Colorize;
use futures::future::LocalBoxFuture;
use sqlx::{Postgres, Transaction};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use crate::db::dgeq::connection::{
    get_addresses_table, get_administrative_regions_table, get_element_code_values_table,
    get_element_codes_table, get_full_dgeq_street_names_view, get_mrcs_table,
    get_municipalities_table, get_odonym_components_table, get_odonyms_table,
    get_postal_codes_table, get_schema,
};
use crate::db::get_shared_pool;

// Import our modularized code
use crate::cli::dgeq::{process_dgeq_file, DgeqCsvTable};
use shared::types::dgeq::{
    AddressDbRecord, AdministrativeRegionDbRecord, ElementCodeDbRecord, ElementCodeValueDbRecord,
    MrcDbRecord, MunicipalityDbRecord, OdonymComponentDbRecord, OdonymDbRecord, PostalCodeDbRecord,
};

/// Options for importing DGEQ data
pub struct ImportDgeqOptions {
    pub municipalities_file: String,
    pub odonyms_file: String,
    pub odonym_components_file: String,
    pub addresses_file: String,
    pub element_codes_file: String,
    pub element_code_values_file: String,
    pub postal_codes_file: String,
    pub mrcs_file: String,
    pub administrative_regions_file: String,
    pub batch_size: usize,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
}

/// A DGEQ file and the import of its records into their table
struct DgeqFile<'a> {
    /// Name of the records in messages, e.g. `"Odonym components"`
    label: &'static str,
    path: &'a str,
    table: &'static str,
    /// [`process_dgeq_file`] for the record type of the file
    import: ImportFn,
}

/// Import of a file: path, batch size, table, schema and transaction, as in [`process_dgeq_file`]
type ImportFn = for<'b> fn(
    &'b str,
    usize,
    &'b str,
    &'b str,
    Option<&'b mut Transaction<'static, Postgres>>,
) -> LocalBoxFuture<'b, Result<(usize, usize)>>;

/// File of the records of type `T`, imported into `table`
fn dgeq_file<'a, T: DgeqCsvTable + 'static>(path: &'a str, table: &'static str) -> DgeqFile<'a> {
    DgeqFile {
        label: T::PROGRESS_LABEL,
        path,
        table,
        import: |path, batch_size, table, schema, transaction| {
            Box::pin(process_dgeq_file::<T>(
                path,
                batch_size,
                table,
                schema,
                transaction,
            ))
        },
    }
}

/// The DGEQ files, in the import order respecting the foreign key constraints
fn dgeq_files(options: &ImportDgeqOptions) -> [DgeqFile<'_>; 9] {
    [
        dgeq_file::<AdministrativeRegionDbRecord>(
            &options.administrative_regions_file,
            get_administrative_regions_table(),
        ),
        dgeq_file::<MrcDbRecord>(&options.mrcs_file, get_mrcs_table()),
        dgeq_file::<MunicipalityDbRecord>(&options.municipalities_file, get_municipalities_table()),
        dgeq_file::<ElementCodeDbRecord>(&options.element_codes_file, get_element_codes_table()),
        dgeq_file::<ElementCodeValueDbRecord>(
            &options.element_code_values_file,
            get_element_code_values_table(),
        ),
        dgeq_file::<OdonymComponentDbRecord>(
            &options.odonym_components_file,
            get_odonym_components_table(),
        ),
        dgeq_file::<OdonymDbRecord>(&options.odonyms_file, get_odonyms_table()),
        dgeq_file::<AddressDbRecord>(&options.addresses_file, get_addresses_table()),
        dgeq_file::<PostalCodeDbRecord>(&options.postal_codes_file, get_postal_codes_table()),
    ]
}

/// Main function to import DGEQ data
///
/// * `options` - Files, batch size and database options of the import
pub async fn import_dgeq(options: ImportDgeqOptions) -> Result<()> {
    let schema = get_schema();
    let files = dgeq_files(&options);
    let tables: Vec<&str> = files.iter().map(|file| file.table).collect();
    println!("Using tables in schema {}: {}", schema, tables.join(" "));

    if options.skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }
    for file in &files {
        validate_file_exists(Path::new(file.path), file.label)?;
    }

    let db_pool = if options.skip_db {
        None
    } else {
        println!("Establishing database connection...");
        let pool = get_shared_pool().await;
        test_database_connection(&pool, schema, &tables).await?;
        Some(pool)
    };
    // One transaction for the truncation and all the files: a failed import keeps the previous data
    let mut transaction = match &db_pool {
        Some(pool) if !options.dry_run => {
            Some(pool.begin().await.context("Failed to start transaction")?)
        }
        _ => None,
    };

    if let (true, Some(tx)) = (options.truncate, transaction.as_mut()) {
        truncate_tables(&mut **tx, schema, &tables).await?;
    }

    let start_time = Instant::now();
    // Processed and inserted records of each file
    let mut counts = Vec::with_capacity(files.len());
    for file in &files {
        println!("Processing {}...", file.label);
        counts.push(
            (file.import)(
                file.path,
                options.batch_size,
                file.table,
                schema,
                transaction.as_mut(),
            )
            .await?,
        );
    }
    if let (Some(tx), Some(pool)) = (transaction, &db_pool) {
        println!("Committing transaction...");
        tx.commit().await.context("Failed to commit transaction")?;
        // The street validation reads the DGEQ street names from this view
        let view = get_full_dgeq_street_names_view();
        println!("Refreshing {view}...");
        sqlx::query(&format!("REFRESH MATERIALIZED VIEW {view}"))
            .execute(pool)
            .await
            .context("Failed to refresh DGEQ street names view")?;
    }
    let elapsed_seconds = start_time.elapsed().as_secs_f64();
    let total_processed: usize = counts.iter().map(|(processed, _)| processed).sum();
    let total_inserted: usize = counts.iter().map(|(_, inserted)| inserted).sum();
    let records_per_second = total_processed as f64 / elapsed_seconds;

    println!("{}", "\nImport completed successfully!".green());
    for (file, (processed, inserted)) in files.iter().zip(&counts) {
        println!(
            "{}: {} processed, {} inserted",
            file.label,
            processed.to_string().cyan(),
            inserted.to_string().cyan()
        );
    }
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

    let summary_file_path = format!("{}.summary.log", options.municipalities_file);
    match write_summary(&summary_file_path, &files, &counts, elapsed_seconds) {
        Ok(()) => println!("Summary written to {}", summary_file_path),
        Err(e) => println!("Warning: Could not write summary file: {}", e),
    }

    Ok(())
}

/// Write the files, the counts of records by file and the totals of the import to `path`
fn write_summary(
    path: &str,
    files: &[DgeqFile],
    counts: &[(usize, usize)],
    elapsed_seconds: f64,
) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    writeln!(file, "DGEQ Import Summary")?;
    writeln!(file, "==================")?;
    for dgeq_file in files {
        writeln!(file, "{} file: {}", dgeq_file.label, dgeq_file.path)?;
    }
    for (dgeq_file, (processed, inserted)) in files.iter().zip(counts) {
        writeln!(
            file,
            "{}: {} processed, {} inserted",
            dgeq_file.label, processed, inserted
        )?;
    }
    let total_processed: usize = counts.iter().map(|(processed, _)| processed).sum();
    let total_inserted: usize = counts.iter().map(|(_, inserted)| inserted).sum();
    writeln!(file, "Total records processed: {}", total_processed)?;
    writeln!(file, "Total records inserted: {}", total_inserted)?;
    writeln!(file, "Time elapsed: {}", format_time(elapsed_seconds))?;
    writeln!(
        file,
        "Records per second: {:.2}",
        total_processed as f64 / elapsed_seconds
    )?;
    writeln!(file, "Import completed at: {}", chrono::Local::now())?;
    Ok(())
}

/// Validate that the file exists
fn validate_file_exists(path: &Path, file_type: &str) -> Result<()> {
    if !path.exists() {
        let err = format!("{} file not found: {}", file_type, path.display());
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }
    Ok(())
}
