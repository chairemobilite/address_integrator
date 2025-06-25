use anyhow::Result;
use colored::*;
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    terminal,
};
use std::collections::HashSet;
use std::io::{self, Write};

/// Represents the current action mode for number selection
#[derive(Debug, Clone, PartialEq)]
pub enum ActionMode {
    Replace,
    AddAlternate,
}

use crate::cli::street_validation::actions::add_alternate::process_add_alternate_action;
use crate::cli::street_validation::actions::edit::process_edit_action;
use crate::cli::street_validation::actions::error::process_error_action;
use crate::cli::street_validation::actions::future::process_future_action;
use crate::cli::street_validation::actions::ignore::process_ignore_action;
use crate::cli::street_validation::actions::keep::process_keep_action;
use crate::cli::street_validation::actions::replace::{
    process_replace_action, process_replace_action_with_match_number,
};
use crate::cli::street_validation::actions::search::{
    process_search_add_alternate_action, process_search_replace_action,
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
    normalizeds_to_match_with: &HashSet<String>,
    action_mode: Option<ActionMode>,
) -> Result<(bool, Option<ActionMode>)> {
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
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            )
            .await?;
            Ok((true, None))
        }
        "r" => {
            // "replace by similar name found in other sources (manual selection)"
            // Set mode to Replace and wait for number selection
            println!("  Replace mode activated. Enter a match number or press another key for manual selection.");
            Ok((false, Some(ActionMode::Replace)))
        }
        "a" => {
            // "add as alternate name"
            // Set mode to AddAlternate and wait for number selection
            println!(
                "  {} Add alternate mode activated. Enter a match number to add as alternate.",
                "➕".yellow()
            );
            Ok((false, Some(ActionMode::AddAlternate)))
        }
        "s" => {
            // "search for another street name" - only available in Replace or AddAlternate modes
            match action_mode {
                Some(ActionMode::Replace) => {
                    process_search_replace_action(
                        street_name,
                        normalized,
                        sources,
                        municipality_code,
                        existing_data,
                        all_streets_by_data_source,
                        all_parsed_streets_by_data_source,
                        normalizeds_to_match_with,
                    )
                    .await?;
                    Ok((true, None))
                }
                Some(ActionMode::AddAlternate) => {
                    process_search_add_alternate_action(
                        street_name,
                        normalized,
                        sources,
                        municipality_code,
                        existing_data,
                        all_streets_by_data_source,
                        all_parsed_streets_by_data_source,
                        normalizeds_to_match_with,
                    )
                    .await?;
                    Ok((true, None))
                }
                None => {
                    println!(
                        "  {} Search is only available in Replace (r) or Add Alternate (a) mode",
                        "⚠️".yellow()
                    );
                    Ok((false, None))
                }
            }
        }
        "i" => {
            // "ignore for all municipalities (i)"
            process_ignore_action(street_name, normalized, None, None).await?;
            Ok((true, None))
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
            Ok((true, None))
        }
        "m" => {
            // "ignore only for this municipality (m)"
            process_ignore_action(street_name, normalized, Some(municipality_code), None).await?;
            Ok((true, None))
        }
        "v" => {
            // "add to the investigate/validate later list"
            process_validate_later_action(street_name, normalized, sources, municipality_code)
                .await?;
            Ok((true, None))
        }
        "e" => {
            // "edit name"
            process_edit_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            )
            .await?;
            Ok((true, None))
        }
        "f" => {
            // "proposed or under construction (recheck in the future)"
            process_future_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            )
            .await?;
            Ok((true, None))
        }
        "x" => {
            // "error - needs correction at data source level"
            process_error_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            )
            .await?;
            Ok((true, None))
        }
        // Handle match numbers based on current action mode
        num_str if num_str.chars().all(|c| c.is_ascii_digit()) => {
            // Parse the number
            match num_str.parse::<usize>() {
                Ok(match_number) if match_number > 0 => {
                    match action_mode.unwrap_or(ActionMode::Replace) {
                        ActionMode::Replace => {
                            // Call replace action with the match number
                            process_replace_action_with_match_number(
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
                            .await?;
                            Ok((true, None))
                        }
                        ActionMode::AddAlternate => {
                            // Call add alternate action with the match number
                            use crate::cli::street_validation::actions::add_alternate::process_add_alternate_action_with_match_number;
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
                            .await?;
                            Ok((true, None))
                        }
                    }
                }
                _ => {
                    println!("  {} Invalid match number: '{}'", "❌".red(), selection);
                    Ok((false, None))
                }
            }
        }
        // Add fallback for 'r' and 'a' when pressed again in their respective modes (manual selection)
        _ if action_mode == Some(ActionMode::Replace) && selection == "r" => {
            // Manual replace selection
            process_replace_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
            )
            .await?;
            Ok((true, None))
        }
        _ if action_mode == Some(ActionMode::AddAlternate) && selection == "a" => {
            // Manual add alternate selection
            process_add_alternate_action(
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
            )
            .await?;
            Ok((true, None))
        }
        // Add other actions here as they are implemented
        _ => {
            println!(
                "  {} Invalid selection or action not yet implemented: '{}'",
                "⚠️".yellow(),
                selection
            );
            Ok((false, action_mode))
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
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<bool> {
    let mut current_action_mode: Option<ActionMode> = None;

    loop {
        println!(
            "\r\n{}",
            "----------------------------------------".dimmed()
        );

        print!("{}", prompt_text.cyan());
        io::stdout().flush()?;

        // Get user input
        print!("Select an option: ");
        io::stdout().flush()?;

        // Smart input handling: wait for Enter if user types a digit, immediate for letters
        let input = loop {
            if let Ok(_) = terminal::enable_raw_mode() {
                if let Ok(Event::Key(key_event)) = event::read() {
                    terminal::disable_raw_mode()?;

                    match key_event.code {
                        KeyCode::Char(c) if c.is_ascii_digit() => {
                            // For digits, print the character and wait for full line
                            print!("{}", c);
                            io::stdout().flush()?;

                            let mut line = String::new();
                            line.push(c);
                            io::stdin().read_line(&mut line)?;
                            break line.trim().to_string();
                        }
                        KeyCode::Char(c) if key_event.modifiers == KeyModifiers::NONE => {
                            // For letters, process immediately
                            println!("{}", c);
                            break c.to_string();
                        }
                        KeyCode::Enter => {
                            println!();
                            break String::new();
                        }
                        _ => {
                            terminal::disable_raw_mode()?;
                            continue;
                        }
                    }
                } else {
                    terminal::disable_raw_mode()?;
                    continue;
                }
            } else {
                // Fallback to line input if raw mode not supported
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                break line.trim().to_string();
            }
        };

        let result = if !input.is_empty() {
            println!("'{}' entered.", input);
            handle_menu_selection(
                &input,
                street_name,
                normalized,
                sources,
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
                current_action_mode.clone(),
            )
            .await
        } else {
            println!("Empty input.");
            Ok((false, current_action_mode)) // Continue with current mode
        };

        match result {
            Ok((completed, new_mode)) => {
                if completed {
                    return Ok(true);
                } else {
                    // Update action mode and continue the loop
                    current_action_mode = new_mode;
                }
            }
            Err(e) => return Err(e),
        }
    }
}
