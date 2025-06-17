use anyhow::{anyhow, Result};
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input, Select};

use crate::db::quebec_municipalities::queries::{
    get_municipality_by_code, search_municipalities, Municipality,
};
use crate::utils::is_municipality_code;

/// Get municipality input from user with autocomplete
pub async fn get_municipality_input() -> Result<Municipality> {
    let theme = ColorfulTheme::default();

    // Ask user for municipality code or name
    let user_input: String = Input::with_theme(&theme)
        .with_prompt("Enter municipality code (1-5 digits) or municipality name")
        .interact_text()?;

    let trimmed_input = user_input.trim();

    if is_municipality_code(trimmed_input) {
        // User entered a code, try to find exact match
        match get_municipality_by_code(trimmed_input).await? {
            Some(municipality) => {
                println!(
                    "{} Found municipality: {} ({})",
                    "✅".green(),
                    municipality.name.cyan(),
                    municipality.code.yellow()
                );
                Ok(municipality)
            }
            None => Err(anyhow!(
                "No municipality found with code: {}",
                trimmed_input
            )),
        }
    } else {
        // User entered a name, show search results
        let search_results = search_municipalities(trimmed_input, 10).await?;

        if search_results.is_empty() {
            return Err(anyhow!(
                "No municipalities found matching: {}",
                trimmed_input
            ));
        }

        if search_results.len() == 1 {
            // Only one result, use it directly
            let municipality = search_results.into_iter().next().unwrap();
            println!(
                "{} Found municipality: {} ({})",
                "✅".green(),
                municipality.name.cyan(),
                municipality.code.yellow()
            );
            Ok(municipality)
        } else {
            // Multiple results, let user choose
            let display_names: Vec<String> =
                search_results.iter().map(|m| m.display_name()).collect();

            let selection = Select::with_theme(&theme)
                .with_prompt("Select a municipality")
                .items(&display_names)
                .interact()?;

            Ok(search_results[selection].clone())
        }
    }
}

/// Main CLI function for street name validation
pub async fn run_street_name_validation_cli() -> Result<()> {
    println!("{}", "🏘️  Street Name Validation CLI".bold().cyan());
    println!("{}", "================================".cyan());
    println!();

    // Get municipality from user
    let selected_municipality = match get_municipality_input().await {
        Ok(municipality) => municipality,
        Err(e) => {
            eprintln!("{} {}", "❌".red(), e.to_string().red());
            std::process::exit(1);
        }
    };

    // Display selected municipality
    println!();
    println!("{}", "🎯 Selected Municipality:".bold().green());
    println!("   {}: {}", "ID".bold(), selected_municipality.id);
    println!(
        "   {}: {}",
        "Code".bold(),
        selected_municipality.code_int.unwrap().to_string().yellow()
    );
    println!(
        "   {}: {}",
        "Name".bold(),
        selected_municipality.name.cyan()
    );

    // TODO: Add street name validation logic here
    println!();
    println!(
        "{} {}",
        "📝".yellow(),
        "Street name validation will be implemented in the next step...".italic()
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_municipality_display_name() {
        let municipality = Municipality {
            id: 1,
            code: "12345".to_string(),
            code_int: Some(12345),
            name: "Montreal".to_string(),
        };
        assert_eq!(municipality.display_name(), "Montreal (12345)");
    }
}
