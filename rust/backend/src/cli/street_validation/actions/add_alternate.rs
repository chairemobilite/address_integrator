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
    calculate_potential_matches, get_sources_for_normalized,
};
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::utils::display::display_potential_matches;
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
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<()> {
    // Find potential matches using the helper function
    let potential_matches = calculate_potential_matches(
        normalized,
        normalizeds_to_match_with,
        all_parsed_streets_by_data_source,
    );

    if potential_matches.is_empty() {
        println!(
            "\n  {} No potential matches found for add alternate",
            "⚠️".yellow()
        );
        return Ok(());
    }

    // Display matches using the helper function
    println!("\n--- Potential matches for add alternate ---");
    display_potential_matches(
        &potential_matches,
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
    );

    // Prompt user to select a match number from the displayed list
    println!(
        "\n  Enter the number of the match to use as the main street name (or 'c' to cancel): "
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
                    println!("\n  Add alternate cancelled");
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
                    println!("\n  Add alternate cancelled");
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
        normalizeds_to_match_with,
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
    normalizeds_to_match_with: &HashSet<String>,
    match_number: usize,
) -> Result<()> {
    // Find potential matches using the helper function
    let potential_matches = calculate_potential_matches(
        normalized,
        normalizeds_to_match_with,
        all_parsed_streets_by_data_source,
    );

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
    if let Some(existing_combined_street) = existing_data.get_combined_street(selected_normalized) {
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
    let is_in_pr = sources.contains(&"Property Registry".to_string());
    let is_in_qo = sources.contains(&"Quebec Odonyms".to_string());
    let is_in_osm = sources.contains(&"OpenStreetMap".to_string());
    let is_in_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let is_in_dgeq = sources.contains(&"DGEQ".to_string());
    let is_in_aq = sources.contains(&"AQ Geo Routes".to_string());

    // Create source tuple for the save function (same as keep.rs)
    let sources_tuple = (
        is_in_pr, is_in_qo, is_in_osm, is_in_oda, is_in_dgeq, is_in_aq,
    );

    // Create validation record using normalized names
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::AddAlternate,
        municipality_code,
        Some(&old_parsed.normalized),
        Some(&new_parsed.normalized),
    )
    .with_related_sources(
        sources_tuple.0,
        sources_tuple.1,
        sources_tuple.2,
        sources_tuple.3,
        sources_tuple.4,
        sources_tuple.5,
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

    let is_in_pr = sources.contains(&"Property Registry".to_string());
    let is_in_qo = sources.contains(&"Quebec Odonyms".to_string());
    let is_in_osm = sources.contains(&"OpenStreetMap".to_string());
    let is_in_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let is_in_dgeq = sources.contains(&"DGEQ".to_string());
    let is_in_aq = sources.contains(&"AQ Geo Routes".to_string());

    // Create validation record using normalized name
    let validation = CombinedStreetValidation::new(
        CombinedStreetValidationType::Keep,
        municipality_code,
        Some(&parsed_street.normalized),
        None,
    )
    .with_related_sources(
        is_in_pr, is_in_qo, is_in_osm, is_in_oda, is_in_dgeq, is_in_aq,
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
