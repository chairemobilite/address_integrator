use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input, Select};
use std::collections::{HashMap, HashSet};

use crate::cli::street_validation::helpers::find_original_name_with_priority;
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllParsedStreetsByDataSource, AllStreetsByDataSource,
};
use shared::types::parsed_street::ParsedStreet;

/// Result of a street search containing the street information
#[derive(Debug, Clone)]
pub struct StreetSearchResult {
    pub normalized: String,
    pub original_name: String,
    pub sources: Vec<String>,
    pub parsed_street: ParsedStreet,
}

impl StreetSearchResult {
    /// Create a display name for the search result
    pub fn display_name(&self) -> String {
        let abbreviated_sources: Vec<String> = self
            .sources
            .iter()
            .map(|source| {
                get_abbreviation_from_normal(source.as_str())
                    .unwrap_or(source.as_str())
                    .to_string()
            })
            .collect();

        format!("{} [{}]", self.original_name, abbreviated_sources.join("/"))
    }
}

/// Search for streets by name across all data sources for a specific municipality
pub async fn search_streets_interactive(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    _municipality_code: i32,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<Option<StreetSearchResult>> {
    // Perform the search
    let search_results = search_streets_by_name(
        search_term,
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
        normalizeds_to_match_with,
    );

    if search_results.is_empty() {
        println!("❌ No streets found matching '{}'.", search_term);
        return Ok(None);
    }

    // Always show the results in a numbered menu format
    println!("\n--- Search Results for '{}' ---", search_term.green());

    // Display numbered results
    for (i, result) in search_results.iter().enumerate() {
        let sources_display = format!("[{}]", get_sources_display(&result.sources));
        println!(
            " {}. {} {}",
            (i + 1).to_string().cyan(),
            result.original_name.white(),
            sources_display.dimmed()
        );
    }

    // Prepare selection options
    let theme = ColorfulTheme::default();
    let mut options = Vec::new();

    // Add numbered street options
    for (i, result) in search_results.iter().enumerate() {
        options.push(format!("{}. {}", i + 1, result.display_name()));
    }

    // Add navigation options
    options.push("🔄 Search again".to_string());
    options.push("❌ Cancel".to_string());

    // Show selection menu
    let selection = Select::with_theme(&theme)
        .with_prompt(format!(
            "Select a street (found {} matches)",
            search_results.len()
        ))
        .items(&options)
        .default(0)
        .interact_opt()?;

    match selection {
        Some(index) => {
            if index < search_results.len() {
                // Street selected
                let selected = search_results[index].clone();
                println!(
                    "  {} Selected: {} {}",
                    "✓".green(),
                    selected.original_name.green(),
                    format!("[{}]", get_sources_display(&selected.sources)).dimmed()
                );
                Ok(Some(selected))
            } else if index == search_results.len() {
                // Search again
                println!("  {} Please search again...", "🔄".yellow());
                Ok(None)
            } else {
                // Cancel
                println!("  {} Search cancelled.", "❌".yellow());
                Ok(None)
            }
        }
        None => {
            // User pressed Ctrl+C
            println!("  {} Search cancelled.", "❌".yellow());
            Ok(None)
        }
    }
}

/// Get street search input from user with interactive search
pub async fn get_street_search_input(
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    municipality_code: i32,
    normalizeds_to_match_with: &HashSet<String>,
) -> Result<Option<StreetSearchResult>> {
    let theme = ColorfulTheme::default();

    loop {
        // Get search input from user
        let search_term: String = Input::with_theme(&theme)
            .with_prompt("Enter street name to search (min 2 characters)")
            .allow_empty(false)
            .interact_text()?;

        let trimmed_search = search_term.trim();

        // Check minimum length
        if trimmed_search.len() < 2 {
            println!("  ⚠️  Please enter at least 2 characters.\n");
            continue;
        }

        // Search for streets with loading indicator
        print!("  🔍 Searching streets...");
        use std::io::{self, Write};
        io::stdout().flush()?;

        let result = search_streets_interactive(
            trimmed_search,
            all_parsed_streets_by_data_source,
            all_streets_by_data_source,
            municipality_code,
            normalizeds_to_match_with,
        )
        .await?;

        // Clear the searching message
        print!("\r                          \r");
        io::stdout().flush()?;

        match result {
            Some(street) => return Ok(Some(street)),
            None => {
                // If no results or user wants to search again, ask what to do
                let retry_options = vec![
                    "🔄 Try again with different search term",
                    "❌ Cancel search",
                ];

                let retry_choice = Select::with_theme(&theme)
                    .with_prompt("What would you like to do?")
                    .items(&retry_options)
                    .default(0)
                    .interact_opt()?;

                match retry_choice {
                    Some(0) => {
                        println!(); // Add spacing for next search
                        continue; // Try again
                    }
                    Some(1) | None => {
                        println!("  {} Search cancelled.", "❌".yellow());
                        return Ok(None);
                    }
                    _ => continue,
                }
            }
        }
    }
}

/// Search for streets by name pattern across all data sources
/// Returns a vector of matching streets with their information
pub fn search_streets_by_name(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    _all_streets_by_data_source: &AllStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
) -> Vec<StreetSearchResult> {
    let mut results = Vec::new();
    let search_lower = search_term.to_lowercase();

    // Track which streets we've already seen (by normalized name)
    let mut seen_normalized: HashMap<String, StreetSearchResult> = HashMap::new();

    // Search through all parsed streets, but only include those in normalizeds_to_match_with
    for (source_name, streets) in all_parsed_streets_by_data_source {
        for (normalized, parsed_street) in streets {
            // Only consider streets that are in the allowed set
            if !normalizeds_to_match_with.contains(normalized) {
                continue;
            }

            // Check if the original name contains the search term (case-insensitive)
            if parsed_street
                .original
                .to_lowercase()
                .contains(&search_lower)
            {
                // If we've already seen this normalized street, just add the source
                if let Some(existing_result) = seen_normalized.get_mut(normalized) {
                    if !existing_result.sources.contains(source_name) {
                        existing_result.sources.push(source_name.clone());
                    }
                } else {
                    // New street - create a new result
                    let result = StreetSearchResult {
                        normalized: normalized.clone(),
                        original_name: parsed_street.original.clone(),
                        sources: vec![source_name.clone()],
                        parsed_street: parsed_street.clone(),
                    };
                    seen_normalized.insert(normalized.clone(), result);
                }
            }
        }
    }

    // Convert HashMap to Vec and prioritize the original names
    for (normalized, mut result) in seen_normalized {
        // Use the prioritized original name for display
        if let Some(prioritized_name) =
            find_original_name_with_priority(&normalized, all_parsed_streets_by_data_source)
        {
            result.original_name = prioritized_name;
        }

        results.push(result);
    }

    // Sort results alphabetically by original name
    results.sort_by(|a, b| a.original_name.cmp(&b.original_name));

    results
}

/// Search for streets by name pattern across ALL data sources (including ignored, errored, etc.)
/// This is used for custom street editing where we want to search everything
pub fn search_all_streets_by_name(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    _all_streets_by_data_source: &AllStreetsByDataSource,
) -> Vec<StreetSearchResult> {
    let mut results = Vec::new();
    let search_lower = search_term.to_lowercase();

    // Track which streets we've already seen (by normalized name)
    let mut seen_normalized: HashMap<String, StreetSearchResult> = HashMap::new();

    // Search through ALL parsed streets without any filtering
    for (source_name, streets) in all_parsed_streets_by_data_source {
        for (normalized, parsed_street) in streets {
            // Check if the original name contains the search term (case-insensitive)
            if parsed_street
                .original
                .to_lowercase()
                .contains(&search_lower)
            {
                // If we've already seen this normalized street, just add the source
                if let Some(existing_result) = seen_normalized.get_mut(normalized) {
                    if !existing_result.sources.contains(source_name) {
                        existing_result.sources.push(source_name.clone());
                    }
                } else {
                    // New street - create a new result
                    let result = StreetSearchResult {
                        normalized: normalized.clone(),
                        original_name: parsed_street.original.clone(),
                        sources: vec![source_name.clone()],
                        parsed_street: parsed_street.clone(),
                    };
                    seen_normalized.insert(normalized.clone(), result);
                }
            }
        }
    }

    // Convert HashMap to Vec and prioritize the original names
    for (normalized, mut result) in seen_normalized {
        // Use the prioritized original name for display
        if let Some(prioritized_name) =
            find_original_name_with_priority(&normalized, all_parsed_streets_by_data_source)
        {
            result.original_name = prioritized_name;
        }

        results.push(result);
    }

    // Sort results alphabetically by original name
    results.sort_by(|a, b| a.original_name.cmp(&b.original_name));

    results
}

/// Search for streets interactively across ALL streets (for custom street editing)
pub async fn search_all_streets_interactive(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    _municipality_code: i32,
) -> Result<Option<StreetSearchResult>> {
    // Perform the search on ALL streets
    let search_results = search_all_streets_by_name(
        search_term,
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
    );

    if search_results.is_empty() {
        println!("❌ No streets found matching '{}'.", search_term);
        return Ok(None);
    }

    // Always show the results in a numbered menu format
    println!("\n--- Search Results for '{}' ---", search_term.green());

    // Display numbered results
    for (i, result) in search_results.iter().enumerate() {
        let sources_display = format!("[{}]", get_sources_display(&result.sources));
        println!(
            " {}. {} {}",
            (i + 1).to_string().cyan(),
            result.original_name.white(),
            sources_display.dimmed()
        );
    }

    // Prepare selection options
    let theme = ColorfulTheme::default();
    let mut options = Vec::new();

    // Add numbered street options
    for (i, result) in search_results.iter().enumerate() {
        options.push(format!("{}. {}", i + 1, result.display_name()));
    }

    // Add navigation options
    options.push("🔄 Search again".to_string());
    options.push("❌ Cancel".to_string());

    // Show selection menu
    let selection = Select::with_theme(&theme)
        .with_prompt(format!(
            "Select a street (found {} matches)",
            search_results.len()
        ))
        .items(&options)
        .default(0)
        .interact_opt()?;

    match selection {
        Some(index) => {
            if index < search_results.len() {
                // Street selected
                let selected = search_results[index].clone();
                println!(
                    "  {} Selected: {} {}",
                    "✓".green(),
                    selected.original_name.green(),
                    format!("[{}]", get_sources_display(&selected.sources)).dimmed()
                );
                Ok(Some(selected))
            } else if index == search_results.len() {
                // Search again
                println!("  {} Please search again...", "🔄".yellow());
                Ok(None)
            } else {
                // Cancel
                println!("  {} Search cancelled.", "❌".yellow());
                Ok(None)
            }
        }
        None => {
            // User pressed Ctrl+C
            println!("  {} Search cancelled.", "❌".yellow());
            Ok(None)
        }
    }
}

/// Get street search input for ALL streets (custom street editing)
pub async fn get_all_streets_search_input(
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    municipality_code: i32,
) -> Result<Option<StreetSearchResult>> {
    let theme = ColorfulTheme::default();

    loop {
        // Get search input from user
        let search_term: String = Input::with_theme(&theme)
            .with_prompt("Enter street name to search (min 2 characters)")
            .allow_empty(false)
            .interact_text()?;

        let trimmed_search = search_term.trim();

        // Check minimum length
        if trimmed_search.len() < 2 {
            println!("  ⚠️  Please enter at least 2 characters.\n");
            continue;
        }

        // Search for streets with loading indicator
        print!("  🔍 Searching all streets...");
        use std::io::{self, Write};
        io::stdout().flush()?;

        let result = search_all_streets_interactive(
            trimmed_search,
            all_parsed_streets_by_data_source,
            all_streets_by_data_source,
            municipality_code,
        )
        .await?;

        // Clear the searching message
        print!("\r                             \r");
        io::stdout().flush()?;

        match result {
            Some(street) => return Ok(Some(street)),
            None => {
                // If no results or user wants to search again, ask what to do
                let retry_options = vec![
                    "🔄 Try again with different search term",
                    "❌ Cancel search",
                ];

                let retry_choice = Select::with_theme(&theme)
                    .with_prompt("What would you like to do?")
                    .items(&retry_options)
                    .default(0)
                    .interact_opt()?;

                match retry_choice {
                    Some(0) => {
                        println!(); // Add spacing for next search
                        continue; // Try again
                    }
                    Some(1) | None => {
                        println!("  {} Search cancelled.", "❌".yellow());
                        return Ok(None);
                    }
                    _ => continue,
                }
            }
        }
    }
}

/// Helper function to format sources for display
fn get_sources_display(sources: &[String]) -> String {
    let abbreviated_sources: Vec<String> = sources
        .iter()
        .map(|source| {
            get_abbreviation_from_normal(source.as_str())
                .unwrap_or(source.as_str())
                .to_string()
        })
        .collect();
    abbreviated_sources.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::types::parsed_street::ParsedStreet;
    use std::collections::HashMap;

    fn create_test_parsed_street(original: &str) -> ParsedStreet {
        ParsedStreet {
            municipality_code: 123,
            original: original.to_string(),
            corrected: original.to_string(),
            normalized: original.to_lowercase().replace(" ", ""),
            generic: Some("rue".to_string()),
            generic_normalized: Some("rue".to_string()),
            specific: Some("test".to_string()),
            specific_normalized: Some("test".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            number: None,
            number_suffix: None,
        }
    }

    #[test]
    fn test_search_streets_by_name() {
        let mut all_parsed_streets = HashMap::new();
        let mut pr_streets = HashMap::new();
        let mut osm_streets = HashMap::new();

        // Add test streets
        pr_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));
        pr_streets.insert(
            "avtest".to_string(),
            create_test_parsed_street("Avenue Test"),
        );
        osm_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));

        all_parsed_streets.insert("Property Registry".to_string(), pr_streets);
        all_parsed_streets.insert("OpenStreetMap".to_string(), osm_streets);

        let all_streets_by_data_source = AllStreetsByDataSource {
            property_registry: HashMap::new(),
            quebec_odonyms: HashMap::new(),
            openstreetmap: HashMap::new(),
            stat_can_oda: HashMap::new(),
            dgeq: HashMap::new(),
            rqa: HashMap::new(),
            rqrr: HashMap::new(),
        };

        // Create test normalizeds_to_match_with set
        let mut normalizeds_to_match_with = HashSet::new();
        normalizeds_to_match_with.insert("ruetest".to_string());
        normalizeds_to_match_with.insert("avtest".to_string());

        // Test search
        let results = search_streets_by_name(
            "test",
            &all_parsed_streets,
            &all_streets_by_data_source,
            &normalizeds_to_match_with,
        );

        assert_eq!(results.len(), 2); // Should find 2 unique streets

        // Check that the "Rue Test" street has both sources
        let rue_test = results
            .iter()
            .find(|r| r.original_name == "Rue Test")
            .unwrap();
        assert_eq!(rue_test.sources.len(), 2);
        assert!(rue_test.sources.contains(&"Property Registry".to_string()));
        assert!(rue_test.sources.contains(&"OpenStreetMap".to_string()));
    }

    #[test]
    fn test_street_search_result_display_name() {
        let result = StreetSearchResult {
            normalized: "ruetest".to_string(),
            original_name: "Rue Test".to_string(),
            sources: vec!["Property Registry".to_string(), "OpenStreetMap".to_string()],
            parsed_street: create_test_parsed_street("Rue Test"),
        };

        let display = result.display_name();
        assert_eq!(display, "Rue Test [PR/OSM]");
    }
}
