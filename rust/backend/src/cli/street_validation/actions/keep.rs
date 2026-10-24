use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::ValidationData;

/// Process "keep" action for a street
pub async fn process_keep_action(
    street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<()> {
    println!("  {} Keeping street name: {}", "✓".green(), street_name);

    let data = ValidationData {
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
    };
    let combined_street_id = data.keep(normalized).await?;

    println!(
        "  {} Street saved successfully (combined street ID: {})",
        "✓".green(),
        combined_street_id
    );

    Ok(())
}
