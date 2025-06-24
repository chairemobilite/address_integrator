use anyhow::Result;
use colored::*;
use shared::types::CombinedStreetValidationType;
use std::io::{self, Write};

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::get_sources_for_normalized;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::db::combined::queries::{upsert_combined, upsert_validation};
use shared::types::combined_streets::CombinedStreet;

/// Process "edit" action for a street - allows user to manually correct the street name
pub async fn process_edit_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    _all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<()> {
    println!("\n--- Edit Street Name ---");
    println!("  Current street name: {}", street_name.cyan());
    println!("  Current normalized:  {}", normalized.dimmed());

    // Prompt user for the corrected street name
    println!("\n  Enter the corrected street name (or press Enter with empty input to cancel):");
    print!("  > ");
    io::stdout().flush()?;

    // Read user input normally
    let mut corrected_name = String::new();
    io::stdin().read_line(&mut corrected_name)?;

    // Validate the input
    if corrected_name.trim().is_empty() {
        println!("  {} Empty street name is not allowed", "❌".red());
        return Ok(());
    }

    let corrected_name = corrected_name.trim().to_string();

    // Parse the corrected street name
    let corrected_parsed =
        match crate::utils::street_names::parse_street(&corrected_name, municipality_code) {
            Ok(parsed) => parsed,
            Err(e) => {
                println!(
                    "  {} Error parsing corrected street name: {}",
                    "❌".red(),
                    e
                );
                return Ok(());
            }
        };

    println!(
        "  {} Corrected street name: {}",
        "✓".green(),
        corrected_name.green()
    );
    println!(
        "  Corrected normalized:  {}",
        corrected_parsed.normalized.dimmed()
    );

    // Check if there's already a combined street for this normalized name
    if let Some(existing_combined_street) = existing_data.get_combined_simplified(normalized) {
        // Case 1: Combined street already exists - update it
        println!("  Updating existing combined street");

        update_existing_combined_street(
            existing_combined_street.id.unwrap(),
            &corrected_parsed,
            all_parsed_streets_by_data_source,
            normalized,
        )
        .await?;

        // Create edit validation
        create_edit_validation(
            street_name,
            &corrected_name,
            existing_combined_street.id.unwrap(),
            municipality_code,
            sources,
        )
        .await?;
    } else {
        // Case 2: Combined street doesn't exist - create a new one
        println!(
            "  {} Creating new combined street with corrected name",
            "🆕".yellow()
        );

        let combined_street_id = create_combined_street_with_corrected_name(
            &corrected_parsed,
            all_parsed_streets_by_data_source,
            normalized,
        )
        .await?;

        // Create edit validation
        create_edit_validation(
            street_name,
            &corrected_name,
            combined_street_id,
            municipality_code,
            sources,
        )
        .await?;
    }

    println!("  {} Edit action completed successfully", "✅".green());
    Ok(())
}

/// Update an existing combined street with the corrected name
async fn update_existing_combined_street(
    combined_street_id: i32,
    corrected_parsed: &shared::types::parsed_street::ParsedStreet,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    original_normalized: &str,
) -> Result<()> {
    // Determine which sources this street appears in
    let sources_for_normalized =
        get_sources_for_normalized(original_normalized, all_parsed_streets_by_data_source);

    let in_property_registry = sources_for_normalized.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources_for_normalized.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources_for_normalized.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources_for_normalized.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources_for_normalized.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources_for_normalized.contains(&"AQ Geo Routes".to_string());

    // Get original names from sources for the source-specific fields
    let property_registry_name = if in_property_registry {
        all_parsed_streets_by_data_source
            .get("Property Registry")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let openstreetmap_name = if in_openstreetmap {
        all_parsed_streets_by_data_source
            .get("OpenStreetMap")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let aq_route_name = if in_adresses_quebec {
        all_parsed_streets_by_data_source
            .get("AQ Geo Routes")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let stat_can_oda_name = if in_stat_can_oda {
        all_parsed_streets_by_data_source
            .get("Statistics Canada ODA")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let quebec_odonym_name = if in_quebec_odonyms {
        all_parsed_streets_by_data_source
            .get("Quebec Odonyms")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    // Note: DGEQ odonym_no_sequence would need to be fetched from all_streets_by_data_source
    // but we don't have access to it in this function. For now, we'll leave it as None.
    let dgeq_odonym_no_sequence = None;

    // Create updated combined street with corrected parsed data
    let mut updated_street = CombinedStreet::new(corrected_parsed)
        .with_sources(
            in_property_registry,
            in_quebec_odonyms,
            in_openstreetmap,
            in_stat_can_oda,
            in_dgeq,
            in_adresses_quebec,
        )
        .with_source_names(
            property_registry_name,
            openstreetmap_name,
            aq_route_name,
            stat_can_oda_name,
            quebec_odonym_name,
            dgeq_odonym_no_sequence,
        );

    // Set the ID for updating existing record
    updated_street.id = Some(combined_street_id);

    // Update the street
    let (combined_id, operation) = upsert_combined(&updated_street).await?;

    let operation_verb = match operation {
        "insert" => "created",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Combined street {} with ID: {}",
        "✓".green(),
        operation_verb,
        combined_id
    );

    Ok(())
}

/// Create a new combined street with the corrected name
async fn create_combined_street_with_corrected_name(
    corrected_parsed: &shared::types::parsed_street::ParsedStreet,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    original_normalized: &str,
) -> Result<i32> {
    // Determine which sources this street appears in
    let sources_for_normalized =
        get_sources_for_normalized(original_normalized, all_parsed_streets_by_data_source);

    let in_property_registry = sources_for_normalized.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources_for_normalized.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources_for_normalized.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources_for_normalized.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources_for_normalized.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources_for_normalized.contains(&"AQ Geo Routes".to_string());

    // Get original names from sources for the source-specific fields
    let property_registry_name = if in_property_registry {
        all_parsed_streets_by_data_source
            .get("Property Registry")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let openstreetmap_name = if in_openstreetmap {
        all_parsed_streets_by_data_source
            .get("OpenStreetMap")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let aq_route_name = if in_adresses_quebec {
        all_parsed_streets_by_data_source
            .get("AQ Geo Routes")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let stat_can_oda_name = if in_stat_can_oda {
        all_parsed_streets_by_data_source
            .get("Statistics Canada ODA")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let quebec_odonym_name = if in_quebec_odonyms {
        all_parsed_streets_by_data_source
            .get("Quebec Odonyms")
            .and_then(|data| data.get(original_normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    // Note: DGEQ odonym_no_sequence would need to be fetched from all_streets_by_data_source
    let dgeq_odonym_no_sequence = None;

    // Create new combined street with corrected parsed data
    let new_street = CombinedStreet::new(corrected_parsed)
        .with_sources(
            in_property_registry,
            in_quebec_odonyms,
            in_openstreetmap,
            in_stat_can_oda,
            in_dgeq,
            in_adresses_quebec,
        )
        .with_source_names(
            property_registry_name,
            openstreetmap_name,
            aq_route_name,
            stat_can_oda_name,
            quebec_odonym_name,
            dgeq_odonym_no_sequence,
        );

    // Insert the street
    let (street_id, operation) = upsert_combined(&new_street).await?;

    let operation_verb = match operation {
        "insert" => "created",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Combined street {} with ID: {}",
        "✓".green(),
        operation_verb,
        street_id
    );

    Ok(street_id)
}

/// Create an edit validation action
async fn create_edit_validation(
    original_street_name: &str,
    corrected_street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    sources: &Vec<String>,
) -> Result<()> {
    use crate::utils::street_names::parse_street;
    use shared::types::combined_street_validations::CombinedStreetValidation;

    // Parse both street names to get their normalized forms
    let original_parsed = parse_street(original_street_name, municipality_code)?;
    let corrected_parsed = parse_street(corrected_street_name, municipality_code)?;

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ Geo Routes".to_string());

    // Create validation record using normalized names
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::Edit,
        municipality_code,
        Some(&original_parsed.normalized),
        Some(&corrected_parsed.normalized),
    )
    .with_related_sources(
        in_property_registry,
        in_quebec_odonyms,
        in_openstreetmap,
        in_stat_can_oda,
        in_dgeq,
        in_adresses_quebec,
    )
    .with_action_details(&format!(
        "User manually edited: {} -> {}",
        original_street_name, corrected_street_name
    ))
    .with_combined_id(combined_street_id);

    // Save the validation
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Edit validation {} with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}
