use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::save_perfect_match_combined_with_sources;
use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};

/// Process streets that are present in all sources
pub async fn process_perfect_matches(
    normalizeds_with_all_sources: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
) -> Result<()> {
    println!("\n{}", "Processing perfect matches...".bold().green());
    println!(
        "   Found {} streets present in all sources",
        normalizeds_with_all_sources.len()
    );

    let mut sorted_normalizeds_with_all_sources: Vec<String> = normalizeds_with_all_sources
        .iter()
        .map(|s| s.clone())
        .collect();
    sorted_normalizeds_with_all_sources.sort();

    let mut new_streets_added = 0;
    let mut existing_streets_skipped = 0;
    let mut needs_correction_skipped = 0;

    // Process each perfect match
    for (idx, normalized) in sorted_normalizeds_with_all_sources.iter().enumerate() {
        if existing_data.has_combined(normalized) {
            existing_streets_skipped += 1;
            println!(
                "   [{}/{}] Street already exists: {}",
                idx + 1,
                normalizeds_with_all_sources.len(),
                normalized
            );
        } else {
            // Find the original street name from sources
            // This will get the original name from first data source having this street
            // except for Property Registry, which have uppercase street names,
            // and AQ Geo Routes, which have lowercase street names.
            match find_original_name(normalized, all_parsed_streets_by_data_source) {
                Ok(original_street) => {
                    // Process streets with proper names
                    new_streets_added += 1;
                    println!(
                        "   [{}/{}] {} Processing perfect match: {}",
                        idx + 1,
                        normalizeds_with_all_sources.len(),
                        "✓".green(),
                        original_street.green()
                    );

                    // Collect all source-specific street names
                    let (pr_name, osm_name, aq_name, stat_can_name, quebec_odonym_name, dgeq_no) =
                        collect_source_names(
                            normalized,
                            all_parsed_streets_by_data_source,
                            all_streets_by_data_source,
                        );

                    // Save the perfect match to the database with source-specific names
                    if let Err(e) = save_perfect_match_combined_with_sources(
                        &original_street,
                        municipality_code,
                        pr_name.as_deref(),
                        osm_name.as_deref(),
                        aq_name.as_deref(),
                        stat_can_name.as_deref(),
                        quebec_odonym_name.as_deref(),
                        dgeq_no,
                        Vec::new(),
                    )
                    .await
                    {
                        println!(
                            "   {} Error saving perfect match {}: {}",
                            "❌".red(),
                            original_street,
                            e.to_string().red()
                        );
                    }
                }
                Err(error_message) => {
                    needs_correction_skipped += 1;
                    println!(
                        "   [{}/{}] {} Skipping street: {} ({})",
                        idx + 1,
                        normalizeds_with_all_sources.len(),
                        "⚠️".yellow(),
                        normalized.yellow(),
                        error_message.dimmed()
                    );
                }
            }
        }
    }

    println!(
        "   {} Perfect matches processed: {} new streets added, {} existing streets skipped",
        "✓".green(),
        new_streets_added,
        existing_streets_skipped
    );

    if needs_correction_skipped > 0 {
        println!(
            "   {} Warning: {} streets need capitalization correction and were skipped",
            "⚠️".yellow(),
            needs_correction_skipped
        );
    }

    Ok(())
}

/// Collect all source-specific street names for a given normalized street name
fn collect_source_names(
    normalized: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
) -> (
    Option<String>, // property_registry_street
    Option<String>, // openstreetmap_street
    Option<String>, // aq_route_street
    Option<String>, // stat_can_oda_street
    Option<String>, // quebec_odonym_name
    Option<i32>,    // dgeq_odonym_no_sequence
) {
    let mut pr_name = None;
    let mut osm_name = None;
    let mut aq_name = None;
    let mut stat_can_name = None;
    let mut quebec_odonym_name = None;
    let mut dgeq_no = None;

    // Collect Property Registry name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("Property Registry") {
        if let Some(parsed_street) = data_source.get(normalized) {
            pr_name = Some(parsed_street.original.clone());
        }
    }

    // Collect OpenStreetMap name and alt_names
    if let Some(data_source) = all_parsed_streets_by_data_source.get("OpenStreetMap") {
        if let Some(parsed_street) = data_source.get(normalized) {
            osm_name = Some(parsed_street.original.clone());
        }
    }

    // Collect Adresses Quebec name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("AQ Geo Routes") {
        if let Some(parsed_street) = data_source.get(normalized) {
            aq_name = Some(parsed_street.original.clone());
        }
    }

    // Collect Statistics Canada ODA name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("Statistics Canada ODA") {
        if let Some(parsed_street) = data_source.get(normalized) {
            stat_can_name = Some(parsed_street.original.clone());
        }
    }

    // Collect Quebec Odonym name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("Quebec Odonyms") {
        if let Some(parsed_street) = data_source.get(normalized) {
            quebec_odonym_name = Some(parsed_street.original.clone());
        }
    }

    // Collect DGEQ name and sequence number
    if let Some(data_source_street) = all_streets_by_data_source.dgeq.get(normalized) {
        dgeq_no = Some(data_source_street.dgeq_odonym_no_sequence);
    }

    // Add all variant names to alt_names if they're different from each other
    let mut all_names = Vec::new();
    if let Some(name) = &pr_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &osm_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &aq_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &stat_can_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &quebec_odonym_name {
        all_names.push(name.clone());
    }

    (
        pr_name,
        osm_name,
        aq_name,
        stat_can_name,
        quebec_odonym_name,
        dgeq_no,
    )
}

/// Find the original street name with proper capitalization and accents
/// Prioritizes Quebec Odonyms as the official source, and avoids Property Registry
/// which has uppercase street names and AQ Geo Routes which typically has
/// lowercase street names. Also avoids Statistics Canada ODA if it's empty for the municipality.
pub fn find_original_name(
    normalized_street: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<String, String> {
    // Check if Statistics Canada ODA is empty to exclude it from consideration
    let stat_can_oda_is_empty = all_parsed_streets_by_data_source
        .get("Statistics Canada ODA")
        .map(|streets| streets.is_empty())
        .unwrap_or(true);

    for (data_source_name, parsed_streets) in all_parsed_streets_by_data_source {
        // Skip problematic sources
        if data_source_name == "Property Registry" || data_source_name == "AQ Geo Routes" {
            continue;
        }

        // Skip Statistics Canada ODA if it's empty
        if data_source_name == "Statistics Canada ODA" && stat_can_oda_is_empty {
            continue;
        }

        if parsed_streets.contains_key(normalized_street) {
            return Ok(parsed_streets
                .get(normalized_street)
                .unwrap()
                .original
                .clone());
        }
    }

    // If not found in any source, return an error
    Err(format!(
        "No proper name found for street: {}",
        normalized_street
    ))
}
