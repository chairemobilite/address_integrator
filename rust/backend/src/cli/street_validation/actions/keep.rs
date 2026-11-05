use anyhow::Result;
use colored::*;

use crate::cli::street_validation::service::ValidationData;

/// Process "keep" action for a street
pub async fn process_keep_action(
    street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
    data: &ValidationData<'_>,
) -> Result<()> {
    println!("  {} Keeping street name: {}", "✓".green(), street_name);
    let combined_street_id = data.keep(normalized).await?;

    println!(
        "  {} Street saved successfully (combined street ID: {})",
        "✓".green(),
        combined_street_id
    );

    Ok(())
}
