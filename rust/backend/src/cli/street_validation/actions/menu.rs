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
use crate::cli::street_validation::combine_data_manager::{
    delete_existing_street_data, CombinedStreetGroup,
};
use crate::cli::street_validation::models::{
    AllParsedStreetsByDataSource, AllStreetsByDataSource, STREET_VARIANT_MENU_ITEMS,
};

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
                    let completed = process_search_replace_action(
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
                    if completed {
                        Ok((true, None)) // Action completed, move to next street
                    } else {
                        Ok((false, Some(ActionMode::Replace))) // Action cancelled, stay in Replace mode
                    }
                }
                Some(ActionMode::AddAlternate) => {
                    let completed = process_search_add_alternate_action(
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
                    if completed {
                        Ok((true, None)) // Action completed, move to next street
                    } else {
                        Ok((false, Some(ActionMode::AddAlternate))) // Action cancelled, stay in AddAlternate mode
                    }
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
        "c" => {
            // "edit a custom street"
            let completed = process_custom_street_edit_action(
                municipality_code,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
                existing_data,
            )
            .await?;
            if completed {
                Ok((false, None)) // Don't exit the current street, just continue
            } else {
                Ok((false, None)) // Stay in current menu if cancelled
            }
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

/// Handle number input with backspace support and Ctrl-C
fn handle_number_input_with_backspace(first_digit: char) -> Result<String> {
    let mut input_buffer = String::new();
    input_buffer.push(first_digit);

    // Print the first digit
    print!("{}", first_digit);
    io::stdout().flush()?;

    // Enable raw mode for character-by-character input
    terminal::enable_raw_mode()?;

    loop {
        if let Ok(Event::Key(key_event)) = event::read() {
            match key_event.code {
                KeyCode::Char(c) if c.is_ascii_digit() => {
                    // Add more digits
                    input_buffer.push(c);
                    print!("{}", c);
                    io::stdout().flush()?;
                }
                KeyCode::Backspace => {
                    // Delete last character if any
                    if !input_buffer.is_empty() {
                        input_buffer.pop();
                        print!("\x08 \x08"); // Move back, print space, move back again
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Enter => {
                    // Finish input
                    println!();
                    terminal::disable_raw_mode()?;
                    return Ok(input_buffer);
                }
                KeyCode::Char('c') if key_event.modifiers == KeyModifiers::CONTROL => {
                    // Handle Ctrl-C
                    println!("^C");
                    terminal::disable_raw_mode()?;
                    return Err(anyhow::anyhow!("User cancelled with Ctrl-C"));
                }
                KeyCode::Esc => {
                    // Handle Escape key as cancel
                    println!();
                    terminal::disable_raw_mode()?;
                    return Ok(String::new());
                }
                _ => {
                    // Ignore other keys
                }
            }
        }
    }
}

/// Process custom street edit action
/// Allows user to search for any street and edit its validation status
async fn process_custom_street_edit_action(
    municipality_code: i32,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
    existing_data: &CombinedStreetGroup,
) -> Result<bool> {
    println!("\n{}", "--- Edit Custom Street ---".bold().cyan());

    loop {
        // Get street search input
        match crate::cli::street_validation::input::street_search::get_street_search_input(
            all_parsed_streets_by_data_source,
            all_streets_by_data_source,
            municipality_code,
            normalizeds_to_match_with,
        )
        .await?
        {
            Some(search_result) => {
                println!(
                    "\n  {} Selected street: {} [{}]",
                    "🎯".cyan(),
                    search_result.original_name.green(),
                    search_result.sources.join("/").dimmed()
                );

                // Show current street status
                let normalized = &search_result.normalized;
                let has_combined = existing_data.has_combined(normalized);
                let is_ignored = existing_data.is_ignored(normalized);
                let is_errored = existing_data.is_errored(normalized);

                if has_combined || is_ignored || is_errored {
                    println!("  {} Current status:", "ℹ️".blue());
                    if has_combined {
                        println!("    • Has combined street data");
                    }
                    if is_ignored {
                        println!("    • Is ignored");
                    }
                    if is_errored {
                        println!("    • Has error status");
                    }
                    println!(
                        "  {} Any new action will replace existing data",
                        "⚠️".yellow()
                    );
                }

                // Show menu options for this street (add cancel option)
                println!("\n--- Actions for Custom Street ---");
                for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
                    // Skip the custom street edit option to avoid recursion
                    if !item.contains("edit a custom street") {
                        println!("  {}", item);
                    }
                }
                println!("  (c) cancel and return to street search");

                // Get user action for this custom street
                println!(
                    "\n  Choose an action for \"{}\":",
                    search_result.original_name
                );
                print!("  > ");
                io::stdout().flush()?;

                // Enable raw mode for ESC key detection
                terminal::enable_raw_mode()?;
                let mut action_input = String::new();

                let input_result = loop {
                    match event::read() {
                        Ok(Event::Key(key_event)) => {
                            match key_event.code {
                                KeyCode::Char(c) => {
                                    action_input.push(c);
                                    print!("{}", c);
                                    io::stdout().flush()?;
                                }
                                KeyCode::Enter => {
                                    println!(); // New line after input
                                    break Ok(action_input.trim().to_string());
                                }
                                KeyCode::Esc => {
                                    println!(
                                        "\n  {} Cancelled, returning to street search",
                                        "↩️".yellow()
                                    );
                                    break Ok("cancel".to_string());
                                }
                                KeyCode::Backspace => {
                                    if !action_input.is_empty() {
                                        action_input.pop();
                                        print!("\x08 \x08"); // Backspace, space, backspace
                                        io::stdout().flush()?;
                                    }
                                }
                                _ => {} // Ignore other keys
                            }
                        }
                        Err(e) => {
                            break Err(e);
                        }
                        _ => {} // Ignore other events
                    }
                };

                terminal::disable_raw_mode()?;

                let action = match input_result {
                    Ok(action) => action,
                    Err(e) => {
                        println!("  {} Error reading input: {}", "❌".red(), e);
                        continue;
                    }
                };

                // Check for cancel conditions first (before deleting any data)
                if action.as_str() == "c" || action.is_empty() {
                    println!("  Cancelled, returning to street search");
                    continue; // Go back to search
                }

                // Validate the action before deleting data
                let is_valid_action = matches!(
                    action.as_str(),
                    "k" | "r" | "a" | "i" | "b" | "m" | "v" | "e" | "f" | "x"
                );

                if !is_valid_action {
                    println!("  {} Invalid action: '{}'. Try again.", "❌".red(), action);
                    continue;
                }

                // Only delete existing data if we have a valid action
                if let Err(e) = delete_existing_street_data(normalized, municipality_code).await {
                    println!("  {} Error deleting existing data: {}", "❌".red(), e);
                    continue;
                }

                // Apply the selected action
                let sources = search_result.sources;
                let street_name = &search_result.original_name;

                // Handle the action directly without recursion
                let action_result = match action.as_str() {
                    "k" => {
                        process_keep_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                            existing_data,
                            all_streets_by_data_source,
                            all_parsed_streets_by_data_source,
                        )
                        .await
                    }
                    "r" => {
                        process_replace_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                            existing_data,
                            all_streets_by_data_source,
                            all_parsed_streets_by_data_source,
                            normalizeds_to_match_with,
                        )
                        .await
                    }
                    "a" => {
                        process_add_alternate_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                            existing_data,
                            all_streets_by_data_source,
                            all_parsed_streets_by_data_source,
                            normalizeds_to_match_with,
                        )
                        .await
                    }
                    "i" => process_ignore_action(street_name, normalized, None, None).await,
                    "b" => {
                        process_ignore_action(
                            street_name,
                            normalized,
                            Some(municipality_code),
                            Some("Street touches boundary but not in municipality"),
                        )
                        .await
                    }
                    "m" => {
                        process_ignore_action(
                            street_name,
                            normalized,
                            Some(municipality_code),
                            None,
                        )
                        .await
                    }
                    "v" => {
                        process_validate_later_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                        )
                        .await
                    }
                    "e" => {
                        process_edit_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                            existing_data,
                            all_streets_by_data_source,
                            all_parsed_streets_by_data_source,
                        )
                        .await
                    }
                    "f" => {
                        process_future_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                            existing_data,
                            all_streets_by_data_source,
                            all_parsed_streets_by_data_source,
                        )
                        .await
                    }
                    "x" => {
                        process_error_action(
                            street_name,
                            normalized,
                            &sources,
                            municipality_code,
                            all_streets_by_data_source,
                            all_parsed_streets_by_data_source,
                        )
                        .await
                    }
                    "s" => {
                        // Search is more complex - for now, just treat as invalid
                        println!(
                            "  {} Search action not supported in custom edit mode",
                            "⚠️".yellow()
                        );
                        continue;
                    }
                    _ => {
                        println!("  {} Invalid action: '{}'", "❌".red(), action);
                        continue;
                    }
                };

                match action_result {
                    Ok(_) => {
                        println!(
                            "  {} Custom street edit completed successfully",
                            "✅".green()
                        );
                        return Ok(true);
                    }
                    Err(e) => {
                        println!("  {} Error processing action: {}", "❌".red(), e);
                        continue;
                    }
                }
            }
            None => {
                println!("  {} Custom street edit cancelled", "↩️".yellow());
                return Ok(false);
            }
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
                            // For digits, start multi-character input with backspace support
                            match handle_number_input_with_backspace(c) {
                                Ok(result) => break result,
                                Err(_) => return Ok(false), // User cancelled with Ctrl-C
                            }
                        }
                        KeyCode::Char('c') if key_event.modifiers == KeyModifiers::CONTROL => {
                            // Handle Ctrl-C
                            println!("^C");
                            return Ok(false);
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
