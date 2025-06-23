use anyhow::Result;
use colored::*;
use crossterm::{
    event::{self, Event, KeyCode},
    terminal,
};
use shared::types::CombinedStreetValidationType;
use std::collections::HashSet;
use std::io::{self, Write};

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::{
    calculate_global_similarity, calculate_number_similarity, calculate_specific_similarity,
    get_sources_for_normalized,
};
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::db::combined::queries::{upsert_combined, upsert_validation};
use shared::types::combined_streets::CombinedStreet;

/// Process "add alternate" action for a street
pub async fn process_add_alternate_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_normalizeds: &HashSet<String>,
) -> Result<()> {
    // Prompt user to select a match number from the already displayed list
    println!(
        "\n  Enter the number of the match to use as the main street name (or 'c' to cancel): ",
    );
    print!("  > ");
    io::stdout().flush()?;

    // Enable raw mode for single character input
    terminal::enable_raw_mode()?;
    let mut selection = String::new();

    loop {
        if let Event::Key(key_event) = event::read()? {
            match key_event.code {
                KeyCode::Char('c') | KeyCode::Char('C') => {
                    terminal::disable_raw_mode()?;
                    println!("\n  {} Add alternate cancelled", "ℹ️".blue());
                    return Ok(());
                }
                KeyCode::Char(ch) if ch.is_ascii_digit() => {
                    selection.push(ch);
                    print!("{}", ch);
                    io::stdout().flush()?;
                }
                KeyCode::Enter => {
                    terminal::disable_raw_mode()?;
                    println!(); // New line after input
                    break;
                }
                KeyCode::Backspace => {
                    if !selection.is_empty() {
                        selection.pop();
                        print!("\x08 \x08"); // Backspace, space, backspace
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Esc => {
                    terminal::disable_raw_mode()?;
                    println!("\n  {} Add alternate cancelled", "ℹ️".blue());
                    return Ok(());
                }
                _ => {} // Ignore other keys
            }
        }
    }

    // Parse the selection
    let match_number = match selection.parse::<usize>() {
        Ok(num) if num > 0 => num,
        _ => {
            println!("  {} Invalid selection: {}", "❌".red(), selection);
            return Ok(());
        }
    };

    // Call the function with the match number
    process_add_alternate_action_with_match_number(
        street_name,
        normalized,
        sources,
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
        all_normalizeds,
        match_number,
    )
    .await
}

/// Process "add alternate" action for a street with a specific match number
pub async fn process_add_alternate_action_with_match_number(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_normalizeds: &HashSet<String>,
    match_number: usize,
) -> Result<()> {
    // Now we need to find the match that corresponds to this number
    // We'll recreate the matches using the same logic as analysis.rs
    let parsed_street1 = all_parsed_streets_by_data_source
        .values()
        .find_map(|source_data| source_data.get(normalized))
        .ok_or_else(|| anyhow::anyhow!("Could not find parsed street for: {}", normalized))?;

    // Find potential matches using the same logic as analysis
    let mut potential_matches = Vec::new();

    for normalized2 in all_normalizeds.iter() {
        // Skip comparing the street with itself
        if normalized2 == normalized {
            continue;
        }

        // Get precomputed parsed street for street2
        let parsed_street2 = all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| source_data.get(normalized2))
            .unwrap();

        // Calculate similarities using the same logic as analysis
        let specific_similarity_percentage =
            if parsed_street1.number.is_some() && parsed_street2.number.is_some() {
                calculate_number_similarity(&parsed_street1, &parsed_street2)
            } else {
                calculate_specific_similarity(&parsed_street1, &parsed_street2)
            };

        let global_similarity_percentage =
            calculate_global_similarity(parsed_street1, parsed_street2);

        // Use the same threshold as analysis
        if specific_similarity_percentage < 25 || global_similarity_percentage < 25 {
            continue;
        }

        potential_matches.push((
            normalized2,
            specific_similarity_percentage,
            global_similarity_percentage,
        ));

        // Use the same limit logic as analysis
        if specific_similarity_percentage < 50 && potential_matches.len() >= 10 {
            break;
        }
    }

    // Sort matches by decreasing specific similarity (same as analysis)
    potential_matches.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Check if the selected number is valid
    if match_number > potential_matches.len() {
        println!("  {} Invalid match number: {}", "❌".red(), match_number);
        return Ok(());
    }

    let selected_index = match_number - 1;
    let (selected_normalized, specific_similarity, global_similarity) =
        &potential_matches[selected_index];

    // Get the original name of the selected match
    let selected_original_name = all_parsed_streets_by_data_source
        .values()
        .find_map(|source_data| source_data.get(selected_normalized.as_str()))
        .map(|parsed| &parsed.original)
        .unwrap_or(selected_normalized);

    println!(
        "  {} Selected: {} (Core {}%, Global {}%)",
        "✓".green(),
        selected_original_name.green(),
        specific_similarity,
        global_similarity
    );

    // Check if the selected match already has a combined street
    if let Some(existing_combined_street) =
        existing_data.get_combined_simplified(selected_normalized)
    {
        // Case 1: Combined street already exists
        println!("  Combined street already exists for selected match");

        // Create add alternate validation action
        create_add_alternate_validation(
            normalized,
            &existing_combined_street.normalized,
            existing_combined_street.id.unwrap(),
            municipality_code,
            sources,
            *specific_similarity,
            *global_similarity,
        )
        .await?;
    } else {
        // Case 2: Combined street doesn't exist - need to create it first
        println!(
            "  {} Creating new combined street for selected match",
            "🆕".yellow()
        );

        // Create the combined street for the selected match
        let combined_street_id = create_combined_street_for_match(
            selected_normalized,
            municipality_code,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
        )
        .await?;

        // Create "keep" validation for the selected match
        create_keep_validation_for_match(
            selected_original_name,
            combined_street_id,
            municipality_code,
            all_parsed_streets_by_data_source,
            selected_normalized,
        )
        .await?;

        // Create add alternate validation for the original street
        create_add_alternate_validation(
            street_name,
            selected_original_name,
            combined_street_id,
            municipality_code,
            sources,
            *specific_similarity,
            *global_similarity,
        )
        .await?;
    }

    println!(
        "  {} Add alternate action completed successfully",
        "✅".green()
    );
    Ok(())
}

/// Create a add alternate validation action
async fn create_add_alternate_validation(
    old_street_name: &str,
    new_street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    sources: &Vec<String>,
    specific_similarity: i16,
    global_similarity: i16,
) -> Result<()> {
    use crate::utils::street_names::parse_street;
    use shared::types::combined_street_validations::CombinedStreetValidation;

    // Parse both street names to get their normalized forms
    let old_parsed = parse_street(old_street_name, municipality_code)?;
    let new_parsed = parse_street(new_street_name, municipality_code)?;

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"PR".to_string());
    let in_quebec_odonyms = sources.contains(&"QO".to_string());
    let in_openstreetmap = sources.contains(&"OSM".to_string());
    let in_stat_can_oda = sources.contains(&"ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ".to_string());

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
    .with_similarity(Some(specific_similarity), Some(global_similarity))
    .with_action_details(&format!(
        "User selected add alternate: {} -> {}",
        old_street_name, new_street_name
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

/// Create a combined street for the selected match
async fn create_combined_street_for_match(
    normalized: &str,
    _municipality_code: i32,
    _all_streets_by_data_source: &AllStreetsByDataSource,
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

    // Create the combined street
    let new_street = CombinedStreet::new(parsed_street).with_sources(
        in_property_registry,
        in_quebec_odonyms,
        in_openstreetmap,
        in_stat_can_oda,
        in_dgeq,
        in_adresses_quebec,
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

/// Create a "keep" validation for the selected match
async fn create_keep_validation_for_match(
    street_name: &str,
    combined_street_id: i32,
    municipality_code: i32,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalized: &str,
) -> Result<()> {
    use crate::utils::street_names::parse_street;
    use shared::types::combined_street_validations::CombinedStreetValidation;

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
    .with_action_details("Created as base street for add alternate to match")
    .with_combined_id(combined_street_id);

    // Save the validation
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "    {} Keep validation {} for match with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}
