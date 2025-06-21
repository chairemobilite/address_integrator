use anyhow::Result;
use colored::*;
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    terminal,
};
use std::io::{self, Write};

use crate::cli::street_validation::actions::ignore::process_ignore_action;
use crate::cli::street_validation::actions::keep::process_keep_action;
use crate::cli::street_validation::actions::replace::process_replace_action;
use crate::cli::street_validation::persistence::CombinedStreetData;

/// Process user's menu selection
pub async fn handle_menu_selection(
    selection: &str,
    street_name: &str,
    normalized_name: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetData,
) -> Result<bool> {
    // Handle both index selection and shortcut keys
    match selection {
        // Index-based selection (from dialoguer) or shortcut keys
        "0" | "k" => {
            // "keep as is as a separate street name"
            process_keep_action(
                street_name,
                normalized_name,
                sources,
                municipality_code,
                existing_data,
            )
            .await?;
            Ok(true)
        }
        "1" | "r" => {
            // "replace by similar name found in other sources"
            process_replace_action(
                street_name,
                normalized_name,
                sources,
                municipality_code,
                existing_data,
            )
            .await?;
            Ok(true)
        }
        "2" | "a" => {
            // "add as alternate name"
            println!(
                "  {} Add as alternate name not yet implemented",
                "⚠️".yellow()
            );
            Ok(false)
        }
        "3" | "i" => {
            // "ignore for all municipalities (i)"
            process_ignore_action(street_name, normalized_name, None).await?;
            Ok(true)
        }
        "4" | "m" => {
            // "ignore only for this municipality (m)"
            process_ignore_action(street_name, normalized_name, Some(municipality_code)).await?;
            Ok(true)
        }
        "5" | "v" => {
            // "add to the investigate/validate later list"
            println!(
                "  {} Add to investigate/validate later not yet implemented",
                "⚠️".yellow()
            );
            Ok(false)
        }
        "6" | "e" => {
            // "edit name"
            println!("  {} Edit name not yet implemented", "⚠️".yellow());
            Ok(false)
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
    normalized_name: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetData,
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
            normalized_name,
            sources,
            municipality_code,
            existing_data,
        )
        .await
    } else {
        println!("'Esc' key pressed.");
        Ok(true) // Treat Esc as "handled" to prevent exiting the whole process
    };

    result
}
