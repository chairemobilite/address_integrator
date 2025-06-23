use anyhow::Result;
use colored::*;
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    terminal,
};
use std::collections::HashSet;
use std::io::{self, Write};

use crate::cli::street_validation::actions::ignore::process_ignore_action;
use crate::cli::street_validation::actions::keep::process_keep_action;
use crate::cli::street_validation::actions::replace::{
    process_replace_action, process_replace_action_with_match_number,
};
use crate::cli::street_validation::actions::validate_later::process_validate_later_action;
use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};

/// Process user's menu selection
pub async fn handle_menu_selection(
    selection: &str,
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_normalizeds: &HashSet<String>,
) -> Result<bool> {
    // Handle both letter shortcuts and match numbers
    match selection {
        // Letter-based shortcuts
        "k" => {
            // "keep as is as a separate street name"
            process_keep_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
            )
            .await?;
            Ok(true)
        }
        "r" => {
            // "replace by similar name found in other sources (manual selection)"
            process_replace_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                all_normalizeds,
            )
            .await?;
            Ok(true)
        }
        "a" => {
            // "add as alternate name"
            println!(
                "  {} Add as alternate name not yet implemented",
                "⚠️".yellow()
            );
            Ok(false)
        }
        "i" => {
            // "ignore for all municipalities (i)"
            process_ignore_action(street_name, normalized, None, None).await?;
            Ok(true)
        }
        "b" => {
            // "ignore (street touches boundary but not in municipality) (b)"
            process_ignore_action(
                street_name,
                normalized,
                Some(municipality_code),
                Some("Street touches boundary but not in municipality"),
            )
            .await?;
            Ok(true)
        }
        "m" => {
            // "ignore only for this municipality (m)"
            process_ignore_action(street_name, normalized, Some(municipality_code), None).await?;
            Ok(true)
        }
        "v" => {
            // "add to the investigate/validate later list"
            process_validate_later_action(street_name, normalized, sources, municipality_code)
                .await?;
            Ok(true)
        }
        "e" => {
            // "edit name"
            println!("  {} Edit name not yet implemented", "⚠️".yellow());
            Ok(false)
        }
        // Handle match numbers for replace action
        num_str if num_str.chars().all(|c| c.is_ascii_digit()) => {
            // Parse the number and call replace action
            match num_str.parse::<usize>() {
                Ok(match_number) if match_number > 0 => {
                    // Call replace action with the match number
                    process_replace_action_with_match_number(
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
                    .await?;
                    Ok(true)
                }
                _ => {
                    println!("  {} Invalid match number: '{}'", "❌".red(), selection);
                    Ok(false)
                }
            }
        }
        // Add other actions here as they are implemented
        _ => {
            println!(
                "  {} Invalid selection or action not yet implemented: '{}'",
                "⚠️".yellow(),
                selection
            );
            Ok(false)
        }
    }
}

pub async fn get_user_action(
    prompt_text: &str,
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_normalizeds: &HashSet<String>,
) -> Result<bool> {
    println!(
        "\r\n{}",
        "----------------------------------------".dimmed()
    );

    print!("{}", prompt_text.cyan());
    io::stdout().flush()?;

    // --- Simplified Input Logic ---
    terminal::enable_raw_mode()?;
    let selection_char = loop {
        if let Event::Key(key_event) = event::read()? {
            // Handle Ctrl-C to exit gracefully
            if key_event.modifiers == KeyModifiers::CONTROL && key_event.code == KeyCode::Char('c')
            {
                terminal::disable_raw_mode()?;
                println!("\r\nAborting...");
                std::process::exit(0);
            }

            break match key_event.code {
                KeyCode::Char(c) => Some(c),
                KeyCode::Esc => None,
                _ => continue, // Ignore other keys
            };
        }
    };
    terminal::disable_raw_mode()?;
    // --- End Simplified Input Logic ---

    let result = if let Some(c) = selection_char {
        println!("'{}' key pressed.", c);
        handle_menu_selection(
            &c.to_string(),
            street_name,
            normalized,
            sources,
            municipality_code,
            existing_data,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
            all_normalizeds,
        )
        .await
    } else {
        println!("'Esc' key pressed.");
        Ok(true) // Treat Esc as "handled" to prevent exiting the whole process
    };

    result
}
