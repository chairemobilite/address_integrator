use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::calculate_potential_matches;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::{LinkKind, ValidationData};

/// Process "add alternate" action for a street with a specific match number
pub async fn process_add_alternate_action_with_match_number(
    _street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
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

    let data = ValidationData {
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
    };
    let target_id = data
        .link(
            normalized,
            selected_normalized,
            LinkKind::AddAlternate,
            Some((*specific_similarity, *global_similarity)),
            false,
        )
        .await?;

    println!(
        "  {} Add alternate action completed successfully (combined street ID: {})",
        "✅".green(),
        target_id
    );
    Ok(())
}
