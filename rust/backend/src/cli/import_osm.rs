use crate::cli::import_common::{format_time, test_database_connection, truncate_tables};
use anyhow::{bail, Context, Result};
use colored::Colorize;
use reqwest::Client;
use sqlx::{PgConnection, Postgres, Transaction};
use std::fs::File;
use std::io::Write;
use std::time::{Duration, Instant};

use crate::cli::osm::addresses_import::process_addresses_data;
use crate::cli::osm::existing_data::{check_existing_osm_data, delete_existing_osm_data};
use crate::cli::osm::geojson::read_geojson_polygon;
use crate::cli::osm::overpass_queries::{
    build_addresses_query_by_relation_id, build_streets_query_by_relation_id,
};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::buildings_import::replace_osm_buildings;
use crate::db::openstreetmap::connection::{
    get_addresses_table, get_localized_tags_table, get_schema, get_streets_table,
};
use crate::db::openstreetmap::municipality_polygon::{
    build_addresses_query_by_polygons, build_streets_query_by_polygons,
    keep_streets_in_municipality, municipality_outer_rings,
};
use crate::db::openstreetmap::streets_import::{
    fetch_overpass, insert_streets, parse_streets, OVERPASS_USER_AGENT,
};

/// Options for importing OpenStreetMap data
pub struct ImportOsmOptions {
    pub relation_id: Option<String>,
    pub municipality_code: Option<i32>,
    pub geojson_polygon_file: Option<String>, // Path to a GeoJSON file containing a polygon
    pub import_streets: bool,
    pub import_addresses: bool,
    /// Replace the buildings of the municipality (see `replace_osm_buildings`), with `municipality_code`
    pub import_buildings: bool,
    pub batch_size: usize,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
    pub output_file: Option<String>,
    pub timeout: u64,
    /// Confirm the deletion of existing data without prompting (required when not a TTY)
    pub yes: bool,
}

/// Main function to import OpenStreetMap data
///
/// This function can import street and address data from OpenStreetMap using:
/// - An OSM relation ID
/// - A municipality code
/// - A GeoJSON polygon file
///
/// The Overpass API URL can be configured by setting the OVERPASS_API_URL
/// environment variable. If not set, it defaults to https://overpass-api.de/api/interpreter
pub async fn import_osm(options: ImportOsmOptions) -> Result<()> {
    if options.import_buildings && options.municipality_code.is_none() {
        bail!("The buildings are imported by municipality: --buildings needs --municipality-code");
    }
    let schema = get_schema();
    let tables = [
        get_streets_table(),
        get_addresses_table(),
        get_localized_tags_table(),
    ];
    println!("Using tables in schema {}: {}", schema, tables.join(" "));

    let db_pool = if options.skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
        None
    } else {
        println!("Establishing database connection...");
        let pool = get_shared_pool().await;
        test_database_connection(&pool, schema, &tables).await?;
        Some(pool)
    };

    // Start timer
    let start_time = Instant::now();

    // Create a HTTP client for making Overpass API requests
    let client = Client::builder()
        .timeout(Duration::from_secs(options.timeout))
        .user_agent(OVERPASS_USER_AGENT)
        .build()
        .context("Failed to create HTTP client")?;

    let (streets_query, addresses_query) = build_queries(&options).await?;

    // Fetch both payloads before deleting anything, so a failed Overpass request keeps the data
    let streets_response = if options.import_streets {
        println!("Fetching OpenStreetMap streets data...");
        Some(fetch_overpass(&client, &streets_query).await?)
    } else {
        None
    };
    let addresses_response = if options.import_addresses {
        println!("Fetching OpenStreetMap addresses data...");
        Some(fetch_overpass(&client, &addresses_query).await?)
    } else {
        None
    };

    // The data is replaced in one transaction, so a response which cannot be imported keeps it too
    let mut transaction = match &db_pool {
        Some(pool) if !options.dry_run => Some(
            pool.begin()
                .await
                .context("Failed to start database transaction")?,
        ),
        _ => None,
    };
    if let Some(transaction) = transaction.as_mut() {
        if !clear_existing_data(transaction, &options, schema, &tables).await? {
            println!("{}", "Import cancelled by user.".yellow());
            return Ok(());
        }
    }

    let output_file = |suffix: &str| {
        options
            .output_file
            .as_deref()
            .map(|file| format!("{}_{}.json", file, suffix))
    };
    // Processed and inserted records
    let (streets_processed, streets_inserted) = match streets_response {
        Some(response_text) => {
            process_streets_data(
                response_text,
                options.batch_size,
                transaction.as_mut(),
                output_file("streets"),
                options.municipality_code,
            )
            .await?
        }
        None => (0, 0),
    };
    let (addresses_processed, addresses_inserted) = match addresses_response {
        Some(response_text) => {
            process_addresses_data(
                response_text,
                options.batch_size,
                transaction.as_mut(),
                output_file("addresses"),
                options.municipality_code,
            )
            .await?
        }
        None => (0, 0),
    };
    if let Some(transaction) = transaction {
        transaction
            .commit()
            .await
            .context("Failed to commit transaction")?;
    }
    if options.import_buildings {
        import_buildings(&options).await?;
    }

    // Calculate and print statistics
    let elapsed_seconds = start_time.elapsed().as_secs_f64();
    let total_processed = streets_processed + addresses_processed;
    let total_inserted = streets_inserted + addresses_inserted;
    let records_per_second = if elapsed_seconds > 0.0 {
        total_processed as f64 / elapsed_seconds
    } else {
        0.0
    };

    println!("{}", "\nImport completed successfully!".green());
    if options.import_streets {
        println!(
            "Streets: {} processed, {} inserted",
            streets_processed.to_string().cyan(),
            streets_inserted.to_string().cyan()
        );
    }
    if options.import_addresses {
        println!(
            "Addresses: {} processed, {} inserted",
            addresses_processed.to_string().cyan(),
            addresses_inserted.to_string().cyan()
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

    // Summary file next to the output files, only when they are requested
    let Some(output_file) = &options.output_file else {
        return Ok(());
    };
    let summary_file_path = format!("{}.summary.log", output_file);
    let summary = |file: &mut File| -> std::io::Result<()> {
        writeln!(file, "OpenStreetMap Import Summary")?;
        writeln!(file, "===========================")?;
        if let Some(relation_id) = &options.relation_id {
            writeln!(file, "Relation ID: {}", relation_id)?;
        }
        if let Some(municipality_code) = &options.municipality_code {
            writeln!(file, "Municipality Code: {}", municipality_code)?;
        }
        if options.import_streets {
            writeln!(file, "Streets processed: {}", streets_processed)?;
            writeln!(file, "Streets inserted: {}", streets_inserted)?;
        }
        if options.import_addresses {
            writeln!(file, "Addresses processed: {}", addresses_processed)?;
            writeln!(file, "Addresses inserted: {}", addresses_inserted)?;
        }
        writeln!(file, "Total records processed: {}", total_processed)?;
        writeln!(file, "Total records inserted: {}", total_inserted)?;
        writeln!(file, "Time elapsed: {}", format_time(elapsed_seconds))?;
        writeln!(file, "Records per second: {:.2}", records_per_second)?;
        writeln!(file, "Import completed at: {}", chrono::Local::now())
    };
    match File::create(&summary_file_path).and_then(|mut file| summary(&mut file)) {
        Ok(()) => println!("Summary written to {}", summary_file_path),
        Err(e) => println!("Warning: Could not write summary file: {}", e),
    }

    Ok(())
}

/// Download and replace the buildings of the municipality, skipped in a dry run or without database
async fn import_buildings(options: &ImportOsmOptions) -> Result<()> {
    if options.dry_run || options.skip_db {
        println!("Buildings skipped: they are only imported in the database");
        return Ok(());
    }
    let municipality_code = options
        .municipality_code
        .context("The buildings are imported by municipality")?;
    println!("Fetching OpenStreetMap buildings data...");
    let stored = replace_osm_buildings(municipality_code).await?;
    println!("Buildings: {} stored", stored.to_string().cyan());
    Ok(())
}

/// Overpass queries of the streets and of the addresses of the area of the options: an OSM
/// relation, a municipality of our database or a GeoJSON polygon, in this order of precedence
async fn build_queries(options: &ImportOsmOptions) -> Result<(String, String)> {
    if let Some(relation_id) = &options.relation_id {
        println!("Using relation ID query for {}", relation_id);
        return Ok((
            build_streets_query_by_relation_id(relation_id),
            build_addresses_query_by_relation_id(relation_id),
        ));
    }
    if let Some(municipality_code) = options.municipality_code {
        // By the municipality boundary of our database, not by the OSM boundary
        println!("Using municipality code query for {}", municipality_code);
        let rings = municipality_outer_rings(municipality_code).await?;
        return Ok((
            build_streets_query_by_polygons(&rings),
            build_addresses_query_by_polygons(&rings),
        ));
    }
    let Some(geojson_file) = &options.geojson_polygon_file else {
        bail!("No relation ID, municipality code, or GeoJSON polygon file provided");
    };
    println!("Using GeoJSON polygon query from file: {}", geojson_file);
    let coordinates = read_geojson_polygon(geojson_file).context(format!(
        "Failed to read polygon from GeoJSON file: {}",
        geojson_file
    ))?;
    println!("Extracted polygon with {} points", coordinates.len());
    let polygons = [coordinates];
    Ok((
        build_streets_query_by_polygons(&polygons),
        build_addresses_query_by_polygons(&polygons),
    ))
}

/// Remove the data replaced by the import (the streets with their localized tags, and/or the
/// addresses): with `truncate`, that data of the municipality, or its tables without a municipality;
/// otherwise that data of the municipality, after the user confirms
///
/// * `conn` - Transaction of the import
///
/// Returns `false` when the user refuses to delete the existing data: the import is cancelled.
async fn clear_existing_data(
    conn: &mut PgConnection,
    options: &ImportOsmOptions,
    schema: &str,
    tables: &[&str],
) -> Result<bool> {
    let (streets, addresses) = (options.import_streets, options.import_addresses);
    match (options.municipality_code, options.truncate) {
        (Some(municipality_code), true) => {
            delete_existing_osm_data(conn, municipality_code, streets, addresses).await?;
        }
        (None, true) => {
            // The streets table and its localized tags, and/or the addresses table
            let imported: Vec<&str> = tables
                .iter()
                .copied()
                .filter(|table| {
                    if *table == get_addresses_table() {
                        addresses
                    } else {
                        streets
                    }
                })
                .collect();
            truncate_tables(conn, schema, &imported).await?;
        }
        (Some(municipality_code), false) => {
            let (all_streets, all_addresses) = check_existing_osm_data(municipality_code).await?;
            // Only the data replaced by the import is deleted
            let existing_streets = if streets { all_streets } else { 0 };
            let existing_addresses = if addresses { all_addresses } else { 0 };
            if existing_streets == 0 && existing_addresses == 0 {
                return Ok(true);
            }
            println!(
                "{}",
                format!(
                    "Found existing OSM data for municipality code {}: {} streets, {} addresses",
                    municipality_code.to_string().yellow(),
                    existing_streets.to_string().cyan(),
                    existing_addresses.to_string().cyan()
                )
                .yellow()
            );
            if !crate::utils::interactive::confirm(
                "Do you want to delete the existing data before importing new data?",
                options.yes,
            )? {
                return Ok(false);
            }
            println!(
                "Deleting existing OSM data for municipality code {}...",
                municipality_code.to_string().yellow()
            );
            delete_existing_osm_data(conn, municipality_code, streets, addresses).await?;
        }
        (None, false) => {}
    }
    Ok(true)
}

/// Process streets data from OSM Overpass API
///
/// * `transaction` - Transaction of the import, `None` to insert nothing in the database
async fn process_streets_data(
    response_text: String,
    batch_size: usize,
    transaction: Option<&mut Transaction<'_, Postgres>>,
    output_file: Option<String>,
    municipality_code: Option<i32>,
) -> Result<(usize, usize)> {
    // Add response size debug output
    println!("Streets response: received {} bytes", response_text.len());

    // Save to output file if requested
    if let Some(file_path) = output_file {
        if let Ok(mut file) = File::create(&file_path) {
            if let Err(e) = file.write_all(response_text.as_bytes()) {
                println!("Warning: Failed to write to output file: {}", e);
            } else {
                println!("Data saved to {}", file_path);
            }
        }
    }

    let mut streets = parse_streets(&response_text, municipality_code)?;
    if let Some(code) = municipality_code {
        streets = keep_streets_in_municipality(streets, code).await?;
    }
    println!("Found {} street ways with names", streets.len());

    let inserted = match transaction {
        Some(transaction) => insert_streets(transaction, &streets, batch_size).await?,
        None => 0,
    };

    Ok((streets.len(), inserted))
}
