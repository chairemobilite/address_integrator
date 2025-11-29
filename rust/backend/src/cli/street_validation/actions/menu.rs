use anyhow::Result;
use colored::*;
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    terminal,
};
use std::collections::HashSet;
use std::io::{self, Write};

use crate::cli::street_validation::actions::edit::process_edit_action;
use crate::cli::street_validation::actions::error::process_error_action;
use crate::cli::street_validation::actions::future::process_future_action;
use crate::cli::street_validation::actions::ignore::process_ignore_action;
use crate::cli::street_validation::actions::keep::process_keep_action;
use crate::cli::street_validation::actions::missing_discriminator::process_missing_discriminator_action;
use crate::cli::street_validation::actions::replace::process_replace_action_with_match_number;
use crate::cli::street_validation::actions::search::{
    process_search_add_alternate_action, process_search_replace_action,
};
use crate::cli::street_validation::actions::validate_later::process_validate_later_action;
use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{
    AllParsedStreetsByDataSource, AllStreetsByDataSource, STREET_VARIANT_MENU_ITEMS,
};
use crate::db::quebec_municipalities::queries::get_municipality_by_code;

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
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            )
            .await?;
            Ok(true)
        }
        "r" => {
            // "replace by similar name found in other sources" - directly search for custom street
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
            Ok(completed)
        }
        "a" => {
            // "add as alternate name" - directly search for custom street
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
            Ok(completed)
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
            Ok(true)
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
            Ok(true)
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
            Ok(true)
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
            Ok(completed)
        }
        "d" => {
            // "missing discriminator"
            process_missing_discriminator_action(street_name, normalized, municipality_code)
                .await?;
            Ok(true)
        }
        "h" => {
            // "don't change the current status" - only valid if there's existing data
            let has_existing_data = existing_data.has_combined(normalized)
                || existing_data.is_ignored(normalized)
                || existing_data.is_errored(normalized)
                || existing_data.has_missing_discriminator(normalized);

            if has_existing_data {
                println!("  Keeping current status unchanged");
                Ok(true)
            } else {
                println!(
                    "  {} Invalid option 'h': no current status to keep unchanged",
                    "❌".red()
                );
                Ok(false) // Return false to retry input
            }
        }
        // Handle match numbers - directly replace with numbered match
        num_str if num_str.chars().all(|c| c.is_ascii_digit()) => {
            // Parse the number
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
                        normalizeds_to_match_with,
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
pub async fn process_custom_street_edit_action(
    municipality_code: i32,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
    existing_data: &CombinedStreetGroup,
) -> Result<bool> {
    use crate::cli::street_validation::helpers::calculate_potential_matches;
    use crate::cli::street_validation::input::street_search::get_all_streets_search_input;
    use crate::cli::street_validation::models::display_street_info;
    use crate::cli::street_validation::utils::display::display_potential_matches;
    use colored::*;
    use crossterm::{
        event::{self, Event, KeyCode, KeyModifiers},
        terminal,
    };
    use std::io::{self, Write};

    println!("\n{}", "--- Edit Custom Street ---".bold().cyan());

    // Get municipality name for search links
    let municipality_name = match get_municipality_by_code(municipality_code).await? {
        Some(municipality) => municipality.name,
        None => "Quebec".to_string(), // Fallback
    };

    // Get street search input using the new all-streets search
    match get_all_streets_search_input(
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
        municipality_code,
    )
    .await?
    {
        Some(search_result) => {
            let normalized = &search_result.normalized;
            let street_name = &search_result.original_name;
            let sources = &search_result.sources;

            // Display street information using the standard format
            if let Err(e) = display_street_info(
                normalized,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                municipality_code,
                &municipality_name,
                None, // No iteration info for custom edit
            )
            .await
            {
                println!("  {} Error displaying street info: {}", "⚠️".yellow(), e);
            }

            // Show current validation status
            let mut status_parts = Vec::new();

            // Check for combined street
            if existing_data.has_combined(normalized) {
                status_parts.push("Combined".to_string());
            }

            // Check for validation actions
            if let Some(validations) =
                existing_data.get_validations_simplified_for_old_normalized(normalized)
            {
                for validation in validations {
                    let validation_type = match validation.action.as_str() {
                        "keep" => "Keep".to_string(),
                        "replace" => {
                            if let Some(new_normalized) = &validation.new_normalized {
                                format!("Replace (replaced by {})", new_normalized)
                            } else {
                                "Replace".to_string()
                            }
                        }
                        "add_alternate" => {
                            if let Some(new_normalized) = &validation.new_normalized {
                                format!("Add Alternate (added as alternate to {})", new_normalized)
                            } else {
                                "Add Alternate".to_string()
                            }
                        }
                        "edit" => {
                            if let Some(new_normalized) = &validation.new_normalized {
                                // Try to get the corrected name from the combined street data
                                let corrected_name = existing_data
                                    .get_combined_street(new_normalized)
                                    .and_then(|street| street.corrected.as_ref())
                                    .unwrap_or(new_normalized);

                                format!("Edit (corrected to '{}')", corrected_name)
                            } else {
                                "Edit".to_string()
                            }
                        }
                        "future" => "Future".to_string(),
                        "validate_later" => "Validate Later".to_string(),
                        _ => validation.action.clone(),
                    };
                    status_parts.push(validation_type);
                }
            }

            // Check for ignored status
            if existing_data.is_ignored(normalized) {
                let ignore_reason = existing_data
                    .get_combined_street(normalized)
                    .and_then(|street| street.ignored_reason.as_ref())
                    .map(|s| s.as_str())
                    .unwrap_or("No reason");

                let ignore_type =
                    if ignore_reason.contains("Street touches boundary but not in municipality") {
                        "Ignored (Boundary)"
                    } else {
                        "Ignored (Municipality)" // Municipality-specific ignore
                    };
                status_parts.push(ignore_type.to_string());
            }

            // Check for errored status
            if existing_data.is_errored(normalized) {
                status_parts.push("Errored".to_string());
            }

            // Check for missing discriminator
            if existing_data.has_missing_discriminator(normalized) {
                status_parts.push("Missing Discriminator".to_string());
            }

            // Display current status if any exists
            if !status_parts.is_empty() {
                println!("  Current status: {}", status_parts.join(", ").green());
            }

            // Find similar streets using the helper function
            let potential_matches = calculate_potential_matches(
                normalized,
                normalizeds_to_match_with,
                all_parsed_streets_by_data_source,
            );

            // Display matches for this street
            if !potential_matches.is_empty() {
                let header_text = format!("\n--- Potential matches ---");
                println!("{}", header_text);

                // Display matches using the helper function
                display_potential_matches(
                    &potential_matches,
                    all_parsed_streets_by_data_source,
                    all_streets_by_data_source,
                );

                println!(); // Add a newline for better spacing
            }

            // Display menu options (exclude custom street edit to avoid recursion)
            println!("\n--- Actions for Custom Street ---");
            for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
                // Skip the custom street edit option to avoid recursion
                if !item.contains("edit a custom street") {
                    println!("  {}", item);
                }
            }
            println!("  (cancel) return to main menu");

            let prompt_text = format!("Action for custom street \"{}\"? ", normalized,);

            // Get user input directly (not through get_user_action to avoid recursion)
            print!("\n  {}", prompt_text);
            io::stdout().flush()?;

            // Enable raw mode for key detection
            terminal::enable_raw_mode()?;
            let mut action_input = String::new();

            let input_result = loop {
                match event::read() {
                    Ok(Event::Key(key_event)) => {
                        match key_event.code {
                            KeyCode::Char('c') if key_event.modifiers == KeyModifiers::CONTROL => {
                                println!("^C");
                                break Ok("cancel".to_string());
                            }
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
                                println!("\n  {} Cancelled", "↩️".yellow());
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
                    return Ok(true); // Continue with iteration, don't exit
                }
            };

            // Check for cancel
            if action.as_str() == "cancel" || action.is_empty() {
                println!("  {} Custom street edit cancelled", "↩️".yellow());
                return Ok(true); // Return true to continue iteration, not exit
            }

            // Clear all existing statuses and validation actions before applying new action
            // (except for ignore actions which set their own status)
            if !matches!(action.as_str(), "i" | "b" | "m") {
                use crate::cli::street_validation::combine_data_manager::clear_all_street_statuses;
                if let Err(e) = clear_all_street_statuses(normalized, municipality_code).await {
                    println!(
                        "  {} Warning: Failed to clear existing statuses: {}",
                        "⚠️".yellow(),
                        e
                    );
                }
            }

            // Handle the action directly
            let action_result = match action.as_str() {
                "k" => process_keep_action(
                    street_name,
                    normalized,
                    sources,
                    municipality_code,
                    existing_data,
                    all_streets_by_data_source,
                    all_parsed_streets_by_data_source,
                )
                .await
                .map(|_| true),
                "r" => {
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
                    .await
                }
                "a" => {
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
                    .await
                }
                "i" => process_ignore_action(street_name, normalized, None, None)
                    .await
                    .map(|_| true),
                "b" => process_ignore_action(
                    street_name,
                    normalized,
                    Some(municipality_code),
                    Some("Street touches boundary but not in municipality"),
                )
                .await
                .map(|_| true),
                "m" => {
                    process_ignore_action(street_name, normalized, Some(municipality_code), None)
                        .await
                        .map(|_| true)
                }
                "v" => process_validate_later_action(
                    street_name,
                    normalized,
                    sources,
                    municipality_code,
                )
                .await
                .map(|_| true),
                "e" => process_edit_action(
                    street_name,
                    normalized,
                    sources,
                    municipality_code,
                    existing_data,
                    all_streets_by_data_source,
                    all_parsed_streets_by_data_source,
                )
                .await
                .map(|_| true),
                "f" => process_future_action(
                    street_name,
                    normalized,
                    sources,
                    municipality_code,
                    existing_data,
                    all_streets_by_data_source,
                    all_parsed_streets_by_data_source,
                )
                .await
                .map(|_| true),
                "x" => process_error_action(
                    street_name,
                    normalized,
                    sources,
                    municipality_code,
                    all_streets_by_data_source,
                    all_parsed_streets_by_data_source,
                )
                .await
                .map(|_| true),
                "d" => {
                    process_missing_discriminator_action(street_name, normalized, municipality_code)
                        .await
                        .map(|_| true)
                }
                _ => {
                    // Try to parse as number for numbered matches
                    if let Ok(match_number) = action.parse::<usize>() {
                        if match_number > 0 && match_number <= potential_matches.len() {
                            let selected_match = &potential_matches[match_number - 1];
                            println!(
                                "  {} Processing numbered match: {} -> {}",
                                "🔄".yellow(),
                                street_name,
                                selected_match.0
                            );

                            // For numbered matches, we'll do a replacement by default
                            use crate::cli::street_validation::actions::replace::process_replace_action_with_match_number;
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
                            .await
                            .map(|_| true)
                        } else {
                            println!("  {} Invalid match number: {}", "❌".red(), match_number);
                            Ok(false)
                        }
                    } else {
                        println!("  {} Invalid action: '{}'", "❌".red(), action);
                        Ok(false)
                    }
                }
            };

            match action_result {
                Ok(true) => {
                    println!(
                        "  {} Custom street edit completed successfully",
                        "✅".green()
                    );
                    Ok(true)
                }
                Ok(false) => {
                    println!("  {} Action was not completed", "⚠️".yellow());
                    Ok(true) // Continue with iteration, don't exit
                }
                Err(e) => {
                    println!("  {} Error processing action: {}", "❌".red(), e);
                    Ok(true) // Continue with iteration, don't exit
                }
            }
        }
        None => {
            println!("  {} Custom street edit cancelled", "↩️".yellow());
            Ok(true) // Continue with iteration, don't exit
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
            )
            .await
        } else {
            println!("Empty input.");
            Ok(false) // Continue
        };

        match result {
            Ok(completed) => {
                if completed {
                    return Ok(true);
                } else {
                    // Continue the loop for another input
                    continue;
                }
            }
            Err(e) => return Err(e),
        }
    }
}
