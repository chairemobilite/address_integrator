use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::input::street_search::{
    get_street_search_input, StreetSearchResult,
};
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::{LinkKind, ValidationData};
use std::collections::HashSet;

/// Process search action in Replace mode
/// Searches for a street and uses it as the replacement for the current street
/// Returns true if action completed, false if cancelled
pub async fn process_search_replace_action(
    street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<bool> {
    println!(
        "\n  {} Searching for street to use as replacement...",
        "🔍".blue()
    );

    // Get user search input
    match get_street_search_input(
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
        municipality_code,
        normalizeds_to_match_with,
    )
    .await?
    {
        Some(search_result) => {
            println!(
                "  {} Using '{}' as replacement for '{}'",
                "✓".green(),
                search_result.original_name.green(),
                street_name.yellow()
            );

            // Handle the search result directly
            let data = ValidationData {
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            };
            process_search_replace_with_result(normalized, &data, &search_result).await?;

            println!(
                "  {} Search replace action completed successfully",
                "✅".green()
            );
            Ok(true) // Action completed
        }
        None => {
            println!("  {} Search cancelled, returning to menu", "↩️".yellow());
            Ok(false) // Action cancelled
        }
    }
}

/// Process search action in Add Alternate mode
/// Searches for a street and adds the current street as an alternate to the found street
/// Returns true if action completed, false if cancelled
pub async fn process_search_add_alternate_action(
    street_name: &str,
    normalized: &str,
    _sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<bool> {
    println!(
        "\n  {} Searching for street to add '{}' as alternate to...",
        "🔍".blue(),
        street_name.yellow()
    );

    // Get user search input
    match get_street_search_input(
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
        municipality_code,
        normalizeds_to_match_with,
    )
    .await?
    {
        Some(search_result) => {
            println!(
                "  {} Adding '{}' as alternate to '{}'",
                "✓".green(),
                street_name.yellow(),
                search_result.original_name.green()
            );

            // Handle the search result directly
            let data = ValidationData {
                municipality_code,
                existing_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
            };
            process_search_add_alternate_with_result(normalized, &data, &search_result).await?;

            println!(
                "  {} Search add alternate action completed successfully",
                "✅".green()
            );
            Ok(true) // Action completed
        }
        None => {
            println!("  {} Search cancelled, returning to menu", "↩️".yellow());
            Ok(false) // Action cancelled
        }
    }
}

/// Process replace action with a direct search result
async fn process_search_replace_with_result(
    normalized: &str,
    data: &ValidationData<'_>,
    search_result: &StreetSearchResult,
) -> Result<()> {
    let target_id = data
        .link(
            normalized,
            &search_result.normalized,
            LinkKind::Replace,
            None,
            true,
        )
        .await?;
    println!(
        "  {} Replacement saved (combined street ID: {})",
        "✓".green(),
        target_id
    );
    Ok(())
}

/// Process add alternate action with a direct search result
async fn process_search_add_alternate_with_result(
    normalized: &str,
    data: &ValidationData<'_>,
    search_result: &StreetSearchResult,
) -> Result<()> {
    let target_id = data
        .link(
            normalized,
            &search_result.normalized,
            LinkKind::AddAlternate,
            None,
            true,
        )
        .await?;
    println!(
        "  {} Alternate saved (combined street ID: {})",
        "✓".green(),
        target_id
    );
    Ok(())
}

#[cfg(test)]
mod tests {

    #[tokio::test]
    async fn test_validation_type_constants() {
        // Test that we're using the correct validation types
        use shared::types::CombinedStreetValidationType;

        // These should compile and be the expected enum variants
        let replace_type = CombinedStreetValidationType::Replace;
        let add_alternate_type = CombinedStreetValidationType::AddAlternate;
        let keep_type = CombinedStreetValidationType::Keep;

        // Basic enum matching test
        match replace_type {
            CombinedStreetValidationType::Replace => assert!(true),
            _ => assert!(false, "Replace type should match"),
        }

        match add_alternate_type {
            CombinedStreetValidationType::AddAlternate => assert!(true),
            _ => assert!(false, "AddAlternate type should match"),
        }

        match keep_type {
            CombinedStreetValidationType::Keep => assert!(true),
            _ => assert!(false, "Keep type should match"),
        }
    }
}
