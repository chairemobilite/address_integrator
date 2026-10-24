use anyhow::Result;
use colored::*;
use std::io::{self, Write};

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::ValidationData;

/// Process "edit" action for a street - allows user to manually correct the street name
pub async fn process_edit_action(
    street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<()> {
    println!("\n--- Edit Street Name ---");
    println!("  Current street name: {}", street_name.cyan());
    println!("  Current normalized:  {}", normalized.dimmed());

    // Prompt user for the corrected street name
    println!("\n  Enter the corrected street name (or press Enter with empty input to cancel):");
    print!("  > ");
    io::stdout().flush()?;

    // Read user input normally
    let mut corrected_name = String::new();
    io::stdin().read_line(&mut corrected_name)?;

    // Validate the input
    if corrected_name.trim().is_empty() {
        println!("  {} Empty street name is not allowed", "❌".red());
        return Ok(());
    }

    let corrected_name = corrected_name.trim().to_string();

    // Parse the corrected street name
    let corrected_parsed =
        match crate::utils::street_names::parse_street(&corrected_name, municipality_code) {
            Ok(parsed) => parsed,
            Err(e) => {
                println!(
                    "  {} Error parsing corrected street name: {}",
                    "❌".red(),
                    e
                );
                return Ok(());
            }
        };

    println!(
        "  {} Corrected street name: {}",
        "✓".green(),
        corrected_name.green()
    );
    println!(
        "  Corrected normalized:  {}",
        corrected_parsed.normalized.dimmed()
    );

    let data = ValidationData {
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
    };
    let combined_street_id = data.edit(normalized, &corrected_name).await?;

    println!(
        "  {} Edit action completed successfully (combined street ID: {})",
        "✅".green(),
        combined_street_id
    );
    Ok(())
}
