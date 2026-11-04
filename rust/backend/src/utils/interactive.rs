use anyhow::Result;
use colored::Colorize;
use dialoguer::{theme::ColorfulTheme, Confirm, Input, Select};
use std::io::{self, IsTerminal, Write};

use crate::db::dgeq::queries::{
    search_municipalities, search_municipalities_by_code, Municipality,
};

/// Interactive municipality selector with autocomplete
/// Returns the selected municipality or None if cancelled
pub async fn select_municipality_interactive() -> Result<Option<Municipality>> {
    println!("🏘️  Municipality Selection");
    println!("Search for municipalities by name or code.");
    println!("Press Ctrl+C to cancel.\n");

    loop {
        // Ask user what type of search they want
        let search_options = vec![
            "🏙️  Search by municipality name",
            "🔢 Search by municipality code",
            "🔍 Search both (name and code)",
            "❌ Cancel",
        ];

        let search_type = Select::with_theme(&ColorfulTheme::default())
            .with_prompt("How would you like to search?")
            .items(&search_options)
            .default(0)
            .interact_opt()?;

        match search_type {
            Some(0) => {
                // Search by name
                if let Some(municipality) = search_by_type("name", SearchType::Name).await? {
                    return Ok(Some(municipality));
                }
            }
            Some(1) => {
                // Search by code
                if let Some(municipality) = search_by_type("code", SearchType::Code).await? {
                    return Ok(Some(municipality));
                }
            }
            Some(2) => {
                // Search both
                if let Some(municipality) = search_by_type("name or code", SearchType::Both).await?
                {
                    return Ok(Some(municipality));
                }
            }
            Some(3) | None => {
                // Cancel or Ctrl+C
                println!("❌ Cancelled.");
                return Ok(None);
            }
            _ => continue,
        }
    }
}

#[derive(Debug)]
enum SearchType {
    Name,
    Code,
    Both,
}

/// Perform search by the specified type
async fn search_by_type(
    search_label: &str,
    search_type: SearchType,
) -> Result<Option<Municipality>> {
    loop {
        // Get search input from user
        let search_term: String = Input::with_theme(&ColorfulTheme::default())
            .with_prompt(format!("Search by {} (min 2 characters)", search_label))
            .allow_empty(false)
            .interact_text()?;

        // Check minimum length
        if search_term.len() < 2 {
            println!("⚠️  Please enter at least 2 characters.\n");
            continue;
        }

        // Search for municipalities based on type
        print!("🔍 Searching...");
        io::stdout().flush()?;

        let municipalities = match search_type {
            SearchType::Name => {
                // For name-only search, we could create a name-specific function
                // For now, use the general search but it will include code matches too
                search_municipalities(&search_term, 10).await?
            }
            SearchType::Code => search_municipalities_by_code(&search_term, 10).await?,
            SearchType::Both => search_municipalities(&search_term, 10).await?,
        };

        // Clear the searching message
        print!("\r           \r");
        io::stdout().flush()?;

        if municipalities.is_empty() {
            println!("❌ No municipalities found matching '{}'.\n", search_term);

            // Ask if they want to try again or go back
            let retry_options = vec![
                "🔄 Try again with different search term",
                "⬅️  Go back to search type selection",
                "❌ Cancel",
            ];

            let retry_choice = Select::with_theme(&ColorfulTheme::default())
                .with_prompt("What would you like to do?")
                .items(&retry_options)
                .default(0)
                .interact_opt()?;

            match retry_choice {
                Some(0) => continue,        // Try again
                Some(1) => return Ok(None), // Go back (will return to main menu)
                Some(2) | None => {
                    println!("❌ Cancelled.");
                    std::process::exit(0);
                }
                _ => continue,
            }
        }

        // Prepare options for selection
        let mut options = Vec::new();
        for municipality in &municipalities {
            let display_name = if let Some(code) = &municipality.code {
                format!("{} ({})", municipality.name, code)
            } else {
                municipality.name.clone()
            };
            options.push(display_name);
        }

        // Add navigation options
        options.push("🔄 Search again".to_string());
        options.push("⬅️  Back to search type".to_string());
        options.push("❌ Cancel".to_string());

        // Show selection menu
        let selection = Select::with_theme(&ColorfulTheme::default())
            .with_prompt(format!("Found {} municipalities:", municipalities.len()))
            .items(&options)
            .default(0)
            .interact_opt()?;

        match selection {
            Some(index) => {
                if index < municipalities.len() {
                    // Municipality selected
                    let selected = municipalities[index].clone();
                    if let Some(code) = &selected.code {
                        println!(
                            "✅ Selected: {} {}",
                            selected.name.green(),
                            format!("({})", code).dimmed()
                        );
                    } else {
                        println!("✅ Selected: {}", selected.name.green());
                    }
                    return Ok(Some(selected));
                } else if index == municipalities.len() {
                    // Search again
                    println!();
                    continue;
                } else if index == municipalities.len() + 1 {
                    // Back to search type
                    return Ok(None);
                } else {
                    // Cancel
                    println!("❌ Cancelled.");
                    std::process::exit(0);
                }
            }
            None => {
                // User pressed Ctrl+C
                println!("❌ Cancelled.");
                std::process::exit(0);
            }
        }
    }
}

/// Ask a yes/no confirmation, answered yes by `--yes`
///
/// * `prompt` - Question shown to the user
/// * `yes` - Whether `--yes` was given, confirming without prompting
///
/// Errors without a terminal and without `--yes`, instead of blocking or reading an empty answer.
pub fn confirm(prompt: &str, yes: bool) -> anyhow::Result<bool> {
    if yes {
        return Ok(true);
    }
    if !io::stdin().is_terminal() {
        anyhow::bail!(
            "Confirmation needed in non-interactive mode ({prompt}); pass --yes to confirm"
        );
    }
    Confirm::new()
        .with_prompt(prompt)
        .default(false)
        .interact()
        .map_err(|e| anyhow::anyhow!("Failed to read the confirmation: {e}"))
}

#[cfg(test)]
mod tests {
    // Note: Interactive functions are difficult to test automatically
    // These would require mocking user input or integration tests
}
