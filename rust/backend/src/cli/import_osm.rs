use crate::cli::import_common::{format_time, test_database_connection, truncate_tables};
use anyhow::{Context, Result};
use colored::Colorize;
use reqwest::Client;
use sqlx::{Pool, Postgres};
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
    // Get schema and tables from environment
    let schema = get_schema().to_string();
    let streets_table = get_streets_table().to_string();
    let addresses_table = get_addresses_table().to_string();
    let localized_tags_table = get_localized_tags_table().to_string();

    // Print table info
    println!(
        "Using tables in schema {}: {} {} {}",
        schema, streets_table, addresses_table, localized_tags_table
    );

    // Skip DB operations if requested
    if options.skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    // Get database connection if not skipping DB operations
    let mut db_pool = None;

    if !options.skip_db {
        println!("Establishing database connection...");
        let pool = get_shared_pool(None).await;

        // Test database connection
        let tables: Vec<&str> = vec![
            streets_table.as_str(),
            addresses_table.as_str(),
            localized_tags_table.as_str(),
        ];

        test_database_connection(&pool, &schema, &tables).await?;

        db_pool = Some(pool);
    }

    // Start timer
    let start_time = Instant::now();

    // Create a HTTP client for making Overpass API requests
    let client = Client::builder()
        .timeout(Duration::from_secs(options.timeout))
        .user_agent(OVERPASS_USER_AGENT)
        .build()
        .context("Failed to create HTTP client")?;

    // Determine which Overpass query to use
    let (streets_query, addresses_query) = if let Some(relation_id) = &options.relation_id {
        // Use relation ID query
        println!("Using relation ID query for {}", relation_id);
        (
            build_streets_query_by_relation_id(relation_id),
            build_addresses_query_by_relation_id(relation_id),
        )
    } else if let Some(municipality_code) = options.municipality_code {
        // By the municipality boundary of our database, not by the OSM boundary
        println!("Using municipality code query for {}", municipality_code);
        let rings = municipality_outer_rings(municipality_code).await?;
        (
            build_streets_query_by_polygons(&rings),
            build_addresses_query_by_polygons(&rings),
        )
    } else if let Some(geojson_file) = &options.geojson_polygon_file {
        // Use GeoJSON polygon query
        println!("Using GeoJSON polygon query from file: {}", geojson_file);

        // Read polygon from GeoJSON file
        let coordinates = read_geojson_polygon(geojson_file).context(format!(
            "Failed to read polygon from GeoJSON file: {}",
            geojson_file
        ))?;

        println!("Extracted polygon with {} points", coordinates.len());
        (
            build_streets_query_by_polygons(std::slice::from_ref(&coordinates)),
            build_addresses_query_by_polygons(&[coordinates]),
        )
    } else {
        return Err(anyhow::anyhow!(
            "No relation ID, municipality code, or GeoJSON polygon file provided"
        ));
    };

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

    if let Some(pool) = db_pool.as_ref() {
        let tables: Vec<&str> = vec![
            streets_table.as_str(),
            addresses_table.as_str(),
            localized_tags_table.as_str(),
        ];
        // Check for existing data if using municipality code
        if let Some(municipality_code) = options.municipality_code {
            if !options.truncate && !options.dry_run {
                let (existing_streets, existing_addresses) =
                    check_existing_osm_data(municipality_code).await?;

                if existing_streets > 0 || existing_addresses > 0 {
                    println!(
                        "{}",
                        format!(
                            "Found existing OSM data for municipality code {}: {} streets, {} addresses",
                            municipality_code.to_string().yellow(),
                            existing_streets.to_string().cyan(),
                            existing_addresses.to_string().cyan()
                        ).yellow()
                    );

                    let should_delete = crate::utils::interactive::confirm(
                        "Do you want to delete the existing data before importing new data?",
                        options.yes,
                    )?;

                    if should_delete {
                        println!(
                            "Deleting existing OSM data for municipality code {}...",
                            municipality_code.to_string().yellow()
                        );
                        delete_existing_osm_data(municipality_code).await?;
                    } else {
                        println!("{}", "Import cancelled by user.".yellow());
                        return Ok(());
                    }
                }
            }
        }

        // Truncate tables if requested
        if options.truncate && !options.dry_run {
            if let Some(municipality_code) = options.municipality_code {
                // Municipality-specific deletion (delete only data for this municipality)
                delete_existing_osm_data(municipality_code).await?;
            } else {
                // Global truncation (clear entire tables)
                truncate_tables(pool, &schema, &tables).await?;
            }
        }
    }

    // Process streets
    let mut streets_processed = 0;
    let mut streets_inserted = 0;

    if let Some(response_text) = streets_response {
        let (processed, inserted) = process_streets_data(
            response_text,
            options.batch_size,
            options.dry_run || options.skip_db,
            db_pool.as_ref(),
            options
                .output_file
                .as_deref()
                .map(|f| format!("{}_streets.json", f)),
            options.municipality_code,
        )
        .await?;

        streets_processed = processed;
        streets_inserted = inserted;
    }

    // Process addresses
    let mut addresses_processed = 0;
    let mut addresses_inserted = 0;

    if let Some(response_text) = addresses_response {
        let (processed, inserted) = process_addresses_data(
            response_text,
            options.batch_size,
            options.dry_run || options.skip_db,
            &addresses_table,
            &schema,
            db_pool.as_ref(),
            options
                .output_file
                .as_ref()
                .map(|f| format!("{}_addresses.json", f)),
            options.municipality_code,
        )
        .await?;

        addresses_processed = processed;
        addresses_inserted = inserted;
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

    if let Ok(mut file) = std::fs::File::create(&summary_file_path) {
        writeln!(file, "OpenStreetMap Import Summary").ok();
        writeln!(file, "===========================").ok();
        if let Some(relation_id) = &options.relation_id {
            writeln!(file, "Relation ID: {}", relation_id).ok();
        }

        if let Some(municipality_code) = &options.municipality_code {
            writeln!(file, "Municipality Code: {}", municipality_code).ok();
        }
        if options.import_streets {
            writeln!(file, "Streets processed: {}", streets_processed).ok();
            writeln!(file, "Streets inserted: {}", streets_inserted).ok();
        }
        if options.import_addresses {
            writeln!(file, "Addresses processed: {}", addresses_processed).ok();
            writeln!(file, "Addresses inserted: {}", addresses_inserted).ok();
        }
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

/// Process streets data from OSM Overpass API
async fn process_streets_data(
    response_text: String,
    batch_size: usize,
    dry_run: bool,
    pool: Option<&Pool<Postgres>>,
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

    let mut inserted = 0;
    if let (false, Some(pool)) = (dry_run, pool) {
        let mut transaction = pool
            .begin()
            .await
            .context("Failed to start database transaction")?;
        inserted = insert_streets(&mut transaction, &streets, batch_size).await?;
        transaction
            .commit()
            .await
            .context("Failed to commit transaction")?;
    }

    Ok((streets.len(), inserted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_time() {
        assert_eq!(format_time(0.0), "00:00:00");
        assert_eq!(format_time(3661.5), "01:01:01");
        assert_eq!(format_time(7322.0), "02:02:02");
    }

    #[test]
    fn test_import_osm_options() {
        let options = ImportOsmOptions {
            relation_id: Some("12345".to_string()),
            municipality_code: None,
            geojson_polygon_file: None,
            import_streets: true,
            import_addresses: false,
            batch_size: 1000,
            dry_run: false,
            truncate: false,
            skip_db: false,
            output_file: None,
            timeout: 120,
            yes: false,
        };

        assert_eq!(options.relation_id, Some("12345".to_string()));
        assert!(options.import_streets);
        assert!(!options.import_addresses);
        assert_eq!(options.batch_size, 1000);
        assert_eq!(options.timeout, 120);
    }
}
