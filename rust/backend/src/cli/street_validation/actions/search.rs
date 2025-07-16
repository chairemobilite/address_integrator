use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::get_sources_for_normalized;
use crate::cli::street_validation::input::street_search::get_street_search_input;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::db::combined::queries::{upsert_combined, upsert_validation};
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::combined_streets::CombinedStreet;
use shared::types::CombinedStreetValidationType;
use std::collections::HashSet;

/// Process search action in Replace mode
/// Searches for a street and uses it as the replacement for the current street
/// Returns true if action completed, false if cancelled
pub async fn process_search_replace_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<bool> {
    println!(
        "\n  {} Searching for street to use as replacement...",
        "🔍".blue()
    );

    // Get user search input
    match get_street_search_input(
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
        municipality_code,
        normalizeds_to_match_with,
    )
    .await?
    {
        Some(search_result) => {
            println!(
                "  {} Using '{}' as replacement for '{}'",
                "✓".green(),
                search_result.original_name.green(),
                street_name.yellow()
            );

            // Handle the search result directly
            process_search_replace_with_result(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                &search_result,
            )
            .await?;

            println!(
                "  {} Search replace action completed successfully",
                "✅".green()
            );
            Ok(true) // Action completed
        }
        None => {
            println!("  {} Search cancelled, returning to menu", "↩️".yellow());
            Ok(false) // Action cancelled
        }
    }
}

/// Process search action in Add Alternate mode
/// Searches for a street and adds the current street as an alternate to the found street
/// Returns true if action completed, false if cancelled
pub async fn process_search_add_alternate_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<bool> {
    println!(
        "\n  {} Searching for street to add '{}' as alternate to...",
        "🔍".blue(),
        street_name.yellow()
    );

    // Get user search input
    match get_street_search_input(
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
        municipality_code,
        normalizeds_to_match_with,
    )
    .await?
    {
        Some(search_result) => {
            println!(
                "  {} Adding '{}' as alternate to '{}'",
                "✓".green(),
                street_name.yellow(),
                search_result.original_name.green()
            );

            // Handle the search result directly
            process_search_add_alternate_with_result(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                &search_result,
            )
            .await?;

            println!(
                "  {} Search add alternate action completed successfully",
                "✅".green()
            );
            Ok(true) // Action completed
        }
        None => {
            println!("  {} Search cancelled, returning to menu", "↩️".yellow());
            Ok(false) // Action cancelled
        }
    }
}

/// Process replace action with a direct search result
async fn process_search_replace_with_result(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    search_result: &crate::cli::street_validation::input::street_search::StreetSearchResult,
) -> Result<()> {
    // Check if the selected street already has a combined street
    if let Some(existing_combined_street) =
        existing_data.get_combined_simplified(&search_result.normalized)
    {
        // Case 1: Combined street already exists
        println!("  Combined street already exists for selected match");

        // Create replacement validation action
        create_search_replace_validation(
            normalized,
            &existing_combined_street.normalized,
            existing_combined_street.id.unwrap(),
            municipality_code,
            sources,
            street_name,
            &search_result.original_name,
        )
        .await?;
    } else {
        // Case 2: Combined street doesn't exist - need to create it first
        println!(
            "  {} Creating new combined street for selected match",
            "🆕".yellow()
        );

        // Create the combined street for the selected match
        let combined_street_id = create_combined_street_for_search_result(
            &search_result.normalized,
            municipality_code,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
        )
        .await?;

        // Create "keep" validation for the selected match
        create_keep_validation_for_search_result(
            &search_result.original_name,
            combined_street_id,
            municipality_code,
            all_parsed_streets_by_data_source,
            &search_result.normalized,
        )
        .await?;

        // Create replacement validation for the original street
        create_search_replace_validation(
            street_name,
            &search_result.original_name,
            combined_street_id,
            municipality_code,
            sources,
            street_name,
            &search_result.original_name,
        )
        .await?;
    }

    Ok(())
}

/// Process add alternate action with a direct search result
async fn process_search_add_alternate_with_result(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    search_result: &crate::cli::street_validation::input::street_search::StreetSearchResult,
) -> Result<()> {
    // Check if the selected street already has a combined street
    if let Some(existing_combined_street) =
        existing_data.get_combined_simplified(&search_result.normalized)
    {
        // Case 1: Combined street already exists
        println!("  Combined street already exists for selected match");

        // Create add alternate validation action
        create_search_add_alternate_validation(
            normalized,
            &existing_combined_street.normalized,
            existing_combined_street.id.unwrap(),
            municipality_code,
            sources,
            street_name,
            &search_result.original_name,
        )
        .await?;
    } else {
        // Case 2: Combined street doesn't exist - need to create it first
        println!(
            "  {} Creating new combined street for selected match",
            "🆕".yellow()
        );

        // Create the combined street for the selected match
        let combined_street_id = create_combined_street_for_search_result(
            &search_result.normalized,
            municipality_code,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
        )
        .await?;

        // Create "keep" validation for the selected match
        create_keep_validation_for_search_result(
            &search_result.original_name,
            combined_street_id,
            municipality_code,
            all_parsed_streets_by_data_source,
            &search_result.normalized,
        )
        .await?;

        // Create add alternate validation for the original street
        create_search_add_alternate_validation(
            street_name,
            &search_result.original_name,
            combined_street_id,
            municipality_code,
            sources,
            street_name,
            &search_result.original_name,
        )
        .await?;
    }

    Ok(())
}

/// Create a replacement validation action for search results
async fn create_search_replace_validation(
    _old_street_name: &str,
    _new_street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    sources: &Vec<String>,
    original_old_name: &str,
    original_new_name: &str,
) -> Result<()> {
    use crate::utils::street_names::parse_street;

    // Parse both street names to get their normalized forms
    let old_parsed = parse_street(original_old_name, municipality_code)?;
    let new_parsed = parse_street(original_new_name, municipality_code)?;

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ Geo Routes".to_string());

    // Create validation record using normalized names
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::Replace,
        municipality_code,
        Some(&old_parsed.normalized),
        Some(&new_parsed.normalized),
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
        "User searched and selected replacement: {} -> {}",
        original_old_name, original_new_name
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
        "    {} Replacement validation {} with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}

/// Create an add alternate validation action for search results
async fn create_search_add_alternate_validation(
    _old_street_name: &str,
    _new_street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    sources: &Vec<String>,
    original_old_name: &str,
    original_new_name: &str,
) -> Result<()> {
    use crate::utils::street_names::parse_street;

    // Parse both street names to get their normalized forms
    let old_parsed = parse_street(original_old_name, municipality_code)?;
    let new_parsed = parse_street(original_new_name, municipality_code)?;

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ Geo Routes".to_string());

    // Create validation record using normalized names
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::AddAlternate,
        municipality_code,
        Some(&old_parsed.normalized),
        Some(&new_parsed.normalized),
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
        "User searched and selected add alternate: {} -> {}",
        original_old_name, original_new_name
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
        "    {} Add alternate validation {} with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}

/// Create a combined street for the search result
async fn create_combined_street_for_search_result(
    normalized: &str,
    _municipality_code: i32,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<i32> {
    // Get the parsed street name
    let parsed_street = all_parsed_streets_by_data_source
        .values()
        .find_map(|source_data| source_data.get(normalized))
        .ok_or_else(|| anyhow::anyhow!("Could not find parsed street for: {}", normalized))?;

    // Determine which sources this street appears in
    let sources = get_sources_for_normalized(normalized, all_parsed_streets_by_data_source);

    let in_property_registry = sources.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ Geo Routes".to_string());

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
    let new_street = CombinedStreet::new(parsed_street)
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

    // Insert or update the street and return its ID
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

/// Create a "keep" validation for the search result
async fn create_keep_validation_for_search_result(
    street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalized: &str,
) -> Result<()> {
    use crate::utils::street_names::parse_street;

    // Parse the street name to get its normalized form
    let parsed_street = parse_street(street_name, municipality_code)?;

    // Determine which sources this street appears in
    let sources = get_sources_for_normalized(normalized, all_parsed_streets_by_data_source);

    let in_property_registry = sources.contains(&"Property Registry".to_string());
    let in_quebec_odonyms = sources.contains(&"Quebec Odonyms".to_string());
    let in_openstreetmap = sources.contains(&"OpenStreetMap".to_string());
    let in_stat_can_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ Geo Routes".to_string());

    // Create validation record using normalized name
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
    .with_action_details("Created as base street for search match")
    .with_combined_id(combined_street_id);

    // Save the validation
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Keep validation {} for search result with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}

#[cfg(test)]
mod tests {

    #[tokio::test]
    async fn test_validation_type_constants() {
        // Test that we're using the correct validation types
        use shared::types::CombinedStreetValidationType;

        // These should compile and be the expected enum variants
        let replace_type = CombinedStreetValidationType::Replace;
        let add_alternate_type = CombinedStreetValidationType::AddAlternate;
        let keep_type = CombinedStreetValidationType::Keep;

        // Basic enum matching test
        match replace_type {
            CombinedStreetValidationType::Replace => assert!(true),
            _ => assert!(false, "Replace type should match"),
        }

        match add_alternate_type {
            CombinedStreetValidationType::AddAlternate => assert!(true),
            _ => assert!(false, "AddAlternate type should match"),
        }

        match keep_type {
            CombinedStreetValidationType::Keep => assert!(true),
            _ => assert!(false, "Keep type should match"),
        }
    }
}
