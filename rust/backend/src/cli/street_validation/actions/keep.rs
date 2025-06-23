use anyhow::Result;
use colored::*;
use shared::types::CombinedStreetValidationType;

use crate::cli::street_validation::combine_data_manager::{
    save_street_validation, CombinedStreetGroup,
};

/// Process "keep" action for a street
pub async fn process_keep_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
) -> Result<()> {
    println!("  {} Keeping street name: {}", "✓".green(), street_name);

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"PR".to_string());
    let in_quebec_odonyms = sources.contains(&"QO".to_string());
    let in_openstreetmap = sources.contains(&"OSM".to_string());
    let in_stat_can_oda = sources.contains(&"ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ".to_string());

    // Create source tuple for the save function
    let sources_tuple = (
        in_property_registry,
        in_quebec_odonyms,
        in_openstreetmap,
        in_stat_can_oda,
        in_dgeq,
        in_adresses_quebec,
    );

    // Save the street with "keep" action
    if let Err(e) = save_street_validation(
        street_name,
        normalized,
        CombinedStreetValidationType::Keep,
        municipality_code,
        None, // No new name for "keep" action
        Some("User selected to keep this street name"),
        sources_tuple,
        existing_data,
    )
    .await
    {
        println!(
            "  {} Error saving street validation: {}",
            "❌".red(),
            e.to_string().red()
        );
    } else {
        println!("  {} Street saved successfully", "✓".green());
    }

    Ok(())
}
