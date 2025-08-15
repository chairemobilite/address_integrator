use anyhow::Result;
use colored::*;
use shared::types::CombinedStreetValidationType;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::get_sources_for_normalized;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::db::combined::queries::{upsert_combined, upsert_validation};
use shared::types::combined_streets::CombinedStreet;

/// Process "future" action for a street - marks it as proposed or under construction
pub async fn process_future_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<()> {
    println!("\n--- Mark as Future/Under construction/Proposed Street ---");
    println!("  Street name: {}", street_name.cyan());
    println!("  Marking as proposed or under construction (recheck in the future)");

    // Get the parsed street name
    let parsed_street = all_parsed_streets_by_data_source
        .values()
        .find_map(|source_data| source_data.get(normalized))
        .ok_or_else(|| anyhow::anyhow!("Could not find parsed street for: {}", normalized))?;

    // Check if there's already a combined street for this normalized name
    if let Some(existing_combined_street) = existing_data.get_combined_street(normalized) {
        // Case 1: Combined street already exists - create validation for it
        println!("  Combined street already exists, adding future validation");

        create_future_validation(
            street_name,
            existing_combined_street.id.unwrap(),
            municipality_code,
            sources,
        )
        .await?;
    } else {
        // Case 2: Combined street doesn't exist - create it first
        println!("  Creating new combined street for future validation");

        let combined_street_id = create_combined_street_for_future(
            parsed_street,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
            normalized,
        )
        .await?;

        // Create future validation
        create_future_validation(street_name, combined_street_id, municipality_code, sources)
            .await?;
    }

    println!("  {} Future action completed successfully", "✅".green());
    Ok(())
}

/// Create a combined street for future validation
async fn create_combined_street_for_future(
    parsed_street: &shared::types::parsed_street::ParsedStreet,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalized: &str,
) -> Result<i32> {
    // Determine which sources this street appears in
    let sources = get_sources_for_normalized(normalized, all_parsed_streets_by_data_source);

    let is_in_pr = sources.contains(&"Property Registry".to_string());
    let is_in_qo = sources.contains(&"Quebec Odonyms".to_string());
    let is_in_osm = sources.contains(&"OpenStreetMap".to_string());
    let is_in_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let is_in_dgeq = sources.contains(&"DGEQ".to_string());
    let is_in_aq = sources.contains(&"AQ Geo Routes".to_string());

    // Collect source-specific field values
    let pr_name = if is_in_pr {
        all_parsed_streets_by_data_source
            .get("Property Registry")
            .and_then(|data| data.get(normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let osm_name = if is_in_osm {
        all_parsed_streets_by_data_source
            .get("OpenStreetMap")
            .and_then(|data| data.get(normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let aq_name = if is_in_aq {
        all_parsed_streets_by_data_source
            .get("AQ Geo Routes")
            .and_then(|data| data.get(normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let oda_name = if is_in_oda {
        all_parsed_streets_by_data_source
            .get("Statistics Canada ODA")
            .and_then(|data| data.get(normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let qo_name = if is_in_qo {
        all_parsed_streets_by_data_source
            .get("Quebec Odonyms")
            .and_then(|data| data.get(normalized))
            .map(|parsed| parsed.original.as_str())
    } else {
        None
    };

    let dgeq_odonym_no_sequence = if is_in_dgeq {
        all_streets_by_data_source
            .dgeq
            .get(normalized)
            .map(|dgeq_street| dgeq_street.dgeq_odonym_no_sequence)
    } else {
        None
    };

    // Create the combined street with both source flags and source-specific data
    let new_street = CombinedStreet::new(parsed_street)
        .with_sources(
            is_in_pr, is_in_qo, is_in_osm, is_in_oda, is_in_dgeq, is_in_aq,
        )
        .with_source_names(
            pr_name,
            osm_name,
            aq_name,
            oda_name,
            qo_name,
            dgeq_odonym_no_sequence,
        );

    // Insert or update the street and return its ID
    let (combined_id, operation) = upsert_combined(&new_street).await?;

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

    Ok(combined_id)
}

/// Create a future validation action
async fn create_future_validation(
    street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    sources: &Vec<String>,
) -> Result<()> {
    use crate::utils::street_names::parse_street;
    use shared::types::combined_street_validations::CombinedStreetValidation;

    // Parse the street name to get its normalized form
    let parsed_street = parse_street(street_name, municipality_code)?;

    // Determine which sources this street appears in
    let is_in_pr = sources.contains(&"Property Registry".to_string());
    let is_in_qo = sources.contains(&"Quebec Odonyms".to_string());
    let is_in_osm = sources.contains(&"OpenStreetMap".to_string());
    let is_in_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let is_in_dgeq = sources.contains(&"DGEQ".to_string());
    let is_in_aq = sources.contains(&"AQ Geo Routes".to_string());

    // Create validation record using normalized name
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::Future,
        municipality_code,
        Some(&parsed_street.normalized),
        None,
    )
    .with_related_sources(
        is_in_pr, is_in_qo, is_in_osm, is_in_oda, is_in_dgeq, is_in_aq,
    )
    .with_action_details("Marked as proposed or under construction - recheck in the future")
    .with_combined_id(combined_street_id);

    // Save the validation
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Future validation {} with ID: {}",
        "✅".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}
