use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::ValidationData;

/// Process "future" action for a street - marks it as proposed or under construction
pub async fn process_future_action(
    street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<()> {
    println!("\n--- Mark as Future/Under construction/Proposed Street ---");
    println!("  Street name: {}", street_name.cyan());
    println!("  Marking as proposed or under construction (recheck in the future)");

    let data = ValidationData {
        municipality_code,
        existing_data,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
    };
    let combined_street_id = data.future(normalized).await?;

    println!(
        "  {} Future action completed successfully (combined street ID: {})",
        "✅".green(),
        combined_street_id
    );
    Ok(())
}
