use anyhow::Result;
use colored::*;
use shared::types::CombinedStreetValidationType;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::db::combined::queries::{upsert_combined, upsert_validation};
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::combined_streets::CombinedStreet;

/// Process "keep" action for a street
pub async fn process_keep_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<()> {
    use crate::utils::street_names::parse_street;

    println!("  {} Keeping street name: {}", "✓".green(), street_name);

    // Parse the street name to get its normalized form
    let parsed_street = parse_street(street_name, municipality_code)?;

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ Geo Routes".to_string());

    // Check if combined street already exists
    let combined_street_id =
        if let Some(existing_combined) = existing_data.get_combined_simplified(normalized) {
            // Combined street already exists, use its ID
            existing_combined.id.unwrap()
        } else {
            // Create new combined street with source-specific data

            // Collect source-specific field values
            let property_registry_name = if in_property_registry {
                all_parsed_streets_by_data_source
                    .get("Property Registry")
                    .and_then(|data| data.get(normalized))
                    .map(|parsed| parsed.original.as_str())
            } else {
                None
            };

            let openstreetmap_name = if in_openstreetmap {
                all_parsed_streets_by_data_source
                    .get("OpenStreetMap")
                    .and_then(|data| data.get(normalized))
                    .map(|parsed| parsed.original.as_str())
            } else {
                None
            };

            let aq_route_name = if in_adresses_quebec {
                all_parsed_streets_by_data_source
                    .get("AQ Geo Routes")
                    .and_then(|data| data.get(normalized))
                    .map(|parsed| parsed.original.as_str())
            } else {
                None
            };

            let stat_can_oda_name = if in_stat_can_oda {
                all_parsed_streets_by_data_source
                    .get("Statistics Canada ODA")
                    .and_then(|data| data.get(normalized))
                    .map(|parsed| parsed.original.as_str())
            } else {
                None
            };

            let quebec_odonym_name = if in_quebec_odonyms {
                all_parsed_streets_by_data_source
                    .get("Quebec Odonyms")
                    .and_then(|data| data.get(normalized))
                    .map(|parsed| parsed.original.as_str())
            } else {
                None
            };

            let dgeq_odonym_no_sequence = if in_dgeq {
                all_streets_by_data_source
                    .dgeq
                    .get(normalized)
                    .map(|dgeq_street| dgeq_street.dgeq_odonym_no_sequence)
            } else {
                None
            };

            // Create the combined street with both source flags and source-specific data
            let new_street = CombinedStreet::new(&parsed_street)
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

            // Insert or update the street and get its ID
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

            street_id
        };

    // Create validation record
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::Keep,
        municipality_code,
        Some(&parsed_street.normalized),
        None,
    )
    .with_related_sources(
        in_property_registry,
        in_quebec_odonyms,
        in_openstreetmap,
        in_stat_can_oda,
        in_dgeq,
        in_adresses_quebec,
    )
    .with_action_details("User selected to keep this street name")
    .with_combined_id(combined_street_id);

    // Save the validation
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Keep validation {} with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    println!("  {} Street saved successfully", "✓".green());

    Ok(())
}
