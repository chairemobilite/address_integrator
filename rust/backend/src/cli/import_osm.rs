use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use serde_json::{self, Value};
use shared::types::openstreetmap_addresses::{
    DbOpenStreetMapAddressRecord, DbOpenStreetMapAddressRecordGeogAsText,
};
use shared::types::openstreetmap_streets::{
    DbOpenStreetMapStreetRecord, DbOpenStreetMapStreetRecordGeogAsText,
};
use sqlx::{Pool, Postgres, Row, Transaction};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::time::{Duration, Instant};
use url;

use crate::db::openstreetmap::connection::{
    get_addresses_table, get_localized_tags_table, get_pool, get_schema, get_streets_table,
};
use shared::config;

/// Options for importing OpenStreetMap data
pub struct ImportOsmOptions {
    pub relation_id: Option<String>,
    pub municipality_code: Option<String>,
    pub geojson_polygon_file: Option<String>, // Path to a GeoJSON file containing a polygon
    pub import_streets: bool,
    pub import_addresses: bool,
    pub batch_size: usize,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
    pub output_file: Option<String>,
    pub timeout: u64,
}

/// Check if OSM data already exists for a municipality code
pub async fn check_existing_osm_data(municipality_code: &str) -> Result<(usize, usize)> {
    let pool = get_pool().await;
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();

    // Count existing streets
    let streets_query = format!(
        r#"
        SELECT COUNT(*) as count
        FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, streets_table
    );

    let streets_count: i64 = sqlx::query_scalar(&streets_query)
        .bind(municipality_code)
        .fetch_one(pool)
        .await?;

    // Count existing addresses
    let addresses_query = format!(
        r#"
        SELECT COUNT(*) as count
        FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, addresses_table
    );

    let addresses_count: i64 = sqlx::query_scalar(&addresses_query)
        .bind(municipality_code)
        .fetch_one(pool)
        .await?;

    Ok((streets_count as usize, addresses_count as usize))
}

/// Delete existing OSM data for a municipality code
pub async fn delete_existing_osm_data(municipality_code: &str) -> Result<(usize, usize)> {
    let pool = get_pool().await;
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();
    let localized_tags_table = get_localized_tags_table();

    let mut transaction = pool.begin().await?;

    // Delete localized tags for streets that belong to this municipality
    let localized_tags_query = format!(
        r#"
        DELETE FROM "{}"."{}" 
        WHERE street_id IN (
            SELECT id FROM "{}"."{}" 
            WHERE municipality_code = $1
        )
        "#,
        schema, localized_tags_table, schema, streets_table
    );

    let localized_tags_deleted = sqlx::query(&localized_tags_query)
        .bind(municipality_code)
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Delete streets
    let streets_query = format!(
        r#"
        DELETE FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, streets_table
    );

    let streets_deleted = sqlx::query(&streets_query)
        .bind(municipality_code)
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Delete addresses
    let addresses_query = format!(
        r#"
        DELETE FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, addresses_table
    );

    let addresses_deleted = sqlx::query(&addresses_query)
        .bind(municipality_code)
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    transaction.commit().await?;

    println!(
        "Deleted {} streets, {} addresses, and {} localized tags for municipality code {}",
        streets_deleted.to_string().green(),
        addresses_deleted.to_string().green(),
        localized_tags_deleted.to_string().green(),
        municipality_code.yellow()
    );

    Ok((streets_deleted as usize, addresses_deleted as usize))
}

/// Prompt user for confirmation
fn prompt_user_confirmation(message: &str) -> Result<bool> {
    use std::io::{self, Write};

    print!("{} (y/N): ", message);
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    let input = input.trim().to_lowercase();
    Ok(input == "y" || input == "yes")
}

/// Main function to import OpenStreetMap data
///
/// This function can import street and address data from OpenStreetMap using:
/// - An OSM relation ID
/// - A municipality name (optionally with an OSM relation ID)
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

    // Print environment variable debug info
    println!("=== ENVIRONMENT VARIABLES DEBUG ===");
    println!(
        "DB_OPENSTREETMAP_SCHEMA: {}",
        config::get_env_value("DB_OPENSTREETMAP_SCHEMA", "public")
    );
    println!(
        "DB_OPENSTREETMAP_TABLE_STREETS: {}",
        config::get_env_value("DB_OPENSTREETMAP_TABLE_STREETS", "openstreetmap_streets")
    );
    println!(
        "DB_OPENSTREETMAP_TABLE_ADDRESSES: {}",
        config::get_env_value(
            "DB_OPENSTREETMAP_TABLE_ADDRESSES",
            "openstreetmap_addresses"
        )
    );
    println!(
        "DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS: {}",
        config::get_env_value(
            "DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS",
            "openstreetmap_localized_tags"
        )
    );
    println!("====================================");

    // Skip DB operations if requested
    if options.skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    // Get database connection if not skipping DB operations
    let mut db_pool = None;

    if !options.skip_db {
        println!("Establishing database connection...");
        let pool = get_pool().await;

        // Test database connection
        let tables: Vec<&str> = vec![
            streets_table.as_str(),
            addresses_table.as_str(),
            localized_tags_table.as_str(),
        ];

        test_database_connection(pool, &schema, &tables).await?;

        // Check for existing data if using municipality code
        if let Some(municipality_code) = &options.municipality_code {
            if !options.truncate && !options.dry_run {
                let (existing_streets, existing_addresses) =
                    check_existing_osm_data(municipality_code).await?;

                if existing_streets > 0 || existing_addresses > 0 {
                    println!(
                        "{}",
                        format!(
                            "Found existing OSM data for municipality code {}: {} streets, {} addresses",
                            municipality_code.yellow(),
                            existing_streets.to_string().cyan(),
                            existing_addresses.to_string().cyan()
                        ).yellow()
                    );

                    let should_delete = prompt_user_confirmation(
                        "Do you want to delete the existing data before importing new data?",
                    )?;

                    if should_delete {
                        println!(
                            "Deleting existing OSM data for municipality code {}...",
                            municipality_code.yellow()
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
            truncate_tables(pool, &schema, &tables).await?;
        }

        db_pool = Some(pool);
    }

    // Start timer
    let start_time = Instant::now();

    // Create a HTTP client for making Overpass API requests
    let client = Client::builder()
        .timeout(Duration::from_secs(options.timeout))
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
    } else if let Some(municipality_code) = &options.municipality_code {
        // Use municipality code query
        println!("Using municipality code query for {}", municipality_code);
        (
            build_streets_query_by_municipality_code(municipality_code),
            build_addresses_query_by_municipality_code(municipality_code),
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
            build_streets_query_by_polygon(&coordinates),
            build_addresses_query_by_polygon(&coordinates),
        )
    } else {
        return Err(anyhow::anyhow!(
            "No relation ID, municipality code, or GeoJSON polygon file provided"
        ));
    };

    // Process streets
    let mut streets_processed = 0;
    let mut streets_inserted = 0;

    if options.import_streets {
        println!("Fetching OpenStreetMap streets data...");
        let streets_url = build_overpass_url(&streets_query);

        let (processed, inserted) = process_streets_data(
            &client,
            &streets_url,
            options.batch_size,
            options.dry_run || options.skip_db,
            &streets_table,
            &localized_tags_table,
            &schema,
            db_pool.as_deref(),
            options
                .output_file
                .as_deref()
                .map(|f| format!("{}_streets.json", f)),
            options.municipality_code.as_deref(),
        )
        .await?;

        streets_processed = processed;
        streets_inserted = inserted;
    }

    // Process addresses
    let mut addresses_processed = 0;
    let mut addresses_inserted = 0;

    if options.import_addresses {
        println!("Fetching OpenStreetMap addresses data...");
        let addresses_url = build_overpass_url(&addresses_query);

        let (processed, inserted) = process_addresses_data(
            &client,
            &addresses_url,
            options.batch_size,
            options.dry_run || options.skip_db,
            &addresses_table,
            &schema,
            db_pool.as_deref(),
            options
                .output_file
                .as_ref()
                .map(|f| format!("{}_addresses.json", f)),
            options.municipality_code.as_deref(),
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

    // Create a summary file
    let summary_file_path = options
        .output_file
        .clone()
        .unwrap_or_else(|| "osm_import".to_string());
    let summary_file_path = format!("{}.summary.log", summary_file_path);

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

/// Test the database connection and verify tables exist
async fn test_database_connection(
    pool: &Pool<Postgres>,
    schema: &str,
    tables: &[&str],
) -> Result<()> {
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
                let db_info = sqlx::query_scalar::<_, String>("SELECT current_database()")
                    .fetch_optional(pool)
                    .await;

                match db_info {
                    Ok(Some(info)) => println!("Connected to database: {}", info),
                    Ok(None) => println!("Connected but couldn't determine database name"),
                    Err(e) => println!("Error getting database info: {}", e),
                }

                // Get current schema
                let schema_info = sqlx::query_scalar::<_, String>("SELECT current_schema()")
                    .fetch_optional(pool)
                    .await;

                match schema_info {
                    Ok(Some(info)) => println!("Current schema: {}", info),
                    Ok(None) => println!("Could not determine current schema"),
                    Err(e) => println!("Error getting schema info: {}", e),
                }

                // Test all tables exist
                for table_name in tables {
                    println!("Testing if table {}.{} exists...", schema, table_name);
                    let query = format!(
                        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = '{}' AND table_name = '{}'",
                        schema, table_name
                    );

                    match tokio::time::timeout(
                        Duration::from_secs(5),
                        sqlx::query_scalar::<_, i64>(&query).fetch_one(pool),
                    )
                    .await
                    {
                        Ok(result) => match result {
                            Ok(count) => {
                                if count > 0 {
                                    println!("✓ Table {}.{} exists", schema, table_name);
                                } else {
                                    println!("✗ Table {}.{} does not exist", schema, table_name);

                                    // Let's see what tables do exist in this schema
                                    println!(
                                        "Checking what tables exist in schema '{}'...",
                                        schema
                                    );
                                    let existing_tables_query = format!(
                                        "SELECT table_name FROM information_schema.tables WHERE table_schema = '{}' ORDER BY table_name",
                                        schema
                                    );

                                    match sqlx::query_scalar::<_, String>(&existing_tables_query)
                                        .fetch_all(pool)
                                        .await
                                    {
                                        Ok(existing_tables) => {
                                            if existing_tables.is_empty() {
                                                println!("No tables found in schema '{}'", schema);
                                            } else {
                                                println!(
                                                    "Tables found in schema '{}': {:?}",
                                                    schema, existing_tables
                                                );
                                            }
                                        }
                                        Err(e) => println!("Error checking existing tables: {}", e),
                                    }

                                    let err =
                                        format!("Table {}.{} does not exist", schema, table_name);
                                    println!("{}", err.red());
                                    return Err(anyhow::anyhow!(err));
                                }
                            }
                            Err(e) => {
                                let err = format!(
                                    "Failed to check if table {}.{} exists: {}",
                                    schema, table_name, e
                                );
                                println!("{}", err.red());
                                return Err(anyhow::anyhow!(err));
                            }
                        },
                        Err(_) => {
                            let err = "Table existence check timed out after 5 seconds".to_string();
                            println!("{}", err.red());
                            return Err(anyhow::anyhow!(err));
                        }
                    }
                }
                Ok(())
            }
            Err(e) => {
                let err = format!("Database connection test failed: {}", e);
                println!("{}", err.red());
                Err(anyhow::anyhow!(err))
            }
        },
        Err(_) => {
            let err = "Database connection test timed out after 5 seconds".to_string();
            println!("{}", err.red());
            Err(anyhow::anyhow!(err))
        }
    }
}

/// Truncate the specified tables
async fn truncate_tables(pool: &Pool<Postgres>, schema: &str, tables: &[&str]) -> Result<()> {
    println!(
        "{}",
        format!("Truncating {} tables as requested", tables.len()).red()
    );

    let mut query = "TRUNCATE TABLE ".to_string();
    for (i, table) in tables.iter().enumerate() {
        if i > 0 {
            query.push_str(", ");
        }
        query.push_str(&format!(
            "\"{}\".\"{}\"{}",
            schema,
            table,
            if i == tables.len() - 1 {
                " CASCADE"
            } else {
                ""
            }
        ));
    }

    // Print the actual SQL query for debugging
    println!("Executing SQL: {}", query);

    match tokio::time::timeout(Duration::from_secs(30), sqlx::query(&query).execute(pool)).await {
        Ok(result) => match result {
            Ok(_) => {
                println!("Tables truncated successfully");
                Ok(())
            }
            Err(e) => {
                let err = format!("Failed to truncate tables: {}", e);
                println!("{}", err.red());
                Err(anyhow::anyhow!(err))
            }
        },
        Err(_) => {
            let err = "Truncate operation timed out after 30 seconds".to_string();
            println!("{}", err.red());
            Err(anyhow::anyhow!(err))
        }
    }
}

/// Build an Overpass URL from a query
fn build_overpass_url(query: &str) -> String {
    // Get the base URL from environment variable, or use default if not set
    let base_url = config::get_env_value(
        "OVERPASS_API_URL",
        "https://overpass-api.de/api/interpreter",
    );

    let escaped_query = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
    format!("{}?data={}", base_url, escaped_query)
}

/// Build an Overpass query to get streets by relation ID
fn build_streets_query_by_relation_id(relation_id: &str) -> String {
    format!(
        r#"[out:json];
rel({});
map_to_area->.municipality;
(way(area.municipality)["highway"~"motorway|motorway_link|trunk|trunk_link|primary|primary_link|tertiary|tertiary_link|secondary|secondary_link|residential|unclassified|service|track|construction|pedestrian|living_street"]["name"];);
out body; >; out body;"#,
        relation_id
    )
}

/// Build an Overpass query to get addresses by relation ID
fn build_addresses_query_by_relation_id(relation_id: &str) -> String {
    format!(
        r#"[out:json];
rel({});
map_to_area->.municipality;
(
  // Nodes with entrance tag
  node(area.municipality)["entrance"]["addr:housenumber"]["addr:street"];
  // Nodes with routing:entrance tag
  node(area.municipality)["routing:entrance"]["addr:housenumber"]["addr:street"];
);
out body; >; out body;"#,
        relation_id
    )
}

/// Build an Overpass query to get streets by municipality code
fn build_streets_query_by_municipality_code(code: &str) -> String {
    format!(
        r#"[out:json];
relation['admin_level'='8']['ref:qc'="{}"];
map_to_area->.municipality;
(
  way(area.municipality)["highway"~"motorway|motorway_link|trunk|trunk_link|primary|primary_link|tertiary|tertiary_link|secondary|secondary_link|residential|unclassified|service|track|construction|pedestrian|living_street"]["name"];
);
out body; >; out body;"#,
        code
    )
}

/// Build an Overpass query to get addresses by municipality code
fn build_addresses_query_by_municipality_code(code: &str) -> String {
    format!(
        r#"[out:json];
relation['admin_level'='8']['ref:qc'="{}"];
map_to_area->.municipality;
(
  // Nodes with entrance tag
  node(area.municipality)["entrance"]["addr:housenumber"]["addr:street"];
  // Nodes with routing:entrance tag
  node(area.municipality)["routing:entrance"]["addr:housenumber"]["addr:street"];
);
out body; >; out body;"#,
        code
    )
}

/// Format time in hours:minutes:seconds
fn format_time(seconds: f64) -> String {
    let hours = (seconds / 3600.0).floor() as u32;
    let minutes = ((seconds % 3600.0) / 60.0).floor() as u32;
    let secs = (seconds % 60.0) as u32;
    format!("{:02}:{:02}:{:02}", hours, minutes, secs)
}

/// Create a progress bar
fn create_progress_bar(total: u64, message: &str) -> ProgressBar {
    let progress_bar = ProgressBar::new(total);
    progress_bar.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{bar:40.cyan/blue}] {percent}% | ETA: {eta} | {pos}/{len} {msg}",
            )
            .expect("Invalid progress bar template")
            .progress_chars("=> "),
    );
    progress_bar.set_message(message.to_string());
    progress_bar.enable_steady_tick(Duration::from_millis(100));
    progress_bar
}

/// Process streets data from OSM Overpass API
async fn process_streets_data(
    client: &Client,
    url: &str,
    batch_size: usize,
    dry_run: bool,
    streets_table: &str,
    localized_tags_table: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
    output_file: Option<String>,
    municipality_code: Option<&str>,
) -> Result<(usize, usize)> {
    // Fetch data from Overpass API
    let response = client
        .get(url)
        .send()
        .await
        .context("Failed to send request to Overpass API")?;

    // Check if the request was successful
    if !response.status().is_success() {
        let error_body = response
            .text()
            .await
            .unwrap_or_else(|_| "Could not read error response".to_string());
        return Err(anyhow::anyhow!(
            "Overpass API request failed: {}",
            error_body
        ));
    }

    // Parse the response as JSON
    let response_text = response
        .text()
        .await
        .context("Failed to read Overpass API response")?;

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

    let response_json: serde_json::Value = serde_json::from_str(&response_text)
        .context("Failed to parse Overpass API response as JSON")?;

    // Extract elements from the JSON
    let elements = response_json["elements"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("No elements found in Overpass API response"))?;

    println!("Found {} OSM elements in response", elements.len());

    // Extract ways (streets)
    let streets: Vec<&serde_json::Value> = elements
        .iter()
        .filter(|e| e["type"].as_str().unwrap_or("") == "way" && e["tags"]["name"].is_string())
        .collect();

    println!("Found {} street ways with names", streets.len());

    // Extract nodes
    let nodes: HashMap<i64, (f64, f64)> = elements
        .iter()
        .filter(|e| e["type"].as_str().unwrap_or("") == "node")
        .filter_map(|node| {
            let id = node["id"].as_i64()?;
            let lat = node["lat"].as_f64()?;
            let lon = node["lon"].as_f64()?;
            Some((id, (lat, lon)))
        })
        .collect();

    println!("Found {} nodes for geometry construction", nodes.len());

    // Create a progress bar
    let progress_bar = create_progress_bar(streets.len() as u64, "Processing streets");

    // Process streets
    let mut total_processed = 0;
    let mut total_inserted = 0;
    let mut db_records: Vec<DbOpenStreetMapStreetRecordGeogAsText> = Vec::new();
    let mut localized_tags: Vec<(i32, String, String, String)> = Vec::new(); // (street_id, language, tag, value)

    // Begin database transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(
                p.begin()
                    .await
                    .context("Failed to start database transaction")?,
            )
        } else {
            None
        }
    } else {
        None
    };

    // Track inserted street IDs for localized tags
    let mut inserted_street_ids: HashMap<String, i32> = HashMap::new();

    for (i, street) in streets.iter().enumerate() {
        // Update progress
        progress_bar.set_position(i as u64 + 1);

        // Extract street data
        let osm_id = format!("way/{}", street["id"].as_i64().unwrap_or(0));
        let element_id = street["id"].as_i64().unwrap_or(0);
        let tags = &street["tags"];

        // Create DB record
        let db_record = DbOpenStreetMapStreetRecord {
            osm_id: osm_id.clone(),
            element_type: "way".to_string(),
            element_id,
            municipality_code: municipality_code.map(|s| s.to_string()),
            highway: tags["highway"].as_str().map(|s| s.to_string()),
            name: tags["name"].as_str().map(|s| s.to_string()),
            name_left: tags["name:left"].as_str().map(|s| s.to_string()),
            name_right: tags["name:right"].as_str().map(|s| s.to_string()),
            int_name: tags["int_name"].as_str().map(|s| s.to_string()),
            loc_name: tags["loc_name"].as_str().map(|s| s.to_string()),
            nat_name: tags["nat_name"].as_str().map(|s| s.to_string()),
            official_name: tags["official_name"].as_str().map(|s| s.to_string()),
            old_name: tags["old_name"].as_str().map(|s| s.to_string()),
            ref_name: tags["ref"].as_str().map(|s| s.to_string()),
            reg_name: tags["reg_name"].as_str().map(|s| s.to_string()),
            short_name: tags["short_name"].as_str().map(|s| s.to_string()),
            sorting_name: tags["sorting_name"].as_str().map(|s| s.to_string()),
            alt_name: tags["alt_name"].as_str().map(|s| s.to_string()),
            nickname: tags["nickname"].as_str().map(|s| s.to_string()),
            proposed_name: tags["proposed:name"].as_str().map(|s| s.to_string()),
        };

        // Extract node references for geometry
        let node_refs = match street["nodes"].as_array() {
            Some(array) => array,
            None => {
                static EMPTY: &[serde_json::Value] = &[];
                EMPTY
            }
        };
        let points: Vec<(f64, f64)> = node_refs
            .iter()
            .filter_map(|node_id| {
                let id = node_id.as_i64()?;
                nodes.get(&id).copied()
            })
            .collect();

        // Create geometry as WKT
        let geog = if !points.is_empty() {
            let wkt = format!(
                "LINESTRING({})",
                points
                    .iter()
                    .map(|(lon, lat)| format!("{} {}", lon, lat))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            Some(wkt)
        } else {
            None
        };

        // Create record with geography
        let street_record = DbOpenStreetMapStreetRecordGeogAsText {
            base: db_record,
            geog,
        };

        // Add to batch
        db_records.push(street_record);
        total_processed += 1;

        // Extract localized name tags - look for any tags with language codes like "name:fr", "old_name:en", etc.
        if !dry_run && transaction.is_some() {
            for (key, value) in tags.as_object().unwrap_or(&serde_json::Map::new()) {
                // Check if this is a localized tag (e.g., "name:fr", "old_name:en")
                if let Some(tag_parts) = key.split_once(':') {
                    let tag_type = tag_parts.0;
                    let language = tag_parts.1;

                    // We want any tag with a language code
                    if language.len() == 2 && value.is_string() {
                        localized_tags.push((
                            element_id as i32, // We'll replace this with actual street_id after insertion
                            language.to_string(),
                            tag_type.to_string(),
                            value.as_str().unwrap_or("").to_string(),
                        ));
                    }
                }
            }
        }

        // Insert batch if needed
        if db_records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    let inserted =
                        insert_streets_batch(&mut db_records, streets_table, schema, tx).await?;
                    total_inserted += inserted;
                }
            }
            db_records.clear();
        }
    }

    // Insert any remaining records
    if !db_records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            let inserted = insert_streets_batch(&mut db_records, streets_table, schema, tx).await?;
            total_inserted += inserted;
        }
    }

    // Get street IDs for localized tags
    if !localized_tags.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            // Query for the street IDs using the OSM IDs
            let query = format!(
                "SELECT id, osm_id FROM \"{}\".\"{}\"",
                schema, streets_table
            );

            let rows = sqlx::query(&query)
                .fetch_all(&mut **tx)
                .await
                .context("Failed to query street IDs")?;

            // Create mapping from osm_id to database id
            for row in rows {
                let id: i32 = row.get("id");
                let osm_id: String = row.get("osm_id");
                inserted_street_ids.insert(osm_id, id);
            }

            // Now insert the localized tags, replacing the element_id with the actual street_id
            for batch in localized_tags.chunks(batch_size) {
                let mut tag_query = format!(
                    "INSERT INTO \"{}\".\"{}\" (street_id, language, tag, value) VALUES ",
                    schema, localized_tags_table
                );

                let mut values = Vec::new();
                let mut street_ids = Vec::new();
                let mut langs = Vec::new();
                let mut tags = Vec::new();
                let mut vals = Vec::new();
                let mut param_index = 1;

                for (element_id, language, tag, value) in batch {
                    // Create the osm_id to look up the street_id
                    let osm_id = format!("way/{}", element_id);

                    // Skip if we couldn't find the street_id
                    if let Some(street_id) = inserted_street_ids.get(&osm_id) {
                        values.push(format!(
                            "(${}, ${}, ${}, ${})",
                            param_index,
                            param_index + 1,
                            param_index + 2,
                            param_index + 3
                        ));

                        street_ids.push(*street_id);
                        langs.push(language.clone());
                        tags.push(tag.clone());
                        vals.push(value.clone());

                        param_index += 4;
                    }
                }

                if !values.is_empty() {
                    tag_query.push_str(&values.join(", "));
                    tag_query.push_str(" ON CONFLICT (street_id, language, tag) DO UPDATE SET value = EXCLUDED.value, updated_at = NOW()");

                    let mut query = sqlx::query(&tag_query);

                    // Bind parameters in correct order
                    for i in 0..street_ids.len() {
                        query = query.bind(street_ids[i]);
                        query = query.bind(&langs[i]);
                        query = query.bind(&tags[i]);
                        query = query.bind(&vals[i]);
                    }

                    query
                        .execute(&mut **tx)
                        .await
                        .context("Failed to insert localized tags")?;
                }
            }
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    // Finish progress bar
    progress_bar.finish_with_message(format!("Processed {} streets", total_processed));

    Ok((total_processed, total_inserted))
}

/// Insert a batch of streets records
async fn insert_streets_batch(
    records: &mut Vec<DbOpenStreetMapStreetRecordGeogAsText>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Create a multi-row insert query
    let mut query_builder = format!("INSERT INTO \"{}\".\"{}\"", schema, table_name);
    query_builder
        .push_str(" (osm_id, element_type, element_id, municipality_code, highway, name, name_left, name_right, ");
    query_builder
        .push_str("int_name, loc_name, nat_name, official_name, old_name, ref_name, reg_name, ");
    query_builder
        .push_str("short_name, sorting_name, alt_name, nickname, proposed_name, geog) VALUES ");

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..records.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ST_GeomFromText(${}, 4326))",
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
            param_index + 15,
            param_index + 16,
            param_index + 17,
            param_index + 18,
            param_index + 19,
            param_index + 20,
        );
        value_placeholders.push(placeholders);
        param_index += 21;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Add on conflict clause to avoid duplicate OSM IDs
    // Only update if at least one field has changed
    query_builder.push_str(" ON CONFLICT (osm_id) DO UPDATE SET ");
    query_builder.push_str("municipality_code = EXCLUDED.municipality_code, ");
    query_builder.push_str("highway = EXCLUDED.highway, ");
    query_builder.push_str("name = EXCLUDED.name, ");
    query_builder.push_str("name_left = EXCLUDED.name_left, ");
    query_builder.push_str("name_right = EXCLUDED.name_right, ");
    query_builder.push_str("int_name = EXCLUDED.int_name, ");
    query_builder.push_str("loc_name = EXCLUDED.loc_name, ");
    query_builder.push_str("nat_name = EXCLUDED.nat_name, ");
    query_builder.push_str("official_name = EXCLUDED.official_name, ");
    query_builder.push_str("old_name = EXCLUDED.old_name, ");
    query_builder.push_str("ref_name = EXCLUDED.ref_name, ");
    query_builder.push_str("reg_name = EXCLUDED.reg_name, ");
    query_builder.push_str("short_name = EXCLUDED.short_name, ");
    query_builder.push_str("sorting_name = EXCLUDED.sorting_name, ");
    query_builder.push_str("alt_name = EXCLUDED.alt_name, ");
    query_builder.push_str("nickname = EXCLUDED.nickname, ");
    query_builder.push_str("proposed_name = EXCLUDED.proposed_name, ");
    query_builder.push_str("geog = EXCLUDED.geog, ");
    query_builder.push_str("updated_at = NOW() ");

    // Only update if at least one field is different
    query_builder.push_str("WHERE ");
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".municipality_code, '') IS DISTINCT FROM COALESCE(EXCLUDED.municipality_code, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".highway, '') IS DISTINCT FROM COALESCE(EXCLUDED.highway, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".name, '') IS DISTINCT FROM COALESCE(EXCLUDED.name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".name_left, '') IS DISTINCT FROM COALESCE(EXCLUDED.name_left, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".name_right, '') IS DISTINCT FROM COALESCE(EXCLUDED.name_right, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".int_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.int_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".loc_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.loc_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".nat_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.nat_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!("COALESCE(\"{}\".official_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.official_name, '') OR ", table_name));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".old_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.old_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".ref_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.ref_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".reg_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.reg_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".short_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.short_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!("COALESCE(\"{}\".sorting_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.sorting_name, '') OR ", table_name));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".alt_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.alt_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".nickname, '') IS DISTINCT FROM COALESCE(EXCLUDED.nickname, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!("COALESCE(\"{}\".proposed_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.proposed_name, '') OR ", table_name));
    query_builder.push_str(&format!(
        "NOT ST_Equals(\"{}\".geog::geometry, EXCLUDED.geog::geometry)",
        table_name
    ));

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for record in records.iter() {
        query = query
            .bind(&record.base.osm_id)
            .bind(&record.base.element_type)
            .bind(record.base.element_id)
            .bind(&record.base.municipality_code)
            .bind(&record.base.highway)
            .bind(&record.base.name)
            .bind(&record.base.name_left)
            .bind(&record.base.name_right)
            .bind(&record.base.int_name)
            .bind(&record.base.loc_name)
            .bind(&record.base.nat_name)
            .bind(&record.base.official_name)
            .bind(&record.base.old_name)
            .bind(&record.base.ref_name)
            .bind(&record.base.reg_name)
            .bind(&record.base.short_name)
            .bind(&record.base.sorting_name)
            .bind(&record.base.alt_name)
            .bind(&record.base.nickname)
            .bind(&record.base.proposed_name)
            .bind(&record.geog);
    }

    let result = query.execute(&mut **transaction).await?;
    let inserted = result.rows_affected() as usize;

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

/// Process addresses data from OSM Overpass API
async fn process_addresses_data(
    client: &Client,
    url: &str,
    batch_size: usize,
    dry_run: bool,
    addresses_table: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
    output_file: Option<String>,
    municipality_code: Option<&str>,
) -> Result<(usize, usize)> {
    // Format output paths at the beginning to avoid ownership issues
    let data_output_path = output_file.clone();
    let error_log_path = output_file.map(|path| format!("{}_errors.log", path));

    // Fetch data from Overpass API
    let response = client
        .get(url)
        .send()
        .await
        .context("Failed to send request to Overpass API")?;

    // Check if the request was successful
    if !response.status().is_success() {
        let error_body = response
            .text()
            .await
            .unwrap_or_else(|_| "Could not read error response".to_string());
        return Err(anyhow::anyhow!(
            "Overpass API request failed: {}",
            error_body
        ));
    }

    // Parse the response as JSON
    let response_text = response
        .text()
        .await
        .context("Failed to read Overpass API response")?;

    // Add response size debug output
    println!("Addresses response: received {} bytes", response_text.len());

    // Save to output file if requested
    if let Some(file_path) = &data_output_path {
        if let Ok(mut file) = File::create(file_path) {
            if let Err(e) = file.write_all(response_text.as_bytes()) {
                println!("Warning: Failed to write to output file: {}", e);
            } else {
                println!("Data saved to {}", file_path);
            }
        }
    }

    let response_json: serde_json::Value = serde_json::from_str(&response_text)
        .context("Failed to parse Overpass API response as JSON")?;

    // Extract elements from the JSON
    let elements = response_json["elements"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("No elements found in Overpass API response"))?;

    println!("Found {} OSM elements in response", elements.len());

    // Extract nodes with address tags
    let addresses: Vec<&serde_json::Value> = elements
        .iter()
        .filter(|e| {
            e["type"].as_str().unwrap_or("") == "node"
                && e["tags"]["addr:housenumber"].is_string()
                && e["tags"]["addr:street"].is_string()
                && (e["tags"]["entrance"].is_string() || e["tags"]["routing:entrance"].is_string())
        })
        .collect();

    println!(
        "Found {} addresses with housenumber, street, and either entrance or routing:entrance tags",
        addresses.len()
    );

    // Create a progress bar
    let progress_bar = create_progress_bar(addresses.len() as u64, "Processing addresses");

    // Process addresses
    let mut total_processed = 0;
    let mut total_inserted = 0;
    let mut db_records: Vec<DbOpenStreetMapAddressRecordGeogAsText> = Vec::new();

    // Begin database transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(
                p.begin()
                    .await
                    .context("Failed to start database transaction")?,
            )
        } else {
            None
        }
    } else {
        None
    };

    // Track which OSM IDs we've seen in this import session to detect which nodes have changed
    let mut processed_osm_ids = std::collections::HashSet::new();

    for (i, address) in addresses.iter().enumerate() {
        // Update progress
        progress_bar.set_position(i as u64 + 1);

        // Extract address data
        let osm_id = format!("node/{}", address["id"].as_i64().unwrap_or(0));
        let element_id = address["id"].as_i64().unwrap_or(0);
        let tags = &address["tags"];
        let lat = address["lat"].as_f64().unwrap_or(0.0);
        let lon = address["lon"].as_f64().unwrap_or(0.0);

        // If this is the first time we're seeing this OSM ID in this import session,
        // delete any existing records for it before inserting new ones
        if !processed_osm_ids.contains(&osm_id) && !dry_run && transaction.is_some() {
            processed_osm_ids.insert(osm_id.clone());

            // Delete existing records for this OSM ID
            if let Some(tx) = transaction.as_mut() {
                let delete_query = format!(
                    "DELETE FROM \"{}\".\"{}\" WHERE osm_id = $1",
                    schema, addresses_table
                );

                sqlx::query(&delete_query)
                    .bind(&osm_id)
                    .execute(&mut **tx)
                    .await
                    .context(format!(
                        "Failed to delete existing address records for OSM ID {}",
                        osm_id
                    ))?;
            }
        }

        // Parse housenumbers and units using shared utility function
        let housenumber_str = tags["addr:housenumber"].as_str().unwrap_or("");
        let unit_str = tags["addr:unit"].as_str().unwrap_or("");
        let (housenumbers, units, mismatch) =
            parse_housenumber_and_units(housenumber_str, unit_str);

        // Create a geometry as WKT
        let geog = format!("POINT({} {})", lon, lat);

        // Log warning for mismatched housenumbers and units
        if mismatch {
            println!("Warning: OSM ID {} has mismatched housenumber ({}) and unit ({}) counts. Housenumbers: {:?}, Units: {:?}",
                osm_id, housenumbers.len(), units.len(), housenumbers, units);

            // Log to error file if path is available
            if let Some(log_path) = &error_log_path {
                let error_msg = format!("OSM ID {} has mismatched housenumber ({}) and unit ({}) counts. Housenumbers: {:?}, Units: {:?}\n",
                    osm_id, housenumbers.len(), units.len(), housenumbers, units);

                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log_path)
                {
                    if let Err(e) = std::io::Write::write_all(&mut file, error_msg.as_bytes()) {
                        println!("Warning: Failed to write to error log file: {}", e);
                    }
                }
            }
        }

        // Handle housenumber/unit combinations
        if mismatch {
            // In case of mismatch, only use housenumbers and ignore units
            for housenumber in &housenumbers {
                let db_record = DbOpenStreetMapAddressRecord {
                    osm_id: osm_id.clone(),
                    element_type: "node".to_string(),
                    element_id,
                    municipality_code: municipality_code.map(|s| s.to_string()),
                    entrance: match tags.get("entrance") {
                        Some(value) if value.is_string() => {
                            Some(value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    routing_entrance: match tags.get("routing:entrance") {
                        Some(value) if value.is_string() => {
                            Some(value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    housenumber: if housenumber.is_empty() {
                        None
                    } else {
                        Some(housenumber.clone())
                    },
                    unit: None, // No unit in case of mismatch
                    flats: tags["addr:flats"].as_str().map(|s| s.to_string()),
                    street: tags["addr:street"].as_str().map(|s| s.to_string()),
                    city: tags["addr:city"].as_str().map(|s| s.to_string()),
                    borough: tags["addr:borough"].as_str().map(|s| s.to_string()),
                    province: tags["addr:province"].as_str().map(|s| s.to_string()),
                    country: tags["addr:country"].as_str().map(|s| s.to_string()),
                    postcode: tags["addr:postcode"].as_str().map(|s| s.to_string()),
                    state: tags["addr:state"].as_str().map(|s| s.to_string()),
                    suburb: tags["addr:suburb"].as_str().map(|s| s.to_string()),
                    district: tags["addr:district"].as_str().map(|s| s.to_string()),
                    full: tags["addr:full"].as_str().map(|s| s.to_string()),
                    floor: tags["addr:floor"].as_str().map(|s| s.to_string()),
                    door: tags["addr:door"].as_str().map(|s| s.to_string()),
                    block: tags["addr:block"].as_str().map(|s| s.to_string()),
                    place: tags["addr:place"].as_str().map(|s| s.to_string()),
                    hamlet: tags["addr:hamlet"].as_str().map(|s| s.to_string()),
                    neighbourhood: tags["addr:neighbourhood"].as_str().map(|s| s.to_string()),
                    quarter: tags["addr:quarter"].as_str().map(|s| s.to_string()),
                    subdistrict: tags["addr:subdistrict"].as_str().map(|s| s.to_string()),
                    plot: tags["addr:plot"].as_str().map(|s| s.to_string()),
                    block_number: tags["addr:block_number"].as_str().map(|s| s.to_string()),
                };

                // Create record with geography
                let address_record = DbOpenStreetMapAddressRecordGeogAsText {
                    base: db_record,
                    geog: Some(geog.clone()),
                };

                // Add to batch
                db_records.push(address_record);
                total_processed += 1;
            }
        } else if housenumbers.is_empty() {
            // No housenumbers, create a record with NULL housenumber
            let db_record = DbOpenStreetMapAddressRecord {
                osm_id: osm_id.clone(),
                element_type: "node".to_string(),
                element_id,
                municipality_code: municipality_code.map(|s| s.to_string()),
                entrance: match tags.get("entrance") {
                    Some(value) if value.is_string() => {
                        Some(value.as_str().unwrap_or("").to_string())
                    }
                    _ => None,
                },
                routing_entrance: match tags.get("routing:entrance") {
                    Some(value) if value.is_string() => {
                        Some(value.as_str().unwrap_or("").to_string())
                    }
                    _ => None,
                },
                housenumber: None,
                unit: None,
                flats: tags["addr:flats"].as_str().map(|s| s.to_string()),
                street: tags["addr:street"].as_str().map(|s| s.to_string()),
                city: tags["addr:city"].as_str().map(|s| s.to_string()),
                borough: tags["addr:borough"].as_str().map(|s| s.to_string()),
                province: tags["addr:province"].as_str().map(|s| s.to_string()),
                country: tags["addr:country"].as_str().map(|s| s.to_string()),
                postcode: tags["addr:postcode"].as_str().map(|s| s.to_string()),
                state: tags["addr:state"].as_str().map(|s| s.to_string()),
                suburb: tags["addr:suburb"].as_str().map(|s| s.to_string()),
                district: tags["addr:district"].as_str().map(|s| s.to_string()),
                full: tags["addr:full"].as_str().map(|s| s.to_string()),
                floor: tags["addr:floor"].as_str().map(|s| s.to_string()),
                door: tags["addr:door"].as_str().map(|s| s.to_string()),
                block: tags["addr:block"].as_str().map(|s| s.to_string()),
                place: tags["addr:place"].as_str().map(|s| s.to_string()),
                hamlet: tags["addr:hamlet"].as_str().map(|s| s.to_string()),
                neighbourhood: tags["addr:neighbourhood"].as_str().map(|s| s.to_string()),
                quarter: tags["addr:quarter"].as_str().map(|s| s.to_string()),
                subdistrict: tags["addr:subdistrict"].as_str().map(|s| s.to_string()),
                plot: tags["addr:plot"].as_str().map(|s| s.to_string()),
                block_number: tags["addr:block_number"].as_str().map(|s| s.to_string()),
            };

            // Create record with geography
            let address_record = DbOpenStreetMapAddressRecordGeogAsText {
                base: db_record,
                geog: Some(geog.clone()),
            };

            // Add to batch
            db_records.push(address_record);
            total_processed += 1;
        } else if housenumbers.len() == 1 && units.len() > 1 {
            // Special case: One housenumber with multiple units
            let housenumber = &housenumbers[0];

            // Create one record for each unit
            for unit in &units {
                let db_record = DbOpenStreetMapAddressRecord {
                    osm_id: osm_id.clone(),
                    element_type: "node".to_string(),
                    element_id,
                    municipality_code: municipality_code.map(|s| s.to_string()),
                    entrance: match tags.get("entrance") {
                        Some(value) if value.is_string() => {
                            Some(value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    routing_entrance: match tags.get("routing:entrance") {
                        Some(value) if value.is_string() => {
                            Some(value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    housenumber: if housenumber.is_empty() {
                        None
                    } else {
                        Some(housenumber.clone())
                    },
                    unit: if unit.is_empty() {
                        None
                    } else {
                        Some(unit.clone())
                    },
                    flats: tags["addr:flats"].as_str().map(|s| s.to_string()),
                    street: tags["addr:street"].as_str().map(|s| s.to_string()),
                    city: tags["addr:city"].as_str().map(|s| s.to_string()),
                    borough: tags["addr:borough"].as_str().map(|s| s.to_string()),
                    province: tags["addr:province"].as_str().map(|s| s.to_string()),
                    country: tags["addr:country"].as_str().map(|s| s.to_string()),
                    postcode: tags["addr:postcode"].as_str().map(|s| s.to_string()),
                    state: tags["addr:state"].as_str().map(|s| s.to_string()),
                    suburb: tags["addr:suburb"].as_str().map(|s| s.to_string()),
                    district: tags["addr:district"].as_str().map(|s| s.to_string()),
                    full: tags["addr:full"].as_str().map(|s| s.to_string()),
                    floor: tags["addr:floor"].as_str().map(|s| s.to_string()),
                    door: tags["addr:door"].as_str().map(|s| s.to_string()),
                    block: tags["addr:block"].as_str().map(|s| s.to_string()),
                    place: tags["addr:place"].as_str().map(|s| s.to_string()),
                    hamlet: tags["addr:hamlet"].as_str().map(|s| s.to_string()),
                    neighbourhood: tags["addr:neighbourhood"].as_str().map(|s| s.to_string()),
                    quarter: tags["addr:quarter"].as_str().map(|s| s.to_string()),
                    subdistrict: tags["addr:subdistrict"].as_str().map(|s| s.to_string()),
                    plot: tags["addr:plot"].as_str().map(|s| s.to_string()),
                    block_number: tags["addr:block_number"].as_str().map(|s| s.to_string()),
                };

                // Create record with geography
                let address_record = DbOpenStreetMapAddressRecordGeogAsText {
                    base: db_record,
                    geog: Some(geog.clone()),
                };

                // Add to batch
                db_records.push(address_record);
                total_processed += 1;
            }
        } else {
            // Create records for each housenumber and corresponding unit
            for (idx, housenumber) in housenumbers.iter().enumerate() {
                // Get the corresponding unit or an empty string
                let unit = if idx < units.len() {
                    units[idx].clone()
                } else {
                    String::new()
                };

                let db_record = DbOpenStreetMapAddressRecord {
                    osm_id: osm_id.clone(),
                    element_type: "node".to_string(),
                    element_id,
                    municipality_code: municipality_code.map(|s| s.to_string()),
                    entrance: match tags.get("entrance") {
                        Some(value) if value.is_string() => {
                            Some(value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    routing_entrance: match tags.get("routing:entrance") {
                        Some(value) if value.is_string() => {
                            Some(value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    housenumber: if housenumber.is_empty() {
                        None
                    } else {
                        Some(housenumber.clone())
                    },
                    unit: if unit.is_empty() {
                        None
                    } else {
                        Some(unit.clone())
                    },
                    flats: tags["addr:flats"].as_str().map(|s| s.to_string()),
                    street: tags["addr:street"].as_str().map(|s| s.to_string()),
                    city: tags["addr:city"].as_str().map(|s| s.to_string()),
                    borough: tags["addr:borough"].as_str().map(|s| s.to_string()),
                    province: tags["addr:province"].as_str().map(|s| s.to_string()),
                    country: tags["addr:country"].as_str().map(|s| s.to_string()),
                    postcode: tags["addr:postcode"].as_str().map(|s| s.to_string()),
                    state: tags["addr:state"].as_str().map(|s| s.to_string()),
                    suburb: tags["addr:suburb"].as_str().map(|s| s.to_string()),
                    district: tags["addr:district"].as_str().map(|s| s.to_string()),
                    full: tags["addr:full"].as_str().map(|s| s.to_string()),
                    floor: tags["addr:floor"].as_str().map(|s| s.to_string()),
                    door: tags["addr:door"].as_str().map(|s| s.to_string()),
                    block: tags["addr:block"].as_str().map(|s| s.to_string()),
                    place: tags["addr:place"].as_str().map(|s| s.to_string()),
                    hamlet: tags["addr:hamlet"].as_str().map(|s| s.to_string()),
                    neighbourhood: tags["addr:neighbourhood"].as_str().map(|s| s.to_string()),
                    quarter: tags["addr:quarter"].as_str().map(|s| s.to_string()),
                    subdistrict: tags["addr:subdistrict"].as_str().map(|s| s.to_string()),
                    plot: tags["addr:plot"].as_str().map(|s| s.to_string()),
                    block_number: tags["addr:block_number"].as_str().map(|s| s.to_string()),
                };

                // Create record with geography
                let address_record = DbOpenStreetMapAddressRecordGeogAsText {
                    base: db_record,
                    geog: Some(geog.clone()),
                };

                // Add to batch
                db_records.push(address_record);
                total_processed += 1;
            }
        }

        // Insert batch if needed
        if db_records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    let inserted =
                        insert_addresses_batch(&mut db_records, addresses_table, schema, tx)
                            .await?;
                    total_inserted += inserted;
                }
            }
            db_records.clear();
        }
    }

    // Insert any remaining records
    if !db_records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            let inserted =
                insert_addresses_batch(&mut db_records, addresses_table, schema, tx).await?;
            total_inserted += inserted;
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    // Finish progress bar
    progress_bar.finish_with_message(format!("Processed {} addresses", total_processed));

    Ok((total_processed, total_inserted))
}

/// Insert a batch of addresses records
async fn insert_addresses_batch(
    records: &mut Vec<DbOpenStreetMapAddressRecordGeogAsText>,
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
        " (\"osm_id\", \"element_type\", \"element_id\", \"municipality_code\", \"entrance\", \"routing_entrance\", \"housenumber\", \"unit\", \"flats\", \"street\", \"city\", \"borough\", \"province\", \"country\", \"postcode\", ",
    );
    query_builder.push_str(
        "\"state\", \"suburb\", \"district\", \"full\", \"floor\", \"door\", \"block\", \"place\", \"hamlet\", \"neighbourhood\", \"quarter\", \"subdistrict\", \"plot\", \"block_number\", \"geog\") VALUES ",
    );

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..records.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ST_GeomFromText(${}, 4326))",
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
            param_index + 15,
            param_index + 16,
            param_index + 17,
            param_index + 18,
            param_index + 19,
            param_index + 20,
            param_index + 21,
            param_index + 22,
            param_index + 23,
            param_index + 24,
            param_index + 25,
            param_index + 26,
            param_index + 27,
            param_index + 28,
            param_index + 29
        );
        value_placeholders.push(placeholders);
        param_index += 30;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Note: Since we want to support multiple records with the same osm_id but different
    // housenumber/unit combinations, we're not using an ON CONFLICT clause here.
    // This allows for multiple address records to be created for the same OSM node.

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for record in records.iter() {
        query = query
            .bind(&record.base.osm_id)
            .bind(&record.base.element_type)
            .bind(record.base.element_id)
            .bind(&record.base.municipality_code)
            .bind(&record.base.entrance)
            .bind(&record.base.routing_entrance)
            .bind(&record.base.housenumber)
            .bind(&record.base.unit)
            .bind(&record.base.flats)
            .bind(&record.base.street)
            .bind(&record.base.city)
            .bind(&record.base.borough)
            .bind(&record.base.province)
            .bind(&record.base.country)
            .bind(&record.base.postcode)
            .bind(&record.base.state)
            .bind(&record.base.suburb)
            .bind(&record.base.district)
            .bind(&record.base.full)
            .bind(&record.base.floor)
            .bind(&record.base.door)
            .bind(&record.base.block)
            .bind(&record.base.place)
            .bind(&record.base.hamlet)
            .bind(&record.base.neighbourhood)
            .bind(&record.base.quarter)
            .bind(&record.base.subdistrict)
            .bind(&record.base.plot)
            .bind(&record.base.block_number)
            .bind(&record.geog);
    }

    let result = query.execute(&mut **transaction).await?;
    let inserted = result.rows_affected() as usize;

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

/// Read a GeoJSON file and extract the first polygon
fn read_geojson_polygon(file_path: &str) -> Result<Vec<(f64, f64)>> {
    // Open and read the file
    let mut file =
        File::open(file_path).context(format!("Failed to open GeoJSON file: {}", file_path))?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .context("Failed to read GeoJSON file")?;

    // Parse the GeoJSON
    let geojson: Value = serde_json::from_str(&contents).context("Failed to parse GeoJSON")?;

    // Extract coordinates
    let mut coordinates = Vec::new();

    // Check if it's a FeatureCollection
    if let Some(features) = geojson["features"].as_array() {
        for feature in features {
            if let Some(geometry) = feature["geometry"].as_object() {
                if geometry["type"].as_str() == Some("Polygon") {
                    if let Some(coords) = geometry["coordinates"].as_array() {
                        if let Some(outer_ring) = coords.get(0).and_then(|c| c.as_array()) {
                            // Extract coordinates from outer ring
                            for point in outer_ring {
                                if let (Some(lon), Some(lat)) =
                                    (point[0].as_f64(), point[1].as_f64())
                                {
                                    coordinates.push((lon, lat));
                                }
                            }
                            // If we found a polygon, break
                            if !coordinates.is_empty() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    // Check if it's a Feature with a Polygon
    else if geojson["type"].as_str() == Some("Feature") {
        if let Some(geometry) = geojson["geometry"].as_object() {
            if geometry["type"].as_str() == Some("Polygon") {
                if let Some(coords) = geometry["coordinates"].as_array() {
                    if let Some(outer_ring) = coords.get(0).and_then(|c| c.as_array()) {
                        // Extract coordinates from outer ring
                        for point in outer_ring {
                            if let (Some(lon), Some(lat)) = (point[0].as_f64(), point[1].as_f64()) {
                                coordinates.push((lon, lat));
                            }
                        }
                    }
                }
            }
        }
    }
    // Check if it's a direct Polygon
    else if geojson["type"].as_str() == Some("Polygon") {
        if let Some(coords) = geojson["coordinates"].as_array() {
            if let Some(outer_ring) = coords.get(0).and_then(|c| c.as_array()) {
                // Extract coordinates from outer ring
                for point in outer_ring {
                    if let (Some(lon), Some(lat)) = (point[0].as_f64(), point[1].as_f64()) {
                        coordinates.push((lon, lat));
                    }
                }
            }
        }
    }

    if coordinates.is_empty() {
        return Err(anyhow::anyhow!("No polygon found in the GeoJSON file"));
    }

    Ok(coordinates)
}

/// Build an Overpass query to get streets by polygon
fn build_streets_query_by_polygon(coordinates: &[(f64, f64)]) -> String {
    // Format coordinates for Overpass
    let polygon_str = coordinates
        .iter()
        .map(|(lon, lat)| format!("{} {}", lat, lon))
        .collect::<Vec<_>>()
        .join(" ");

    // Expand the highway types to include more road classifications
    format!(
        r#"[out:json][timeout:90];
(way(poly:"{}")["highway"~"motorway|motorway_link|trunk|trunk_link|primary|primary_link|tertiary|tertiary_link|secondary|secondary_link|residential|unclassified|service|track|construction|pedestrian|living_street"]["name"];);
out body; >; out body;"#,
        polygon_str
    )
}

/// Build an Overpass query to get addresses by polygon
fn build_addresses_query_by_polygon(coordinates: &[(f64, f64)]) -> String {
    // Format coordinates for Overpass
    let polygon_str = coordinates
        .iter()
        .map(|(lon, lat)| format!("{} {}", lat, lon))
        .collect::<Vec<_>>()
        .join(" ");

    format!(
        r#"[out:json];
// Get all nodes with either entrance or routing:entrance tag that have address information
(
  // Nodes with entrance tag
  node(poly:"{}")["entrance"]["addr:housenumber"]["addr:street"];
  // Nodes with routing:entrance tag
  node(poly:"{}")["routing:entrance"]["addr:housenumber"]["addr:street"];
);
out body; >; out body;"#,
        polygon_str, polygon_str
    )
}

/// Utility function to parse housenumbers and units and determine how records should be created
fn parse_housenumber_and_units(
    housenumber_str: &str,
    unit_str: &str,
) -> (Vec<String>, Vec<String>, bool) {
    // Get housenumbers by splitting by commas or semicolons
    let housenumbers: Vec<String> = housenumber_str
        .split(|c| c == ',' || c == ';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // Special handling for empty input
    if unit_str.is_empty() {
        // If there's no unit data, create one NULL unit per housenumber
        let units = vec![String::new(); housenumbers.len().max(1)];
        return (housenumbers, units, false);
    }

    // For single housenumber with empty/non-empty units, we need special handling
    if housenumbers.len() == 1 {
        // Split the units string and create the initial units list
        let parts: Vec<&str> = unit_str.split(|c| c == ',' || c == ';').collect();

        // Create unit entries, preserving empty strings (which will become NULL)
        let mut units: Vec<String> = Vec::new();
        let mut has_added_empty = false;

        for part in parts {
            let trimmed = part.trim().to_string();
            if trimmed.is_empty() {
                // Only add one empty unit regardless of how many there are
                if !has_added_empty {
                    units.push(String::new());
                    has_added_empty = true;
                }
            } else {
                // Always add non-empty units
                units.push(trimmed);
            }
        }

        // If all units were empty, ensure we have at least one empty unit
        if units.is_empty() {
            units.push(String::new());
        }

        return (housenumbers, units, false);
    }

    // For multiple housenumbers
    let raw_units: Vec<String> = unit_str
        .split(|c| c == ',' || c == ';')
        .map(|s| s.trim().to_string())
        .collect();

    // Check if housenumbers and units lengths mismatch
    let mismatch = housenumbers.len() > 1 && housenumbers.len() != raw_units.len();

    // For multiple housenumbers with matching units count, use as-is
    // For mismatches, the calling code will handle ignoring units
    (housenumbers, raw_units, mismatch)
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
    fn test_build_overpass_url() {
        use std::env;

        // Backup existing env var
        let original_url = env::var("OVERPASS_API_URL").ok();

        // Test with default URL when no env var is set
        env::remove_var("OVERPASS_API_URL");
        let query = "[out:json];area[name=\"Test\"];";
        let url = build_overpass_url(query);
        assert!(url.contains("overpass-api.de"));
        assert!(url.contains("%5Bout%3Ajson%5D"));

        // Test with custom URL from environment variable
        env::set_var(
            "OVERPASS_API_URL",
            "https://custom-overpass.example.com/api",
        );
        let url = build_overpass_url(query);
        assert!(url.contains("custom-overpass.example.com"));
        assert!(!url.contains("overpass-api.de"));

        // We'll skip the .env test as it requires more complex setup
        // and it's already tested in the env_utils module tests

        // Restore original env var
        match original_url {
            Some(val) => env::set_var("OVERPASS_API_URL", val),
            None => env::remove_var("OVERPASS_API_URL"),
        }
    }

    #[test]
    fn test_build_streets_query_by_relation_id() {
        let query = build_streets_query_by_relation_id("12345");
        assert!(query.contains("rel(12345);"));
        assert!(query.contains("map_to_area->.municipality;"));
        assert!(query.contains(r#"way(area.municipality)["highway"~"motorway|motorway_link"#));
    }

    #[test]
    fn test_build_addresses_query_by_relation_id() {
        let query = build_addresses_query_by_relation_id("12345");
        assert!(query.contains("rel(12345);"));
        assert!(query.contains("map_to_area->.municipality;"));
        assert!(query
            .contains(r#"node(area.municipality)["entrance"]["addr:housenumber"]["addr:street"]"#));
    }

    #[test]
    fn test_build_streets_query_by_municipality_code() {
        let query = build_streets_query_by_municipality_code("12345");
        assert!(query.contains("relation['admin_level'='8']['ref:qc'=\"12345\"]"));
    }

    #[test]
    fn test_build_addresses_query_by_municipality_code() {
        let query = build_addresses_query_by_municipality_code("12345");
        assert!(query.contains("relation['admin_level'='8']['ref:qc'=\"12345\"]"));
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
        };

        assert_eq!(options.relation_id, Some("12345".to_string()));
        assert!(options.import_streets);
        assert!(!options.import_addresses);
        assert_eq!(options.batch_size, 1000);
        assert_eq!(options.timeout, 120);
    }

    #[test]
    fn test_create_progress_bar() {
        let pb = create_progress_bar(100, "Test");
        assert_eq!(pb.length(), Some(100));
        assert_eq!(pb.message(), "Test");
    }

    #[test]
    fn test_extract_localized_tags() {
        // Create a sample street with localized name tags
        let street_json = r#"{
            "id": 123456789,
            "type": "way",
            "tags": {
                "highway": "residential",
                "name": "Main Street",
                "name:fr": "Rue Principale",
                "name:en": "Main Street",
                "name:es": "Calle Principal",
                "old_name:en": "Old Main Street",
                "old_name:fr": "Ancienne Rue Principale",
                "old_name:es": "Nombre antiguo de la calle Principal"
            },
            "nodes": [1, 2, 3, 4, 5]
        }"#;

        // Parse JSON
        let street: serde_json::Value = serde_json::from_str(street_json).unwrap();

        // Extract localized tags manually (similar to what happens in process_streets_data)
        let element_id = street["id"].as_i64().unwrap() as i32;
        let tags = &street["tags"];
        let mut name_tags = Vec::new();
        let mut old_name_tags = Vec::new();

        for (key, value) in tags.as_object().unwrap() {
            if let Some(tag_parts) = key.split_once(':') {
                let tag_type = tag_parts.0;
                let language = tag_parts.1;

                // For any tag type that has a language code
                if language.len() == 2 && value.is_string() {
                    let tag_tuple = (
                        element_id,
                        language.to_string(),
                        tag_type.to_string(),
                        value.as_str().unwrap().to_string(),
                    );

                    // Group by tag type for easier verification
                    if tag_type == "name" {
                        name_tags.push(tag_tuple);
                    } else if tag_type == "old_name" {
                        old_name_tags.push(tag_tuple);
                    }
                }
            }
        }

        // Verify the extracted tags by tag type
        println!(
            "Found {} name tags and {} old_name tags",
            name_tags.len(),
            old_name_tags.len()
        );

        // Verify name tags
        assert!(name_tags.len() >= 3, "Expected at least 3 name tags");

        // Ensure expected languages exist for name tags
        let langs = ["fr", "en", "es"];
        for lang in langs {
            let found = name_tags
                .iter()
                .any(|(_, l, t, _)| l == lang && t == "name");
            assert!(found, "Missing name tag for language {}", lang);
        }

        // Check specific values
        let fr_tag = name_tags
            .iter()
            .find(|(_, l, t, _)| l == "fr" && t == "name")
            .unwrap();
        assert_eq!(fr_tag.3, "Rue Principale");

        let en_tag = name_tags
            .iter()
            .find(|(_, l, t, _)| l == "en" && t == "name")
            .unwrap();
        assert_eq!(en_tag.3, "Main Street");

        let es_tag = name_tags
            .iter()
            .find(|(_, l, t, _)| l == "es" && t == "name")
            .unwrap();
        assert_eq!(es_tag.3, "Calle Principal");

        // Verify old_name tags
        assert!(
            old_name_tags.len() >= 3,
            "Expected at least 3 old_name tags"
        );

        // Ensure expected languages exist for old_name tags
        for lang in langs {
            let found = old_name_tags
                .iter()
                .any(|(_, l, t, _)| l == lang && t == "old_name");
            assert!(found, "Missing old_name tag for language {}", lang);
        }

        // Check specific values for old_name
        let old_en_tag = old_name_tags
            .iter()
            .find(|(_, l, t, _)| l == "en" && t == "old_name")
            .unwrap();
        assert_eq!(old_en_tag.3, "Old Main Street");

        let old_fr_tag = old_name_tags
            .iter()
            .find(|(_, l, t, _)| l == "fr" && t == "old_name")
            .unwrap();
        assert_eq!(old_fr_tag.3, "Ancienne Rue Principale");

        let old_es_tag = old_name_tags
            .iter()
            .find(|(_, l, t, _)| l == "es" && t == "old_name")
            .unwrap();
        assert_eq!(old_es_tag.3, "Nombre antiguo de la calle Principal");
    }

    #[test]
    fn test_format_localized_tags_query() {
        // Sample localized tags with different tag types
        let localized_tags = vec![
            (
                123 as i32,
                "en".to_string(),
                "name".to_string(),
                "Main Street".to_string(),
            ),
            (
                123 as i32,
                "fr".to_string(),
                "name".to_string(),
                "Rue Principale".to_string(),
            ),
            (
                123 as i32,
                "en".to_string(),
                "old_name".to_string(),
                "Old Main Street".to_string(),
            ),
            (
                123 as i32,
                "fr".to_string(),
                "old_name".to_string(),
                "Ancienne Rue Principale".to_string(),
            ),
            (
                456 as i32,
                "en".to_string(),
                "name".to_string(),
                "Park Avenue".to_string(),
            ),
            (
                456 as i32,
                "en".to_string(),
                "official_name".to_string(),
                "Central Park Avenue".to_string(),
            ),
        ];

        // Build query parameters like in process_streets_data
        let schema = "osm";
        let localized_tags_table = "osm_localized_tags";
        let mut tag_query = format!(
            "INSERT INTO \"{}\".\"{}\" (street_id, language, tag, value) VALUES ",
            schema, localized_tags_table
        );

        let batch = &localized_tags;
        let mut values = Vec::new();
        let mut street_ids = Vec::new();
        let mut langs = Vec::new();
        let mut tags = Vec::new();
        let mut vals = Vec::new();
        let mut param_index = 1;

        for (element_id, language, tag, value) in batch {
            values.push(format!(
                "(${}, ${}, ${}, ${})",
                param_index,
                param_index + 1,
                param_index + 2,
                param_index + 3
            ));

            street_ids.push(*element_id);
            langs.push(language.clone());
            tags.push(tag.clone());
            vals.push(value.clone());

            param_index += 4;
        }

        tag_query.push_str(&values.join(", "));
        tag_query.push_str(" ON CONFLICT (street_id, language, tag) DO UPDATE SET value = EXCLUDED.value, updated_at = NOW()");

        // Verify the SQL query format is correct
        assert!(tag_query.starts_with(
            "INSERT INTO \"osm\".\"osm_localized_tags\" (street_id, language, tag, value) VALUES"
        ));

        // Count the number of parameters/placeholders
        let expected_parameters = localized_tags.len() * 4;
        let placeholder_count = tag_query.matches('$').count();
        assert_eq!(
            placeholder_count, expected_parameters,
            "Query should have correct number of placeholders"
        );

        assert!(tag_query.contains("ON CONFLICT (street_id, language, tag) DO UPDATE SET value = EXCLUDED.value, updated_at = NOW()"));

        // Group tags by type for easier verification
        let mut tags_by_type: std::collections::HashMap<
            String,
            Vec<(i32, String, String, String)>,
        > = std::collections::HashMap::new();

        for i in 0..street_ids.len() {
            let tag_tuple = (
                street_ids[i],
                langs[i].clone(),
                tags[i].clone(),
                vals[i].clone(),
            );
            tags_by_type
                .entry(tags[i].clone())
                .or_default()
                .push(tag_tuple);
        }

        // Verify we have the expected tag types
        assert!(tags_by_type.contains_key("name"), "Should have name tags");
        assert!(
            tags_by_type.contains_key("old_name"),
            "Should have old_name tags"
        );
        assert!(
            tags_by_type.contains_key("official_name"),
            "Should have official_name tags"
        );

        // Verify name tags
        let name_tags = &tags_by_type["name"];
        assert_eq!(name_tags.len(), 3, "Should have 3 name tags");

        // Verify old_name tags
        let old_name_tags = &tags_by_type["old_name"];
        assert_eq!(old_name_tags.len(), 2, "Should have 2 old_name tags");

        // Verify official_name tags
        let official_name_tags = &tags_by_type["official_name"];
        assert_eq!(
            official_name_tags.len(),
            1,
            "Should have 1 official_name tag"
        );
    }

    // This is a mock function to test the localized tags parsing and processing
    // without actually connecting to a database
    #[tokio::test]
    #[ignore] // Ignore by default as it requires database setup
    async fn test_process_localized_tags() {
        // This test would require a real database connection,
        // so we're providing the structure but marking as ignored

        // 1. Create mock street data with localized tags
        let mock_streets_data = r#"{
            "elements": [
                {
                    "id": 123456789,
                    "type": "way",
                    "tags": {
                        "highway": "residential",
                        "name": "Main Street",
                        "name:fr": "Rue Principale",
                        "name:en": "Main Street",
                        "name:es": "Calle Principal",
                        "old_name:en": "Old Main Street",
                        "old_name:fr": "Ancienne Rue Principale",
                        "old_name:es": "Nombre antiguo de la calle Principal"
                    },
                    "nodes": [1, 2, 3, 4, 5]
                }
            ]
        }"#;

        // 2. Mock database setup (this part would be skipped in actual run)
        // let pool = get_test_pool().await;
        // let schema = "test_osm";
        // let streets_table = "test_streets";
        // let localized_tags_table = "test_localized_tags";

        // 3. In a real test, we would:
        // - Parse the mock data
        // - Process it through a modified version of process_streets_data
        // - Verify the database contains the expected localized tags

        // Since we can't do a full integration test here, we'll just verify
        // the extraction logic is correct
        let json_value: serde_json::Value = serde_json::from_str(mock_streets_data).unwrap();
        let elements = json_value["elements"].as_array().unwrap();
        let street = &elements[0];

        // Extract the relevant data
        let element_id = street["id"].as_i64().unwrap() as i32;
        let tags = &street["tags"];
        let mut all_localized_tags = Vec::new();

        // Extract all localized tags
        for (key, value) in tags.as_object().unwrap() {
            if let Some(tag_parts) = key.split_once(':') {
                let tag_type = tag_parts.0;
                let language = tag_parts.1;

                // Extract any tag with a language code
                if language.len() == 2 && value.is_string() {
                    all_localized_tags.push((
                        element_id,
                        language.to_string(),
                        tag_type.to_string(),
                        value.as_str().unwrap().to_string(),
                    ));
                }
            }
        }

        // Group tags by type for easier verification
        let mut tag_by_type: std::collections::HashMap<String, Vec<(i32, String, String, String)>> =
            std::collections::HashMap::new();

        for tag in all_localized_tags {
            tag_by_type.entry(tag.2.clone()).or_default().push(tag);
        }

        // Verify we have tags for each type
        assert!(tag_by_type.contains_key("name"), "Should have name tags");
        assert!(
            tag_by_type.contains_key("old_name"),
            "Should have old_name tags"
        );

        // Verify name tags
        let name_tags = &tag_by_type["name"];
        assert_eq!(name_tags.len(), 3, "Should have 3 name tags (fr, en, es)");
        assert!(name_tags
            .iter()
            .any(|(_, lang, _, val)| lang == "fr" && val == "Rue Principale"));
        assert!(name_tags
            .iter()
            .any(|(_, lang, _, val)| lang == "en" && val == "Main Street"));
        assert!(name_tags
            .iter()
            .any(|(_, lang, _, val)| lang == "es" && val == "Calle Principal"));

        // Verify old_name tags
        let old_name_tags = &tag_by_type["old_name"];
        assert_eq!(
            old_name_tags.len(),
            3,
            "Should have 3 old_name tags (fr, en, es)"
        );
        assert!(old_name_tags
            .iter()
            .any(|(_, lang, _, val)| lang == "en" && val == "Old Main Street"));
        assert!(old_name_tags
            .iter()
            .any(|(_, lang, _, val)| lang == "fr" && val == "Ancienne Rue Principale"));
        assert!(
            old_name_tags
                .iter()
                .any(|(_, lang, _, val)| lang == "es"
                    && val == "Nombre antiguo de la calle Principal")
        );

        // In a real test, we would then:
        // 1. Create a database transaction
        // 2. Insert the streets data
        // 3. Insert the localized tags
        // 4. Verify the database contains all expected tags
    }

    #[test]
    fn test_build_streets_query_by_polygon() {
        let coordinates = vec![
            (-73.6, 45.5),
            (-73.6, 45.6),
            (-73.5, 45.6),
            (-73.5, 45.5),
            (-73.6, 45.5),
        ];

        let query = build_streets_query_by_polygon(&coordinates);

        assert!(query.contains("[out:json][timeout:90];"));
        assert!(
            query.contains("(way(poly:\"45.5 -73.6 45.6 -73.6 45.6 -73.5 45.5 -73.5 45.5 -73.6\")")
        );
        assert!(query.contains("[\"highway\"~\"motorway|motorway_link"));
        assert!(query.contains("[\"name\"]"));
        assert!(query.contains("out body; >; out body;"));
    }

    #[test]
    fn test_build_addresses_query_by_polygon() {
        let coordinates = vec![
            (-73.6, 45.5),
            (-73.6, 45.6),
            (-73.5, 45.6),
            (-73.5, 45.5),
            (-73.6, 45.5),
        ];

        let query = build_addresses_query_by_polygon(&coordinates);

        assert!(query.contains("[out:json];"));
        // Check that the coordinates string format is correct
        let expected_poly_string = "45.5 -73.6 45.6 -73.6 45.6 -73.5 45.5 -73.5 45.5 -73.6";
        assert!(query.contains(&format!("node(poly:\"{}\")", expected_poly_string)));
        assert!(query.contains("[\"entrance\"]"));
        assert!(query.contains("[\"addr:housenumber\"]"));
        assert!(query.contains("[\"addr:street\"]"));
        assert!(query.contains("[\"routing:entrance\"]"));
        assert!(query.contains("out body; >; out body;"));
    }

    #[test]
    fn test_geojson_polygon_feature() {
        // Create a temporary GeoJSON file
        let temp_dir = std::env::temp_dir();
        let file_path = temp_dir.join("test_polygon.geojson");
        let geojson = r#"{
            "type": "Feature",
            "properties": {},
            "geometry": {
                "type": "Polygon",
                "coordinates": [
                    [
                        [-73.6, 45.5],
                        [-73.6, 45.6],
                        [-73.5, 45.6],
                        [-73.5, 45.5],
                        [-73.6, 45.5]
                    ]
                ]
            }
        }"#;

        std::fs::write(&file_path, geojson).expect("Failed to write test GeoJSON file");

        // Test reading the polygon
        let coordinates = read_geojson_polygon(file_path.to_str().unwrap()).unwrap();

        assert_eq!(coordinates.len(), 5);
        assert_eq!(coordinates[0], (-73.6, 45.5));
        assert_eq!(coordinates[1], (-73.6, 45.6));
        assert_eq!(coordinates[2], (-73.5, 45.6));
        assert_eq!(coordinates[3], (-73.5, 45.5));
        assert_eq!(coordinates[4], (-73.6, 45.5));

        // Clean up
        std::fs::remove_file(file_path).ok();
    }

    #[test]
    fn test_parse_housenumber_and_unit_combinations() {
        // Test helper function to mimic record generation logic using our shared parse function
        fn generate_records(
            osm_id: i64,
            housenumber_str: &str,
            unit_str: &str,
        ) -> Vec<DbOpenStreetMapAddressRecord> {
            // Create a sample OSM address node
            let osm_id_str = format!("node/{}", osm_id);
            // Parse using the shared utility function
            let (housenumbers, units, mismatch) =
                parse_housenumber_and_units(housenumber_str, unit_str);

            let mut records = Vec::new();

            if mismatch {
                // In case of mismatch, only use housenumbers and ignore units
                for housenumber in &housenumbers {
                    records.push(DbOpenStreetMapAddressRecord {
                        osm_id: osm_id_str.clone(),
                        element_type: "node".to_string(),
                        element_id: osm_id,
                        municipality_code: None,
                        entrance: Some("yes".to_string()),
                        routing_entrance: None,
                        housenumber: if housenumber.is_empty() {
                            None
                        } else {
                            Some(housenumber.clone())
                        },
                        unit: None, // No unit in case of mismatch
                        flats: None,
                        street: Some("Test Street".to_string()),
                        city: None,
                        borough: None,
                        province: None,
                        country: None,
                        postcode: None,
                        state: None,
                        suburb: None,
                        district: None,
                        full: None,
                        floor: None,
                        door: None,
                        block: None,
                        place: None,
                        hamlet: None,
                        neighbourhood: None,
                        quarter: None,
                        subdistrict: None,
                        plot: None,
                        block_number: None,
                    });
                }
            } else if housenumbers.is_empty() {
                // No housenumbers, create a record with NULL housenumber
                records.push(DbOpenStreetMapAddressRecord {
                    osm_id: osm_id_str.clone(),
                    element_type: "node".to_string(),
                    element_id: osm_id,
                    municipality_code: None,
                    entrance: Some("yes".to_string()),
                    routing_entrance: None,
                    housenumber: None,
                    unit: None,
                    flats: None,
                    street: Some("Test Street".to_string()),
                    city: None,
                    borough: None,
                    province: None,
                    country: None,
                    postcode: None,
                    state: None,
                    suburb: None,
                    district: None,
                    full: None,
                    floor: None,
                    door: None,
                    block: None,
                    place: None,
                    hamlet: None,
                    neighbourhood: None,
                    quarter: None,
                    subdistrict: None,
                    plot: None,
                    block_number: None,
                });
            } else if housenumbers.len() == 1 && units.len() > 1 {
                // Special case: One housenumber with multiple units
                let housenumber = &housenumbers[0];

                // Create one record for each unit
                for unit in &units {
                    records.push(DbOpenStreetMapAddressRecord {
                        osm_id: osm_id_str.clone(),
                        element_type: "node".to_string(),
                        element_id: osm_id,
                        municipality_code: None,
                        entrance: Some("yes".to_string()),
                        routing_entrance: None,
                        housenumber: if housenumber.is_empty() {
                            None
                        } else {
                            Some(housenumber.clone())
                        },
                        unit: if unit.is_empty() {
                            None
                        } else {
                            Some(unit.clone())
                        },
                        flats: None,
                        street: Some("Test Street".to_string()),
                        city: None,
                        borough: None,
                        province: None,
                        country: None,
                        postcode: None,
                        state: None,
                        suburb: None,
                        district: None,
                        full: None,
                        floor: None,
                        door: None,
                        block: None,
                        place: None,
                        hamlet: None,
                        neighbourhood: None,
                        quarter: None,
                        subdistrict: None,
                        plot: None,
                        block_number: None,
                    });
                }
            } else {
                // Create records for each housenumber and corresponding unit
                for (idx, housenumber) in housenumbers.iter().enumerate() {
                    // Get the corresponding unit or an empty string
                    let unit = if idx < units.len() {
                        units[idx].clone()
                    } else {
                        String::new()
                    };

                    records.push(DbOpenStreetMapAddressRecord {
                        osm_id: osm_id_str.clone(),
                        element_type: "node".to_string(),
                        element_id: osm_id,
                        municipality_code: None,
                        entrance: Some("yes".to_string()),
                        routing_entrance: None,
                        housenumber: if housenumber.is_empty() {
                            None
                        } else {
                            Some(housenumber.clone())
                        },
                        unit: if unit.is_empty() {
                            None
                        } else {
                            Some(unit.clone())
                        },
                        flats: None,
                        street: Some("Test Street".to_string()),
                        city: None,
                        borough: None,
                        province: None,
                        country: None,
                        postcode: None,
                        state: None,
                        suburb: None,
                        district: None,
                        full: None,
                        floor: None,
                        door: None,
                        block: None,
                        place: None,
                        hamlet: None,
                        neighbourhood: None,
                        quarter: None,
                        subdistrict: None,
                        plot: None,
                        block_number: None,
                    });
                }
            }

            records
        }

        // Case 1: Single housenumber, no unit
        let records = generate_records(1, "123", "");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, Some("123".to_string()));
        assert_eq!(records[0].unit, None);

        // Case 2: Single housenumber, single unit
        let records = generate_records(2, "456", "A");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, Some("456".to_string()));
        assert_eq!(records[0].unit, Some("A".to_string()));

        // Case 3: Single housenumber, multiple units (semicolon separated)
        let records = generate_records(3, "789", "A;B;C");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("789".to_string()));
        assert_eq!(records[0].unit, Some("A".to_string()));
        assert_eq!(records[1].housenumber, Some("789".to_string()));
        assert_eq!(records[1].unit, Some("B".to_string()));
        assert_eq!(records[2].housenumber, Some("789".to_string()));
        assert_eq!(records[2].unit, Some("C".to_string()));

        // Case 4: Single housenumber, multiple units (comma separated)
        let records = generate_records(4, "101", "D,E,F");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("101".to_string()));
        assert_eq!(records[0].unit, Some("D".to_string()));
        assert_eq!(records[1].housenumber, Some("101".to_string()));
        assert_eq!(records[1].unit, Some("E".to_string()));
        assert_eq!(records[2].housenumber, Some("101".to_string()));
        assert_eq!(records[2].unit, Some("F".to_string()));

        // Case 5: Multiple housenumbers (semicolon separated), no unit
        let records = generate_records(5, "111;112;113", "");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("111".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("112".to_string()));
        assert_eq!(records[1].unit, None);
        assert_eq!(records[2].housenumber, Some("113".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 6: Multiple housenumbers (comma separated), no unit
        let records = generate_records(6, "121,122,123", "");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("121".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("122".to_string()));
        assert_eq!(records[1].unit, None);
        assert_eq!(records[2].housenumber, Some("123".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 7: Multiple housenumbers with matching units
        let records = generate_records(7, "131;132;133", "G;H;I");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("131".to_string()));
        assert_eq!(records[0].unit, Some("G".to_string()));
        assert_eq!(records[1].housenumber, Some("132".to_string()));
        assert_eq!(records[1].unit, Some("H".to_string()));
        assert_eq!(records[2].housenumber, Some("133".to_string()));
        assert_eq!(records[2].unit, Some("I".to_string()));

        // Case 8: Multiple housenumbers with mismatched units (more housenumbers than units)
        // Should ignore units and create records with just housenumbers
        let records = generate_records(8, "141;142;143", "J;K");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("141".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("142".to_string()));
        assert_eq!(records[1].unit, None);
        assert_eq!(records[2].housenumber, Some("143".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 9: Multiple housenumbers with mismatched units (more units than housenumbers)
        // Should ignore units and create records with just housenumbers
        let records = generate_records(9, "151;152", "L;M;N");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].housenumber, Some("151".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("152".to_string()));
        assert_eq!(records[1].unit, None);

        // Case 10: Empty housenumber
        // This case should not happen since we import only nodes with housenumber not null
        let records = generate_records(10, "", "");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, None);
        assert_eq!(records[0].unit, None);

        // Case 11: Empty housenumber but with units (should create a record with null housenumber)
        // This case should not happen since we import only nodes with housenumber not null
        let records = generate_records(11, "", "O;P;Q");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, None);
        assert_eq!(records[0].unit, None);

        // Case 12: Single housenumber (using semicolons) should ignore repeated empty units
        let records = generate_records(12, "160", ";;R;;S;");
        assert_eq!(records.len(), 3); // We expect 3 records: 1 empty + "R" + "S"
        assert_eq!(records[0].housenumber, Some("160".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("160".to_string()));
        assert_eq!(records[1].unit, Some("R".to_string()));
        assert_eq!(records[2].housenumber, Some("160".to_string()));
        assert_eq!(records[2].unit, Some("S".to_string()));

        // Case 13: Mix of semicolons and commas
        let records = generate_records(13, "170;171,172", "T,U;V");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("170".to_string()));
        assert_eq!(records[0].unit, Some("T".to_string()));
        assert_eq!(records[1].housenumber, Some("171".to_string()));
        assert_eq!(records[1].unit, Some("U".to_string()));
        assert_eq!(records[2].housenumber, Some("172".to_string()));
        assert_eq!(records[2].unit, Some("V".to_string()));

        // Case 14: empty units for some housenumbers
        let records = generate_records(14, "1234", ";A;B");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("1234".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("1234".to_string()));
        assert_eq!(records[1].unit, Some("A".to_string()));
        assert_eq!(records[2].housenumber, Some("1234".to_string()));
        assert_eq!(records[2].unit, Some("B".to_string()));

        // Case 15: empty units for some housenumbers
        let records = generate_records(15, "1234", "A;B;");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("1234".to_string()));
        assert_eq!(records[0].unit, Some("A".to_string()));
        assert_eq!(records[1].housenumber, Some("1234".to_string()));
        assert_eq!(records[1].unit, Some("B".to_string()));
        assert_eq!(records[2].housenumber, Some("1234".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 16: empty units for some housenumbers
        let records = generate_records(16, "1234;2345", ";C");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].housenumber, Some("1234".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("2345".to_string()));
        assert_eq!(records[1].unit, Some("C".to_string()));
    }
}
