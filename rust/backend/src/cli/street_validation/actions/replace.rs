use anyhow::Result;
use colored::*;

use crate::cli::street_validation::persistence::CombinedStreetData;

/// Process "replace" action for a street
pub async fn process_replace_action(
    _street_name: &str,
    _normalized_name: &str,
    _sources: &Vec<String>,
    _municipality_code: i32,
    _existing_data: &CombinedStreetData,
) -> Result<()> {
    // "replace by similar name found in other sources"
    println!(
        "  {} Replace functionality will be implemented soon",
        "⚠️".yellow()
    );
    // TODO: Implement replace functionality

    Ok(())
}
