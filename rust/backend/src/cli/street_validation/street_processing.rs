use anyhow::Result;
use colored::*;

use crate::cli::street_validation::models::{
    AllParsedStreetNamesByDataSource, AllStreetNamesByDataSource,
};
use crate::cli::street_validation::persistence::CombinedStreetData;
use crate::db::combined::queries::{insert_combined_street, record_combined_street_validation};
use crate::utils::street_names::parse_street_name;
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationType,
};
use shared::types::combined_streets::CombinedStreet;

/// Process streets that are present in all sources
pub async fn process_perfect_matches(
    normalized_street_names_in_all_sources: &[String],
    all_parsed_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
    all_street_names_by_data_source: &AllStreetNamesByDataSource,
    municipality_code: i32,
    existing_data: &CombinedStreetData,
) -> Result<()> {
    println!("\n{}", "Processing perfect matches...".bold().green());
    println!(
        "   Found {} streets present in all sources",
        normalized_street_names_in_all_sources.len()
    );

    let mut new_streets_added = 0;
    let mut existing_streets_skipped = 0;
    let mut needs_correction_skipped = 0;

    // Process each perfect match
    for (idx, normalized_street_name) in normalized_street_names_in_all_sources.iter().enumerate() {
        if existing_data.has_street(&normalized_street_name) {
            existing_streets_skipped += 1;
            println!(
                "   [{}/{}] Street already exists: {}",
                idx + 1,
                normalized_street_names_in_all_sources.len(),
                normalized_street_name
            );
        } else {
            // Find the original street name from sources
            // This will get the original name from first data source having this street
            // except for Property Registry, which have uppercase street names,
            // and AQ Geo Routes, which have lowercase street names.
            match find_original_street_name(
                normalized_street_name,
                all_parsed_street_names_by_data_source,
            ) {
                Ok(original_street_name) => {
                    // Process streets with proper names
                    new_streets_added += 1;
                    println!(
                        "   [{}/{}] {} Processing perfect match: {}",
                        idx + 1,
                        normalized_street_names_in_all_sources.len(),
                        "✓".green(),
                        original_street_name.green()
                    );

                    // Collect all source-specific street names
                    let (pr_name, osm_name, aq_name, stat_can_name, quebec_odonym_name, dgeq_no) =
                        collect_source_names(
                            normalized_street_name,
                            all_parsed_street_names_by_data_source,
                            all_street_names_by_data_source,
                        );

                    // Save the perfect match to the database with source-specific names
                    if let Err(e) = save_perfect_match_street_with_sources(
                        &original_street_name,
                        municipality_code,
                        existing_data,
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
                            original_street_name,
                            e.to_string().red()
                        );
                    }
                }
                Err(error_message) => {
                    needs_correction_skipped += 1;
                    println!(
                        "   [{}/{}] {} Skipping street: {} ({})",
                        idx + 1,
                        normalized_street_names_in_all_sources.len(),
                        "⚠️".yellow(),
                        normalized_street_name.yellow(),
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
    normalized_street_name: &str,
    all_parsed_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
    all_street_names_by_data_source: &AllStreetNamesByDataSource,
) -> (
    Option<String>, // property_registry_street_name
    Option<String>, // openstreetmap_street_name
    Option<String>, // aq_route_street_name
    Option<String>, // stat_can_oda_street_name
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
    if let Some(parsed_street_name) = all_parsed_street_names_by_data_source
        .get("Property Registry")
        .unwrap()
        .get(normalized_street_name)
    {
        pr_name = Some(parsed_street_name.original.clone());
    }

    // Collect OpenStreetMap name and alt_names
    if let Some(parsed_street_name) = all_parsed_street_names_by_data_source
        .get("OpenStreetMap")
        .unwrap()
        .get(normalized_street_name)
    {
        osm_name = Some(parsed_street_name.original.clone());
    }

    // Collect Adresses Quebec name
    if let Some(parsed_street_name) = all_parsed_street_names_by_data_source
        .get("AQ Geo Routes")
        .unwrap()
        .get(normalized_street_name)
    {
        aq_name = Some(parsed_street_name.original.clone());
    }

    // Collect Statistics Canada ODA name
    if let Some(parsed_street_name) = all_parsed_street_names_by_data_source
        .get("Statistics Canada ODA")
        .unwrap()
        .get(normalized_street_name)
    {
        stat_can_name = Some(parsed_street_name.original.clone());
    }

    // Collect Quebec Odonym name
    if let Some(parsed_street_name) = all_parsed_street_names_by_data_source
        .get("Quebec Odonyms")
        .unwrap()
        .get(normalized_street_name)
    {
        quebec_odonym_name = Some(parsed_street_name.original.clone());
    }

    // Collect DGEQ name and sequence number
    if let Some(data_source_street_name) = all_street_names_by_data_source
        .dgeq
        .get(normalized_street_name)
    {
        dgeq_no = Some(data_source_street_name.dgeq_odonym_no_sequence);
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

/// Save a street with all source-specific names
pub async fn save_perfect_match_street_with_sources(
    street_name: &str,
    municipality_code: i32,
    existing_data: &CombinedStreetData,
    property_registry_name: Option<&str>,
    openstreetmap_name: Option<&str>,
    aq_route_name: Option<&str>,
    stat_can_oda_name: Option<&str>,
    quebec_odonym_name: Option<&str>,
    dgeq_odonym_no_sequence: Option<i32>,
    alt_names: Vec<String>,
) -> Result<()> {
    let parsed_street_name = parse_street_name(street_name, municipality_code)?;

    // Check if we have an existing street
    if !existing_data.has_street(&parsed_street_name.normalized) {
        println!(
            "  {} Creating new combined street for perfect match: {}",
            "✓".green(),
            street_name
        );

        // Create a new combined street with all sources set to true
        let mut new_street = CombinedStreet::new(&parsed_street_name).with_sources(
            true, // property_registry
            true, // quebec_odonyms
            true, // openstreetmap
            true, // stat_can_oda
            true, // dgeq
            true, // adresses_quebec
        );

        // Add source-specific names
        new_street = new_street.with_source_names(
            property_registry_name,
            openstreetmap_name,
            aq_route_name,
            stat_can_oda_name,
            quebec_odonym_name,
            dgeq_odonym_no_sequence,
        );

        // Add alternate names if any
        if !alt_names.is_empty() {
            new_street = new_street.with_alt_names(alt_names);
        }

        // Insert the new street
        let street_id = insert_combined_street(&new_street).await?;

        // Create a "keep" validation record for this perfect match
        let validation = CombinedStreetValidation::new(
            CombinedStreetValidationType::Keep,
            municipality_code,
            Some(street_name),
            None,
        )
        .with_related_sources(true, true, true, true, true, true)
        .with_action_details("Perfect match across all sources")
        .with_combined_street_id(street_id);

        // Save the validation
        let validation_id = record_combined_street_validation(&validation).await?;
        println!(
            "  {} Street validation saved with ID: {}",
            "✓".green(),
            validation_id
        );
    } else {
        println!("  Street already exists in database: {}", street_name);
    }

    Ok(())
}

/// Find the original street name with proper capitalization and accents
/// Prioritizes Quebec Odonyms as the official source, and avoids Property Registry
/// which has uppercase street names and AQ Geo Routes which typically has
/// lowercase street names
pub fn find_original_street_name(
    normalized_street: &str,
    all_parsed_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
) -> Result<String, String> {
    for (data_source_name, parsed_street_names) in all_parsed_street_names_by_data_source {
        if data_source_name != "Property Registry"
            && data_source_name != "AQ Geo Routes"
            && parsed_street_names.contains_key(normalized_street)
        {
            return Ok(parsed_street_names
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
