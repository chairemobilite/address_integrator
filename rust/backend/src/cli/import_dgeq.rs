use crate::cli::import_common::{format_time, test_database_connection, truncate_tables};
use anyhow::Result;
use colored::Colorize;
use std::path::Path;
use std::time::Instant;

use crate::db::dgeq::connection::{
    get_addresses_table, get_administrative_regions_table, get_element_code_values_table,
    get_element_codes_table, get_mrcs_table, get_municipalities_table, get_odonym_components_table,
    get_odonyms_table, get_postal_codes_table, get_schema,
};
use crate::db::get_shared_pool;

// Import our modularized code
use crate::cli::dgeq::process_dgeq_file;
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

/// Main function to import DGEQ data
pub async fn import_dgeq(options: ImportDgeqOptions) -> Result<()> {
    // Get schema and tables from environment
    let schema = get_schema().to_string();
    let municipalities_table = get_municipalities_table().to_string();
    let odonyms_table = get_odonyms_table().to_string();
    let odonym_components_table = get_odonym_components_table().to_string();
    let addresses_table = get_addresses_table().to_string();
    let element_codes_table = get_element_codes_table().to_string();
    let element_code_values_table = get_element_code_values_table().to_string();
    let postal_codes_table = get_postal_codes_table().to_string();
    let mrcs_table = get_mrcs_table().to_string();
    let administrative_regions_table = get_administrative_regions_table().to_string();

    // Validate file paths
    let municipalities_path = Path::new(&options.municipalities_file);
    let odonyms_path = Path::new(&options.odonyms_file);
    let odonym_components_path = Path::new(&options.odonym_components_file);
    let addresses_path = Path::new(&options.addresses_file);
    let element_codes_path = Path::new(&options.element_codes_file);
    let element_code_values_path = Path::new(&options.element_code_values_file);
    let postal_codes_path = Path::new(&options.postal_codes_file);
    let mrcs_path = Path::new(&options.mrcs_file);
    let administrative_regions_path = Path::new(&options.administrative_regions_file);

    // Print table info
    println!(
        "Using tables in schema {}: {} {} {} {} {} {} {} {} {}",
        schema,
        municipalities_table,
        odonyms_table,
        odonym_components_table,
        addresses_table,
        element_codes_table,
        element_code_values_table,
        postal_codes_table,
        mrcs_table,
        administrative_regions_table
    );

    // Skip DB operations if requested
    if options.skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    // Validate all files exist
    validate_file_exists(municipalities_path, "Municipalities")?;
    validate_file_exists(odonyms_path, "Odonyms")?;
    validate_file_exists(odonym_components_path, "Odonym components")?;
    validate_file_exists(addresses_path, "Addresses")?;
    validate_file_exists(element_codes_path, "Element codes")?;
    validate_file_exists(element_code_values_path, "Element code values")?;
    validate_file_exists(postal_codes_path, "Postal codes")?;
    validate_file_exists(mrcs_path, "MRCs")?;
    validate_file_exists(administrative_regions_path, "Administrative regions")?;

    // Get database connection if not skipping DB operations
    let mut db_pool = None;

    if !options.skip_db {
        println!("Establishing database connection...");
        let pool = get_shared_pool(None).await;

        // Test database connection
        let tables: Vec<&str> = vec![
            municipalities_table.as_str(),
            odonyms_table.as_str(),
            odonym_components_table.as_str(),
            addresses_table.as_str(),
            element_codes_table.as_str(),
            element_code_values_table.as_str(),
            postal_codes_table.as_str(),
            mrcs_table.as_str(),
            administrative_regions_table.as_str(),
        ];

        test_database_connection(&pool, &schema, &tables).await?;

        // Truncate tables if requested
        if options.truncate && !options.dry_run {
            truncate_tables(&pool, &schema, &tables).await?;
        }

        db_pool = Some(pool);
    }

    // Start timer
    let start_time = Instant::now();

    // Process all files
    let mut total_processed = 0;
    let mut total_inserted = 0;

    // Process data in a specific order to respect foreign key constraints
    println!("Processing administrative regions...");
    let (admin_regions_processed, admin_regions_inserted) =
        process_dgeq_file::<AdministrativeRegionDbRecord>(
            &options.administrative_regions_file,
            options.batch_size,
            options.dry_run || options.skip_db,
            &administrative_regions_table,
            &schema,
            db_pool.as_ref(),
        )
        .await?;
    total_processed += admin_regions_processed;
    total_inserted += admin_regions_inserted;

    println!("Processing MRCs...");
    let (mrcs_processed, mrcs_inserted) = process_dgeq_file::<MrcDbRecord>(
        &options.mrcs_file,
        options.batch_size,
        options.dry_run || options.skip_db,
        &mrcs_table,
        &schema,
        db_pool.as_ref(),
    )
    .await?;
    total_processed += mrcs_processed;
    total_inserted += mrcs_inserted;

    println!("Processing municipalities...");
    let (municipalities_processed, municipalities_inserted) =
        process_dgeq_file::<MunicipalityDbRecord>(
            &options.municipalities_file,
            options.batch_size,
            options.dry_run || options.skip_db,
            &municipalities_table,
            &schema,
            db_pool.as_ref(),
        )
        .await?;
    total_processed += municipalities_processed;
    total_inserted += municipalities_inserted;

    println!("Processing element codes...");
    let (element_codes_processed, element_codes_inserted) =
        process_dgeq_file::<ElementCodeDbRecord>(
            &options.element_codes_file,
            options.batch_size,
            options.dry_run || options.skip_db,
            &element_codes_table,
            &schema,
            db_pool.as_ref(),
        )
        .await?;
    total_processed += element_codes_processed;
    total_inserted += element_codes_inserted;

    println!("Processing element code values...");
    let (element_code_values_processed, element_code_values_inserted) =
        process_dgeq_file::<ElementCodeValueDbRecord>(
            &options.element_code_values_file,
            options.batch_size,
            options.dry_run || options.skip_db,
            &element_code_values_table,
            &schema,
            db_pool.as_ref(),
        )
        .await?;
    total_processed += element_code_values_processed;
    total_inserted += element_code_values_inserted;

    println!("Processing odonym components...");
    let (odonym_components_processed, odonym_components_inserted) =
        process_dgeq_file::<OdonymComponentDbRecord>(
            &options.odonym_components_file,
            options.batch_size,
            options.dry_run || options.skip_db,
            &odonym_components_table,
            &schema,
            db_pool.as_ref(),
        )
        .await?;
    total_processed += odonym_components_processed;
    total_inserted += odonym_components_inserted;

    println!("Processing odonyms...");
    let (odonyms_processed, odonyms_inserted) = process_dgeq_file::<OdonymDbRecord>(
        &options.odonyms_file,
        options.batch_size,
        options.dry_run || options.skip_db,
        &odonyms_table,
        &schema,
        db_pool.as_ref(),
    )
    .await?;
    total_processed += odonyms_processed;
    total_inserted += odonyms_inserted;

    println!("Processing addresses...");
    let (addresses_processed, addresses_inserted) = process_dgeq_file::<AddressDbRecord>(
        &options.addresses_file,
        options.batch_size,
        options.dry_run || options.skip_db,
        &addresses_table,
        &schema,
        db_pool.as_ref(),
    )
    .await?;
    total_processed += addresses_processed;
    total_inserted += addresses_inserted;

    println!("Processing postal codes...");
    let (postal_codes_processed, postal_codes_inserted) = process_dgeq_file::<PostalCodeDbRecord>(
        &options.postal_codes_file,
        options.batch_size,
        options.dry_run || options.skip_db,
        &postal_codes_table,
        &schema,
        db_pool.as_ref(),
    )
    .await?;
    total_processed += postal_codes_processed;
    total_inserted += postal_codes_inserted;

    // Calculate and print statistics
    let elapsed_seconds = start_time.elapsed().as_secs_f64();
    let records_per_second = total_processed as f64 / elapsed_seconds;

    println!("{}", "\nImport completed successfully!".green());
    println!(
        "Administrative regions: {} processed, {} inserted",
        admin_regions_processed.to_string().cyan(),
        admin_regions_inserted.to_string().cyan()
    );
    println!(
        "MRCs: {} processed, {} inserted",
        mrcs_processed.to_string().cyan(),
        mrcs_inserted.to_string().cyan()
    );
    println!(
        "Municipalities: {} processed, {} inserted",
        municipalities_processed.to_string().cyan(),
        municipalities_inserted.to_string().cyan()
    );
    println!(
        "Element codes: {} processed, {} inserted",
        element_codes_processed.to_string().cyan(),
        element_codes_inserted.to_string().cyan()
    );
    println!(
        "Element code values: {} processed, {} inserted",
        element_code_values_processed.to_string().cyan(),
        element_code_values_inserted.to_string().cyan()
    );
    println!(
        "Odonym components: {} processed, {} inserted",
        odonym_components_processed.to_string().cyan(),
        odonym_components_inserted.to_string().cyan()
    );
    println!(
        "Odonyms: {} processed, {} inserted",
        odonyms_processed.to_string().cyan(),
        odonyms_inserted.to_string().cyan()
    );
    println!(
        "Addresses: {} processed, {} inserted",
        addresses_processed.to_string().cyan(),
        addresses_inserted.to_string().cyan()
    );
    println!(
        "Postal codes: {} processed, {} inserted",
        postal_codes_processed.to_string().cyan(),
        postal_codes_inserted.to_string().cyan()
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

    // Create a summary file
    let summary_file_path = format!("{}.summary.log", options.municipalities_file);
    if let Ok(mut file) = std::fs::File::create(&summary_file_path) {
        use std::io::Write;
        writeln!(file, "DGEQ Import Summary").ok();
        writeln!(file, "==================").ok();
        writeln!(file, "Municipalities file: {}", options.municipalities_file).ok();
        writeln!(file, "Odonyms file: {}", options.odonyms_file).ok();
        writeln!(
            file,
            "Odonym components file: {}",
            options.odonym_components_file
        )
        .ok();
        writeln!(file, "Addresses file: {}", options.addresses_file).ok();
        writeln!(file, "Element codes file: {}", options.element_codes_file).ok();
        writeln!(
            file,
            "Element code values file: {}",
            options.element_code_values_file
        )
        .ok();
        writeln!(file, "Postal codes file: {}", options.postal_codes_file).ok();
        writeln!(file, "MRCs file: {}", options.mrcs_file).ok();
        writeln!(
            file,
            "Administrative regions file: {}",
            options.administrative_regions_file
        )
        .ok();
        writeln!(
            file,
            "Administrative regions: {} processed, {} inserted",
            admin_regions_processed, admin_regions_inserted
        )
        .ok();
        writeln!(
            file,
            "MRCs: {} processed, {} inserted",
            mrcs_processed, mrcs_inserted
        )
        .ok();
        writeln!(
            file,
            "Municipalities: {} processed, {} inserted",
            municipalities_processed, municipalities_inserted
        )
        .ok();
        writeln!(
            file,
            "Element codes: {} processed, {} inserted",
            element_codes_processed, element_codes_inserted
        )
        .ok();
        writeln!(
            file,
            "Element code values: {} processed, {} inserted",
            element_code_values_processed, element_code_values_inserted
        )
        .ok();
        writeln!(
            file,
            "Odonym components: {} processed, {} inserted",
            odonym_components_processed, odonym_components_inserted
        )
        .ok();
        writeln!(
            file,
            "Odonyms: {} processed, {} inserted",
            odonyms_processed, odonyms_inserted
        )
        .ok();
        writeln!(
            file,
            "Addresses: {} processed, {} inserted",
            addresses_processed, addresses_inserted
        )
        .ok();
        writeln!(
            file,
            "Postal codes: {} processed, {} inserted",
            postal_codes_processed, postal_codes_inserted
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

/// Validate that the file exists
fn validate_file_exists(path: &Path, file_type: &str) -> Result<()> {
    if !path.exists() {
        let err = format!("{} file not found: {}", file_type, path.display());
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }
    Ok(())
}
