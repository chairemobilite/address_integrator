use anyhow::Result;
use colored::*;

use crate::cli::street_validation::actions::ignore::process_ignore_action;
use crate::cli::street_validation::actions::keep::process_keep_action;
use crate::cli::street_validation::actions::replace::process_replace_action;
use crate::cli::street_validation::persistence::CombinedStreetData;

/// Process user's menu selection
pub async fn handle_menu_selection(
    selection_index: usize,
    street_name: &str,
    normalized_name: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetData,
) -> Result<()> {
    match selection_index {
        0 => {
            // "keep as is as a separate street name"
            process_keep_action(
                street_name,
                normalized_name,
                sources,
                municipality_code,
                existing_data,
            )
            .await
        }
        1 => {
            // "replace by similar name found in other sources"
            process_replace_action(
                street_name,
                normalized_name,
                sources,
                municipality_code,
                existing_data,
            )
            .await
        }
        3 => {
            // "ignore for all municipalities (i)"
            process_ignore_action(street_name, normalized_name, None).await
        }
        4 => {
            // "ignore only for this municipality (m)"
            process_ignore_action(street_name, normalized_name, Some(municipality_code)).await
        }
        // Add other actions here as they are implemented
        _ => {
            println!("  {} Action not yet implemented", "⚠️".yellow());
            Ok(())
        }
    }
}
