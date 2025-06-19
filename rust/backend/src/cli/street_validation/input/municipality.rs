use anyhow::{anyhow, Result};
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input, Select};

use crate::db::quebec_municipalities::queries::{
    get_municipality_by_code, search_municipalities, Municipality,
};
use crate::utils::municipality::{is_municipality_code, parse_municipality_code};

/// Get municipality input from user with autocomplete
pub async fn get_municipality_input() -> Result<Municipality> {
    let theme = ColorfulTheme::default();

    let user_input: String = Input::with_theme(&theme)
        .with_prompt("Enter municipality code (1-5 digits) or municipality name")
        .interact_text()?;

    let trimmed_input = user_input.trim();

    if is_municipality_code(trimmed_input) {
        match get_municipality_by_code(parse_municipality_code(trimmed_input)?).await? {
            Some(municipality) => {
                println!(
                    "{} Found municipality: {} ({})",
                    "✅".green(),
                    municipality.name.cyan(),
                    municipality.code_int.unwrap_or(0).to_string().yellow()
                );
                Ok(municipality)
            }
            None => Err(anyhow!(
                "No municipality found with code: {}",
                trimmed_input
            )),
        }
    } else {
        let search_results = search_municipalities(trimmed_input, 10).await?;

        if search_results.is_empty() {
            return Err(anyhow!(
                "No municipalities found matching: {}",
                trimmed_input
            ));
        }

        if search_results.len() == 1 {
            let municipality = search_results.into_iter().next().unwrap();
            println!(
                "{} Found municipality: {} ({})",
                "✅".green(),
                municipality.name.cyan(),
                municipality.code_int.unwrap_or(0).to_string().yellow()
            );
            Ok(municipality)
        } else {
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
