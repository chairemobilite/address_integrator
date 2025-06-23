use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::save_ignored_street;

/// Process "ignore_municipality" action for a street
pub async fn process_ignore_action(
    street_name: &str,
    normalized: &str,
    municipality_code: Option<i32>,
    reason: Option<&str>,
) -> Result<()> {
    if municipality_code.is_none() {
        println!(
            "  {} Ignoring street name globally: {}",
            "✓".green(),
            street_name
        );
    } else {
        println!(
            "  {} Ignoring street name for municipality {}: {}",
            "✓".green(),
            municipality_code.unwrap(),
            street_name
        );
    }

    // Save the street with "ignore_municipality" action
    if let Err(e) = save_ignored_street(
        street_name,
        normalized,
        municipality_code, // Specific municipality code
        reason.or(Some("User selected to ignore this street name")),
    )
    .await
    {
        println!(
            "  {} Error saving ignored street: {}",
            "❌".red(),
            e.to_string().red()
        );
    } else {
        println!(
            "  {} Street added to municipality ignore list successfully",
            "✓".green()
        );
    }

    Ok(())
}
