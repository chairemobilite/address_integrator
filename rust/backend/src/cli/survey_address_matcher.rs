//! Survey Address Matcher Implementation
//!
//! This module provides functionality to match addresses from survey region
//! CSV files with entries in the combined_addresses table.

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
    property_registry::connection::get_full_property_registry_table,
    quebec_municipalities::{connection::get_full_municipalities_table, queries as qm_queries},
};
use crate::utils::street_names::parse_street;
use shared::types::{ParsedSurveyAddress, SurveyAddressCsvRecord, SurveyAddressMatchResult};
use shared::utils::format_unabbreviated_address_unit_civic_suffix_with_street_name;

/// Main function to run the survey address matcher
pub async fn run_survey_address_matcher(
    input_path: PathBuf,
    output_path: PathBuf,
    verbose: bool,
) -> Result<()> {
    println!("{}", "🔍 Survey Address Matcher".bold().blue());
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
fn read_input_csv(input_path: &PathBuf) -> Result<Vec<SurveyAddressCsvRecord>> {
    let file = File::open(input_path)?;
    let mut reader = Reader::from_reader(file);

    let mut records = Vec::new();
    for result in reader.deserialize() {
        let record: SurveyAddressCsvRecord = result?;
        records.push(record);
    }

    Ok(records)
}

/// Process all addresses and match them against combined_addresses
async fn process_addresses(
    input_records: Vec<SurveyAddressCsvRecord>,
    municipality_map: &HashMap<String, i32>,
    verbose: bool,
) -> Result<Vec<SurveyAddressMatchResult>> {
    let pool = get_shared_pool(None).await;

    // Parse and normalize every record first (None when it cannot be looked up)
    let keys: Vec<Option<AddressKey>> = input_records
        .iter()
        .map(|record| build_address_key(record, municipality_map, verbose))
        .collect();

    // One query per municipality for all its streets and civic numbers
    let mut lookups: HashMap<i32, (Vec<String>, Vec<i32>)> = HashMap::new();
    for key in keys.iter().flatten() {
        let (streets, civics) = lookups.entry(key.municipality_code).or_default();
        streets.push(key.normalized_street_name.clone());
        civics.push(key.civic_number);
    }

    let pb = ProgressBar::new(lookups.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} municipalities ({eta})",
            )?
            .progress_chars("#>-"),
    );

    let mut rows_by_municipality: HashMap<i32, Vec<AddressMatchRow>> = HashMap::new();
    for (municipality_code, (streets, civics)) in lookups {
        let rows =
            fetch_municipality_candidates(&pool, municipality_code, &streets, &civics).await?;
        rows_by_municipality.insert(municipality_code, rows);
        pb.inc(1);
    }
    pb.finish_with_message("Processing complete");

    let mut results = Vec::with_capacity(input_records.len());
    let mut stats = MatchingStats::new();
    for (record, key) in input_records.iter().zip(keys) {
        let Some(key) = key else {
            results.push(create_error_result(record, String::new()));
            stats.not_found += 1;
            continue;
        };
        let rows = rows_by_municipality
            .get(&key.municipality_code)
            .map_or(&[][..], Vec::as_slice);
        let result = create_match_result(record, find_match(rows, &key));
        update_stats(&mut stats, &result);
        results.push(result);
    }

    if verbose {
        println!("\n📊 Processing Statistics:");
        println!("   Found: {}", stats.found);
        println!("   Not found: {}", stats.not_found);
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

/// Lookup key of a CSV record: municipality code, normalized street name and civic parts
#[derive(Debug)]
struct AddressKey {
    municipality_code: i32,
    normalized_street_name: String,
    civic_number: i32,
    civic_number_suffix: Option<String>,
    unit_number: Option<i32>,
    postal_code: String,
}

/// Parse a CSV record and normalize its street name into an [`AddressKey`].
///
/// # Arguments
/// * `record` - The CSV record
/// * `municipality_map` - Municipality name to code_int mapping
/// * `verbose` - Print the reason when the record cannot be looked up
///
/// Returns `None` on parse, unknown municipality or street normalization errors.
fn build_address_key(
    record: &SurveyAddressCsvRecord,
    municipality_map: &HashMap<String, i32>,
    verbose: bool,
) -> Option<AddressKey> {
    let parsed_address = match ParsedSurveyAddress::parse(record) {
        Ok(addr) => addr,
        Err(e) => {
            if verbose {
                eprintln!("⚠️  Failed to parse address '{}': {}", record.address, e);
            }
            return None;
        }
    };
    let Some(&municipality_code) = municipality_map.get(&parsed_address.municipality_name) else {
        if verbose {
            eprintln!(
                "⚠️  Municipality '{}' not found in database",
                parsed_address.municipality_name
            );
        }
        return None;
    };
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
                return None;
            }
        };
    Some(AddressKey {
        municipality_code,
        normalized_street_name,
        civic_number: parsed_address.civic_number,
        civic_number_suffix: parsed_address.civic_number_suffix,
        unit_number: parsed_address.unit_number,
        postal_code: parsed_address.postal_code,
    })
}

/// Pick the combined address matching `key` among the candidate rows, in their query order.
///
/// Same conditions as the SQL filter: equal normalized street and civic number, and equal
/// suffix and unit when the key has them. The postal code is always compared, so a row
/// without postal code never matches. The first matching row is kept when several match.
///
/// # Arguments
/// * `rows` - Candidate rows of the key's municipality
/// * `key` - The CSV record lookup key
fn find_match(rows: &[AddressMatchRow], key: &AddressKey) -> AddressMatchResult {
    let mut matches = rows.iter().filter(|row| {
        row.street_normalized == key.normalized_street_name
            && row.civic_number == key.civic_number
            && key
                .civic_number_suffix
                .as_ref()
                .is_none_or(|suffix| row.civic_number_suffix.as_ref() == Some(suffix))
            && key
                .unit_number
                .is_none_or(|unit| row.unit_number == Some(unit))
            && row.postal_code.as_ref() == Some(&key.postal_code)
    });
    match (matches.next(), matches.next()) {
        (None, _) => AddressMatchResult::NotFound,
        (Some(row), None) => AddressMatchResult::Found { row: row.clone() },
        (Some(row), Some(_)) => AddressMatchResult::Multiple { row: row.clone() },
    }
}

/// Fetch the combined addresses of a municipality on any of the given streets and civic numbers.
///
/// # Arguments
/// * `pool` - Database pool
/// * `municipality_code` - Municipality code_int
/// * `normalized_street_names` - Normalized street names of the CSV records
/// * `civic_numbers` - Civic numbers of the CSV records
async fn fetch_municipality_candidates(
    pool: &sqlx::PgPool,
    municipality_code: i32,
    normalized_street_names: &[String],
    civic_numbers: &[i32],
) -> Result<Vec<AddressMatchRow>> {
    // Query combined_addresses with join to combined_streets, pr join table, and property registry for lat/lon
    let combined_addresses_table = get_full_combined_addresses_table();
    let combined_streets_table = get_full_combined_streets_table();
    let municipalities_table = get_full_municipalities_table();
    let property_registry_table = get_full_property_registry_table();

    let query = format!(
        r#"
        SELECT 
            ca.id as combined_address_id,
            ca.combined_street_id,
            pr_join.pr_id_provinc,
            cs.municipality_code,
            ca.unit_number,
            ca.civic_number,
            ca.civic_number_suffix,
            cs.corrected as corrected_name,
            cs.normalized as street_normalized,
            ca.postal_municipality_name,
            ca.postal_code,
            ST_Y(pr.geog::geometry) as latitude,
            ST_X(pr.geog::geometry) as longitude,
            pr.geog_changed_entrance_aligned,
            pr.geog_approximate,
            pr.geog_approximate_max_error_distance_m,
            qm.name as municipality_name
        FROM {} ca
        INNER JOIN {} cs ON ca.combined_street_id = cs.id
        LEFT JOIN "{}"."combined_addresses_pr_id_provincs" pr_join ON ca.id = pr_join.combined_address_id
        LEFT JOIN {} pr ON pr_join.pr_id_provinc = pr.id_provinc
        LEFT JOIN {} qm ON cs.municipality_code = qm.code_int
        WHERE cs.municipality_code = $1
          AND cs.normalized = ANY($2)
          AND ca.civic_number = ANY($3)
    "#,
        combined_addresses_table,
        combined_streets_table,
        crate::db::combined::connection::get_schema(),
        property_registry_table,
        municipalities_table
    );

    let rows = sqlx::query_as::<_, AddressMatchRow>(&query)
        .bind(municipality_code)
        .bind(normalized_street_names)
        .bind(civic_numbers)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Write output CSV file
fn write_output_csv(output_path: &PathBuf, results: &[SurveyAddressMatchResult]) -> Result<()> {
    let file = File::create(output_path)?;
    let mut writer = Writer::from_writer(file);

    for result in results {
        writer.serialize(result)?;
    }

    writer.flush()?;
    Ok(())
}

/// Display processing summary
fn display_summary(results: &[SurveyAddressMatchResult]) {
    let total = results.len();
    let found = results.iter().filter(|r| r.id_provinc.is_some()).count();
    let not_found = results.iter().filter(|r| r.id_provinc.is_none()).count();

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
}

// Helper types and functions

#[derive(Debug)]
struct MatchingStats {
    found: usize,
    not_found: usize,
}

impl MatchingStats {
    fn new() -> Self {
        Self {
            found: 0,
            not_found: 0,
        }
    }
}

#[derive(Debug)]
enum AddressMatchResult {
    Found { row: AddressMatchRow },
    Multiple { row: AddressMatchRow },
    NotFound,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct AddressMatchRow {
    street_normalized: String,
    combined_address_id: i32,
    combined_street_id: i32,
    pr_id_provinc: Option<String>,
    municipality_code: i32,
    unit_number: Option<i32>,
    civic_number: i32,
    civic_number_suffix: Option<String>,
    corrected_name: String,
    postal_municipality_name: Option<String>,
    postal_code: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    geog_changed_entrance_aligned: Option<bool>,
    geog_approximate: Option<bool>,
    geog_approximate_max_error_distance_m: Option<i32>,
    municipality_name: String,
}

fn create_error_result(
    record: &SurveyAddressCsvRecord,
    _error_msg: String,
) -> SurveyAddressMatchResult {
    SurveyAddressMatchResult {
        access_code: record.access_code.clone(),
        strate: record.strate.clone(),
        combined_address_id: None,
        combined_street_id: None,
        id_provinc: None,
        municipality_code: None,
        unit_number: None,
        civic_number: None,
        civic_number_suffix: None,
        corrected_name: None,
        postal_municipality_name: None,
        postal_code: None,
        latitude: None,
        longitude: None,
        geog_changed_entrance_aligned: None,
        geog_approximate: None,
        geog_approximate_max_error_distance_m: None,
        municipality_name: None,
        full_street_address_line1: None,
        original_address: record.address.clone(),
        original_municipality_name: record.municipality_name.clone(),
        original_postal_code: record.postal_code.clone(),
    }
}

fn create_match_result(
    record: &SurveyAddressCsvRecord,
    match_result: AddressMatchResult,
) -> SurveyAddressMatchResult {
    match match_result {
        AddressMatchResult::Found { row } => SurveyAddressMatchResult {
            access_code: record.access_code.clone(),
            strate: record.strate.clone(),
            combined_address_id: Some(row.combined_address_id),
            combined_street_id: Some(row.combined_street_id),
            id_provinc: row.pr_id_provinc,
            municipality_code: Some(row.municipality_code),
            unit_number: row.unit_number,
            civic_number: Some(row.civic_number),
            civic_number_suffix: row.civic_number_suffix.clone(),
            corrected_name: Some(row.corrected_name.clone()),
            postal_municipality_name: row.postal_municipality_name,
            postal_code: row.postal_code,
            latitude: row.latitude,
            longitude: row.longitude,
            geog_changed_entrance_aligned: row.geog_changed_entrance_aligned,
            geog_approximate: row.geog_approximate,
            geog_approximate_max_error_distance_m: row.geog_approximate_max_error_distance_m,
            municipality_name: Some(row.municipality_name),
            full_street_address_line1:
                format_unabbreviated_address_unit_civic_suffix_with_street_name(
                    row.unit_number,
                    Some(row.civic_number),
                    row.civic_number_suffix.as_deref(),
                    Some(&row.corrected_name),
                ),
            original_address: record.address.clone(),
            original_municipality_name: record.municipality_name.clone(),
            original_postal_code: record.postal_code.clone(),
        },
        AddressMatchResult::Multiple { row } => SurveyAddressMatchResult {
            access_code: record.access_code.clone(),
            strate: record.strate.clone(),
            combined_address_id: Some(row.combined_address_id),
            combined_street_id: Some(row.combined_street_id),
            id_provinc: row.pr_id_provinc,
            municipality_code: Some(row.municipality_code),
            unit_number: row.unit_number,
            civic_number: Some(row.civic_number),
            civic_number_suffix: row.civic_number_suffix.clone(),
            corrected_name: Some(row.corrected_name.clone()),
            postal_municipality_name: row.postal_municipality_name,
            postal_code: row.postal_code,
            latitude: row.latitude,
            longitude: row.longitude,
            geog_changed_entrance_aligned: row.geog_changed_entrance_aligned,
            geog_approximate: row.geog_approximate,
            geog_approximate_max_error_distance_m: row.geog_approximate_max_error_distance_m,
            municipality_name: Some(row.municipality_name),
            full_street_address_line1:
                format_unabbreviated_address_unit_civic_suffix_with_street_name(
                    row.unit_number,
                    Some(row.civic_number),
                    row.civic_number_suffix.as_deref(),
                    Some(&row.corrected_name),
                ),
            original_address: record.address.clone(),
            original_municipality_name: record.municipality_name.clone(),
            original_postal_code: record.postal_code.clone(),
        },
        AddressMatchResult::NotFound => SurveyAddressMatchResult {
            access_code: record.access_code.clone(),
            strate: record.strate.clone(),
            combined_address_id: None,
            combined_street_id: None,
            id_provinc: None,
            municipality_code: None,
            unit_number: None,
            civic_number: None,
            civic_number_suffix: None,
            corrected_name: None,
            postal_municipality_name: None,
            postal_code: None,
            latitude: None,
            longitude: None,
            geog_changed_entrance_aligned: None,
            geog_approximate: None,
            geog_approximate_max_error_distance_m: None,
            municipality_name: None,
            full_street_address_line1: None,
            original_address: record.address.clone(),
            original_municipality_name: record.municipality_name.clone(),
            original_postal_code: record.postal_code.clone(),
        },
    }
}

fn update_stats(stats: &mut MatchingStats, result: &SurveyAddressMatchResult) {
    if result.id_provinc.is_some() {
        stats.found += 1;
    } else {
        stats.not_found += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(
        id: i32,
        street: &str,
        civic: i32,
        suffix: Option<&str>,
        unit: Option<i32>,
        postal: Option<&str>,
    ) -> AddressMatchRow {
        AddressMatchRow {
            street_normalized: street.to_string(),
            combined_address_id: id,
            combined_street_id: 1,
            pr_id_provinc: None,
            municipality_code: 66023,
            unit_number: unit,
            civic_number: civic,
            civic_number_suffix: suffix.map(str::to_string),
            corrected_name: street.to_string(),
            postal_municipality_name: None,
            postal_code: postal.map(str::to_string),
            latitude: None,
            longitude: None,
            geog_changed_entrance_aligned: None,
            geog_approximate: None,
            geog_approximate_max_error_distance_m: None,
            municipality_name: "Montréal".to_string(),
        }
    }

    fn key(
        street: &str,
        civic: i32,
        suffix: Option<&str>,
        unit: Option<i32>,
        postal: &str,
    ) -> AddressKey {
        AddressKey {
            municipality_code: 66023,
            normalized_street_name: street.to_string(),
            civic_number: civic,
            civic_number_suffix: suffix.map(str::to_string),
            unit_number: unit,
            postal_code: postal.to_string(),
        }
    }

    /// Returns ("found" | "multiple" | "not_found", combined_address_id of the kept row)
    fn outcome(result: AddressMatchResult) -> (&'static str, Option<i32>) {
        match result {
            AddressMatchResult::Found { row } => ("found", Some(row.combined_address_id)),
            AddressMatchResult::Multiple { row } => ("multiple", Some(row.combined_address_id)),
            AddressMatchResult::NotFound => ("not_found", None),
        }
    }

    #[test]
    fn test_find_match() {
        let rows = vec![
            row(1, "rue des pins", 10, None, None, Some("H1H1H1")),
            row(2, "rue des pins", 12, Some("A"), Some(3), Some("H1H1H1")),
            row(3, "rue des pins", 12, Some("B"), Some(4), Some("H1H1H1")),
            row(4, "rue des pins", 14, None, None, None),
            row(5, "rue des ormes", 10, None, None, Some("H1H1H1")),
        ];
        let cases = [
            // (key, expected outcome)
            (
                key("rue des pins", 10, None, None, "H1H1H1"),
                ("found", Some(1)),
            ),
            (
                key("rue des pins", 12, None, None, "H1H1H1"),
                ("multiple", Some(2)),
            ),
            (
                key("rue des pins", 12, Some("B"), None, "H1H1H1"),
                ("found", Some(3)),
            ),
            (
                key("rue des pins", 12, None, Some(3), "H1H1H1"),
                ("found", Some(2)),
            ),
            (
                key("rue des pins", 12, Some("A"), Some(4), "H1H1H1"),
                ("not_found", None),
            ),
            (
                key("rue des pins", 10, Some("A"), None, "H1H1H1"),
                ("not_found", None),
            ),
            (
                key("rue des pins", 10, None, Some(1), "H1H1H1"),
                ("not_found", None),
            ),
            (
                key("rue des pins", 10, None, None, "H2H2H2"),
                ("not_found", None),
            ),
            (key("rue des pins", 14, None, None, ""), ("not_found", None)),
            (
                key("rue des ormes", 10, None, None, "H1H1H1"),
                ("found", Some(5)),
            ),
            (
                key("rue des erables", 10, None, None, "H1H1H1"),
                ("not_found", None),
            ),
        ];
        for (key, expected) in cases {
            assert_eq!(outcome(find_match(&rows, &key)), expected, "{key:?}");
        }
    }
}
