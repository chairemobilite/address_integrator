use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::{
    save_ignored_street, DEFAULT_IGNORE_REASON,
};

/// Process "ignore_municipality" action for a street
pub async fn process_ignore_action(
    street_name: &str,
    normalized: &str,
    municipality_code: Option<i32>,
    reason: Option<&str>,
) -> Result<()> {
    match municipality_code {
        None => println!(
            "  {} Ignoring street name globally: {}",
            "✓".green(),
            street_name
        ),
        Some(code) => println!(
            "  {} Ignoring street name for municipality {}: {}",
            "✓".green(),
            code,
            street_name
        ),
    }

    // Save the street with "ignore_municipality" action
    if let Err(e) = save_ignored_street(
        street_name,
        normalized,
        municipality_code, // Specific municipality code
        reason.or(Some(DEFAULT_IGNORE_REASON)),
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
