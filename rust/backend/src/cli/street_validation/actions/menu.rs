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
use crate::cli::street_validation::combine_data_manager::{
    clear_all_street_statuses, CombinedStreetGroup, BOUNDARY_IGNORE_REASON,
};
use crate::cli::street_validation::helpers::calculate_potential_matches;
use crate::cli::street_validation::input::street_search::get_street_search_input;
use crate::cli::street_validation::models::display_street_info;
use crate::cli::street_validation::models::{
    AllParsedStreetsByDataSource, AllStreetsByDataSource, STREET_VARIANT_MENU_ITEMS,
};
use crate::cli::street_validation::service::ValidationData;
use crate::cli::street_validation::utils::display::display_potential_matches;
use crate::db::quebec_municipalities::queries::get_municipality_by_code;

/// Process user's menu selection
pub async fn handle_menu_selection(
    selection: &str,
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    data: &ValidationData<'_>,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<bool> {
    let ValidationData {
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
    } = *data;
    // Handle both letter shortcuts and match numbers
    match selection {
        // Letter-based shortcuts
        "k" => {
            // "keep as is as a separate street name"
            process_keep_action(street_name, normalized, sources, data).await?;
            Ok(true)
        }
        "r" => {
            // "replace by similar name found in other sources" - directly search for custom street
            let completed = process_search_replace_action(
                street_name,
                normalized,
                sources,
                data,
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
                data,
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
                Some(BOUNDARY_IGNORE_REASON),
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
            process_edit_action(street_name, normalized, sources, data).await?;
            Ok(true)
        }
        "f" => {
            // "proposed or under construction (recheck in the future)"
            process_future_action(street_name, normalized, sources, data).await?;
            Ok(true)
        }
        "x" => {
            // "error - needs correction at data source level"
            process_error_action(street_name, normalized, municipality_code).await?;
            Ok(true)
        }
        "c" => {
            // "edit a custom street", boxed since the custom street edit calls this function
            let completed = Box::pin(process_custom_street_edit_action(
                municipality_code,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
                existing_data,
            ))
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
                        data,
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

/// Line typed in raw mode
enum RawLine {
    /// Enter pressed: the typed text
    Entered(String),
    /// Escape pressed
    Escaped,
    /// Ctrl-C pressed
    Interrupted,
}

/// Read a line in raw mode, with backspace support, Escape and Ctrl-C
///
/// * `initial` - Text already typed, printed first
/// * `accept` - Characters kept in the line, the other keys are ignored
fn read_raw_line(initial: &str, accept: impl Fn(char) -> bool) -> Result<RawLine> {
    let mut line = initial.to_string();
    print!("{}", line);
    io::stdout().flush()?;
    terminal::enable_raw_mode()?;
    let result = read_raw_keys(&mut line, accept);
    // Raw mode is left on every exit, errors included
    terminal::disable_raw_mode()?;
    result
}

/// Keys of [`read_raw_line`], with the terminal in raw mode
fn read_raw_keys(line: &mut String, accept: impl Fn(char) -> bool) -> Result<RawLine> {
    loop {
        let Event::Key(key_event) = event::read()? else {
            continue;
        };
        match key_event.code {
            KeyCode::Char('c') if key_event.modifiers == KeyModifiers::CONTROL => {
                println!("^C");
                return Ok(RawLine::Interrupted);
            }
            KeyCode::Char(c) if accept(c) => {
                line.push(c);
                print!("{}", c);
                io::stdout().flush()?;
            }
            KeyCode::Backspace => {
                if line.pop().is_some() {
                    print!("\x08 \x08"); // Move back, print space, move back again
                    io::stdout().flush()?;
                }
            }
            KeyCode::Enter => {
                println!();
                return Ok(RawLine::Entered(std::mem::take(line)));
            }
            KeyCode::Esc => {
                println!();
                return Ok(RawLine::Escaped);
            }
            _ => {} // Ignore other keys
        }
    }
}

/// Actions of the custom street edit: those of the street menu, except the custom street edit (c)
/// and keeping the current status (h), since the statuses are cleared before the action
const CUSTOM_EDIT_ACTIONS: &[&str] = &["k", "r", "a", "d", "i", "b", "m", "v", "e", "f", "x"];
/// Ignore actions set their own status: the statuses of the street are kept before them
const IGNORE_ACTIONS: &[&str] = &["i", "b", "m"];

/// Process custom street edit action
/// Allows user to search for any street and edit its validation status
///
/// Returns `true`: the validation continues, whether the edit is done, cancelled or failed.
pub async fn process_custom_street_edit_action(
    municipality_code: i32,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
    existing_data: &CombinedStreetGroup,
) -> Result<bool> {
    let data = ValidationData {
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
    };

    println!("\n{}", "--- Edit Custom Street ---".bold().cyan());

    // Get municipality name for search links
    let municipality_name = match get_municipality_by_code(municipality_code).await? {
        Some(municipality) => municipality.name,
        None => "Quebec".to_string(), // Fallback
    };

    // Search among all the streets, ignored, errored and validated ones included
    let Some(search_result) = get_street_search_input(all_parsed_streets_by_data_source, None)?
    else {
        println!("  {} Custom street edit cancelled", "↩️".yellow());
        return Ok(true);
    };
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

    let status_parts = existing_data.status_labels(normalized);
    if !status_parts.is_empty() {
        println!("  Current status: {}", status_parts.join(", ").green());
    }

    let potential_matches = calculate_potential_matches(
        normalized,
        normalizeds_to_match_with,
        all_parsed_streets_by_data_source,
    );
    if !potential_matches.is_empty() {
        println!("\n--- Potential matches ---");
        display_potential_matches(
            &potential_matches,
            all_parsed_streets_by_data_source,
            all_streets_by_data_source,
        );
        println!(); // Add a newline for better spacing
    }

    // Display menu options (exclude custom street edit to avoid recursion)
    println!("\n--- Actions for Custom Street ---");
    for &item in STREET_VARIANT_MENU_ITEMS.iter() {
        if !item.contains("edit a custom street") {
            println!("  {}", item);
        }
    }
    println!("  (cancel) return to main menu");
    print!("\n  Action for custom street \"{}\"? ", normalized);
    io::stdout().flush()?;

    let action = match read_raw_line("", |_| true) {
        Ok(RawLine::Entered(action)) => action.trim().to_string(),
        Ok(RawLine::Escaped | RawLine::Interrupted) => String::new(),
        Err(e) => {
            println!("  {} Error reading input: {}", "❌".red(), e);
            return Ok(true);
        }
    };
    if action.is_empty() || action == "cancel" {
        println!("  {} Custom street edit cancelled", "↩️".yellow());
        return Ok(true);
    }
    let is_match_number = action
        .parse::<usize>()
        .is_ok_and(|number| (1..=potential_matches.len()).contains(&number));
    if !is_match_number && !CUSTOM_EDIT_ACTIONS.contains(&action.as_str()) {
        println!("  {} Invalid action: '{}'", "❌".red(), action);
        return Ok(true);
    }

    // Clear all existing statuses and validation actions before applying new action
    if !IGNORE_ACTIONS.contains(&action.as_str()) {
        if let Err(e) = clear_all_street_statuses(normalized, municipality_code).await {
            println!(
                "  {} Warning: Failed to clear existing statuses: {}",
                "⚠️".yellow(),
                e
            );
        }
    }

    match handle_menu_selection(
        &action,
        street_name,
        normalized,
        sources,
        &data,
        normalizeds_to_match_with,
    )
    .await
    {
        Ok(true) => println!(
            "  {} Custom street edit completed successfully",
            "✅".green()
        ),
        Ok(false) => println!("  {} Action was not completed", "⚠️".yellow()),
        Err(e) => println!("  {} Error processing action: {}", "❌".red(), e),
    }
    Ok(true)
}

/// Prompt for the action on a street until one is completed
///
/// * `prompt_text` - Prompt printed before the input
/// * `street_name` - Original name of the street
/// * `normalized` - Normalized name of the street
/// * `sources` - Sources having the street
/// * `data` - Municipality, combined streets and streets of the sources
/// * `normalizeds_to_match_with` - Streets the potential matches are searched in
///
/// Returns `false` when the user interrupts with Ctrl-C.
pub async fn get_user_action(
    prompt_text: &str,
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    data: &ValidationData<'_>,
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
            if terminal::enable_raw_mode().is_ok() {
                if let Ok(Event::Key(key_event)) = event::read() {
                    terminal::disable_raw_mode()?;

                    match key_event.code {
                        KeyCode::Char(c) if c.is_ascii_digit() => {
                            // For digits, start multi-character input with backspace support
                            match read_raw_line(&c.to_string(), |c| c.is_ascii_digit()) {
                                Ok(RawLine::Entered(number)) => break number,
                                Ok(RawLine::Escaped) => break String::new(),
                                Ok(RawLine::Interrupted) | Err(_) => return Ok(false),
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
                data,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_edit_actions_are_menu_actions() {
        for action in CUSTOM_EDIT_ACTIONS.iter().chain(IGNORE_ACTIONS) {
            // Shortcuts of an item: "(r/#) replace ..." has "r" and "#"
            let has_shortcut = |item: &&str| {
                item.strip_prefix('(')
                    .and_then(|rest| rest.split(')').next())
                    .is_some_and(|keys| keys.split('/').any(|key| key == *action))
            };
            assert!(
                STREET_VARIANT_MENU_ITEMS.iter().any(has_shortcut),
                "{action} is not in the street menu"
            );
        }
        for action in IGNORE_ACTIONS {
            assert!(CUSTOM_EDIT_ACTIONS.contains(action), "{action}");
        }
    }
}
