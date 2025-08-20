//! Saguenay Address Matcher Implementation
//!
//! This module provides functionality to match addresses from the Saguenay region
//! CSV file with entries in the combined_addresses table.

use anyhow::Result;
use colored::Colorize;
use csv::{Reader, Writer};
use indicatif::{ProgressBar, ProgressStyle};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;

use crate::db::{
    combined::connection::{get_full_combined_addresses_table, get_full_combined_streets_table},
    get_shared_pool,
    quebec_municipalities::queries as qm_queries,
};
use crate::utils::street_names::parse_street;
use shared::types::{ParsedSaguenayAddress, SaguenayAddressCsvRecord, SaguenayAddressMatchResult};

/// Main function to run the Saguenay address matcher
pub async fn run_saguenay_address_matcher(
    input_path: PathBuf,
    output_path: PathBuf,
    verbose: bool,
) -> Result<()> {
    println!("{}", "🔍 Saguenay Address Matcher".bold().blue());
    println!("Input file: {}", input_path.display());
    println!("Output file: {}", output_path.display());
    println!();

    // Step 1: Load municipality mapping
    println!("{}", "📋 Loading municipality data...".cyan());
    let municipality_map = load_municipality_mapping().await?;
    println!("   {} municipality mappings loaded", municipality_map.len());

    // Step 2: Read input CSV
    println!("{}", "📖 Reading input CSV...".cyan());
    let input_records = read_input_csv(&input_path)?;
    println!("   {} address records read", input_records.len());

    // Step 3: Process addresses
    println!("{}", "🔄 Processing addresses...".cyan());
    let results = process_addresses(input_records, &municipality_map, verbose).await?;

    // Step 4: Write output CSV
    println!("{}", "💾 Writing output CSV...".cyan());
    write_output_csv(&output_path, &results)?;

    // Step 5: Display summary
    display_summary(&results);

    println!("{}", "✅ Processing complete!".green().bold());

    Ok(())
}

/// Load municipality name to code_int mapping from database
async fn load_municipality_mapping() -> Result<HashMap<String, i32>> {
    let pool = get_shared_pool(None).await;
    let municipalities = qm_queries::get_all_municipalities(&pool).await?;

    let mut map = HashMap::new();
    for municipality in municipalities {
        if let Some(code_int) = municipality.code_int {
            map.insert(municipality.name.clone(), code_int);
        }
    }

    Ok(map)
}

/// Read input CSV file
fn read_input_csv(input_path: &PathBuf) -> Result<Vec<SaguenayAddressCsvRecord>> {
    let file = File::open(input_path)?;
    let mut reader = Reader::from_reader(file);

    let mut records = Vec::new();
    for result in reader.deserialize() {
        let record: SaguenayAddressCsvRecord = result?;
        records.push(record);
    }

    Ok(records)
}

/// Process all addresses and match them against combined_addresses
async fn process_addresses(
    input_records: Vec<SaguenayAddressCsvRecord>,
    municipality_map: &HashMap<String, i32>,
    verbose: bool,
) -> Result<Vec<SaguenayAddressMatchResult>> {
    let pool = get_shared_pool(None).await;
    let total = input_records.len();

    // Setup progress bar
    let pb = ProgressBar::new(total as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )?
            .progress_chars("#>-"),
    );

    let mut results = Vec::new();
    let mut stats = MatchingStats::new();

    for (index, record) in input_records.iter().enumerate() {
        pb.set_position(index as u64);

        // Parse the address
        let parsed_address = match ParsedSaguenayAddress::parse(record) {
            Ok(addr) => addr,
            Err(e) => {
                if verbose {
                    eprintln!("⚠️  Failed to parse address '{}': {}", record.address, e);
                }
                results.push(create_error_result(record, format!("Parse error: {}", e)));
                stats.errors += 1;
                continue;
            }
        };

        // Get municipality code
        let municipality_code = match municipality_map.get(&parsed_address.municipality_name) {
            Some(&code) => code,
            None => {
                if verbose {
                    eprintln!(
                        "⚠️  Municipality '{}' not found in database",
                        parsed_address.municipality_name
                    );
                }
                results.push(create_error_result(
                    record,
                    format!(
                        "Municipality '{}' not found",
                        parsed_address.municipality_name
                    ),
                ));
                stats.errors += 1;
                continue;
            }
        };

        // Normalize and abbreviate street name
        let normalized_street_name =
            match normalize_street_name(&parsed_address.street_name, municipality_code) {
                Ok(name) => name,
                Err(e) => {
                    if verbose {
                        eprintln!(
                            "⚠️  Failed to normalize street name '{}': {}",
                            parsed_address.street_name, e
                        );
                    }
                    results.push(create_error_result(
                        record,
                        format!("Street normalization error: {}", e),
                    ));
                    stats.errors += 1;
                    continue;
                }
            };

        // Match against combined_addresses
        let match_result = match_address_in_database(
            &pool,
            municipality_code,
            &normalized_street_name,
            parsed_address.civic_number,
            parsed_address.civic_number_suffix.as_deref(),
            parsed_address.unit_number,
            &parsed_address.postal_code,
        )
        .await?;

        // Create result record
        let result = create_match_result(record, match_result);
        update_stats(&mut stats, &result);
        results.push(result);

        if verbose && index % 100 == 0 {
            println!("   Processed {} of {} addresses", index + 1, total);
        }
    }

    pb.finish_with_message("Processing complete");

    if verbose {
        println!("\n📊 Processing Statistics:");
        println!("   Found: {}", stats.found);
        println!("   Not found: {}", stats.not_found);
        println!("   Multiple matches: {}", stats.multiple);
        println!("   Errors: {}", stats.errors);
    }

    Ok(results)
}

/// Normalize and abbreviate street name for matching
fn normalize_street_name(street_name: &str, municipality_code: i32) -> Result<String> {
    // Parse the street name to get components
    let parsed_street = parse_street(street_name, municipality_code)?;

    // Use the normalized version for matching
    Ok(parsed_street.normalized)
}

/// Match address against combined_addresses table
async fn match_address_in_database(
    pool: &sqlx::PgPool,
    municipality_code: i32,
    normalized_street_name: &str,
    civic_number: i32,
    civic_number_suffix: Option<&str>,
    unit_number: Option<i32>,
    postal_code: &str,
) -> Result<AddressMatchResult> {
    // Query combined_addresses with join to combined_streets and pr join table
    let combined_addresses_table = get_full_combined_addresses_table();
    let combined_streets_table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT 
            ca.id as combined_address_id,
            pr_join.pr_id_provinc
        FROM {} ca
        INNER JOIN {} cs ON ca.combined_street_id = cs.id
        LEFT JOIN "{}"."combined_addresses_pr_id_provincs" pr_join ON ca.id = pr_join.combined_address_id
        WHERE cs.municipality_code = $1
          AND cs.normalized = $2
          AND ca.civic_number = $3
          AND ($4::text IS NULL OR ca.civic_number_suffix = $4)
          AND ($5::integer IS NULL OR ca.unit_number = $5)
          AND ($6::text IS NULL OR ca.postal_code = $6)
    "#,
        combined_addresses_table,
        combined_streets_table,
        crate::db::combined::connection::get_schema()
    );

    let rows = sqlx::query_as::<_, AddressMatchRow>(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .bind(civic_number)
        .bind(civic_number_suffix)
        .bind(unit_number)
        .bind(postal_code)
        .fetch_all(pool)
        .await?;

    match rows.len() {
        0 => Ok(AddressMatchResult::NotFound),
        1 => {
            let row = &rows[0];
            Ok(AddressMatchResult::Found {
                combined_address_id: row.combined_address_id,
                id_provinc: row.pr_id_provinc.clone(),
            })
        }
        _ => {
            // Multiple matches - take the first one but note it
            let row = &rows[0];
            Ok(AddressMatchResult::Multiple {
                combined_address_id: row.combined_address_id,
                id_provinc: row.pr_id_provinc.clone(),
                count: rows.len(),
            })
        }
    }
}

/// Write output CSV file
fn write_output_csv(output_path: &PathBuf, results: &[SaguenayAddressMatchResult]) -> Result<()> {
    let file = File::create(output_path)?;
    let mut writer = Writer::from_writer(file);

    for result in results {
        writer.serialize(result)?;
    }

    writer.flush()?;
    Ok(())
}

/// Display processing summary
fn display_summary(results: &[SaguenayAddressMatchResult]) {
    let total = results.len();
    let found = results.iter().filter(|r| r.match_status == "FOUND").count();
    let not_found = results
        .iter()
        .filter(|r| r.match_status == "NOT_FOUND")
        .count();
    let multiple = results
        .iter()
        .filter(|r| r.match_status == "MULTIPLE")
        .count();
    let errors = results.iter().filter(|r| r.match_status == "ERROR").count();

    println!("\n📊 {} Summary", "Final".bold().green());
    println!("   Total addresses: {}", total);
    println!(
        "   {} Found: {} ({:.1}%)",
        "✅".green(),
        found,
        (found as f64 / total as f64) * 100.0
    );
    println!(
        "   {} Not found: {} ({:.1}%)",
        "❌".red(),
        not_found,
        (not_found as f64 / total as f64) * 100.0
    );
    println!(
        "   {} Multiple: {} ({:.1}%)",
        "🔍".yellow(),
        multiple,
        (multiple as f64 / total as f64) * 100.0
    );
    println!(
        "   {} Errors: {} ({:.1}%)",
        "⚠️".red(),
        errors,
        (errors as f64 / total as f64) * 100.0
    );
}

// Helper types and functions

#[derive(Debug)]
struct MatchingStats {
    found: usize,
    not_found: usize,
    multiple: usize,
    errors: usize,
}

impl MatchingStats {
    fn new() -> Self {
        Self {
            found: 0,
            not_found: 0,
            multiple: 0,
            errors: 0,
        }
    }
}

#[derive(Debug)]
enum AddressMatchResult {
    Found {
        combined_address_id: i32,
        id_provinc: Option<String>,
    },
    Multiple {
        combined_address_id: i32,
        id_provinc: Option<String>,
        count: usize,
    },
    NotFound,
}

#[derive(Debug, sqlx::FromRow)]
struct AddressMatchRow {
    combined_address_id: i32,
    pr_id_provinc: Option<String>,
}

fn create_error_result(
    record: &SaguenayAddressCsvRecord,
    error_msg: String,
) -> SaguenayAddressMatchResult {
    SaguenayAddressMatchResult {
        access_code: record.access_code.clone(),
        address: record.address.clone(),
        municipality_name: record.municipality_name.clone(),
        postal_code: record.postal_code.clone(),
        strate: record.strate.clone(),
        combined_address_id: None,
        id_provinc: None,
        match_status: "ERROR".to_string(),
        match_details: Some(error_msg),
    }
}

fn create_match_result(
    record: &SaguenayAddressCsvRecord,
    match_result: AddressMatchResult,
) -> SaguenayAddressMatchResult {
    match match_result {
        AddressMatchResult::Found {
            combined_address_id,
            id_provinc,
        } => SaguenayAddressMatchResult {
            access_code: record.access_code.clone(),
            address: record.address.clone(),
            municipality_name: record.municipality_name.clone(),
            postal_code: record.postal_code.clone(),
            strate: record.strate.clone(),
            combined_address_id: Some(combined_address_id),
            id_provinc,
            match_status: "FOUND".to_string(),
            match_details: None,
        },
        AddressMatchResult::Multiple {
            combined_address_id,
            id_provinc,
            count,
        } => SaguenayAddressMatchResult {
            access_code: record.access_code.clone(),
            address: record.address.clone(),
            municipality_name: record.municipality_name.clone(),
            postal_code: record.postal_code.clone(),
            strate: record.strate.clone(),
            combined_address_id: Some(combined_address_id),
            id_provinc,
            match_status: "MULTIPLE".to_string(),
            match_details: Some(format!("{} matches found, using first", count)),
        },
        AddressMatchResult::NotFound => SaguenayAddressMatchResult {
            access_code: record.access_code.clone(),
            address: record.address.clone(),
            municipality_name: record.municipality_name.clone(),
            postal_code: record.postal_code.clone(),
            strate: record.strate.clone(),
            combined_address_id: None,
            id_provinc: None,
            match_status: "NOT_FOUND".to_string(),
            match_details: None,
        },
    }
}

fn update_stats(stats: &mut MatchingStats, result: &SaguenayAddressMatchResult) {
    match result.match_status.as_str() {
        "FOUND" => stats.found += 1,
        "NOT_FOUND" => stats.not_found += 1,
        "MULTIPLE" => stats.multiple += 1,
        "ERROR" => stats.errors += 1,
        _ => {}
    }
}
