use anyhow::Result;
use colored::*;
use crossterm::{
    event::{self, Event, KeyCode},
    terminal,
};
use std::collections::HashSet;
use std::io::{self, Write};

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::calculate_potential_matches;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::{LinkKind, ValidationData};
use crate::cli::street_validation::utils::display::display_potential_matches;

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
