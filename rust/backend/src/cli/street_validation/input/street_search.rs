use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input, Select};
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use crate::cli::street_validation::helpers::find_original_name_with_priority;
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllParsedStreetsByDataSource,
};
use shared::types::parsed_street::ParsedStreet;

/// Minimum length of a search term, shorter terms match too many streets
const MIN_SEARCH_LENGTH: usize = 2;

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
        format!(
            "{} [{}]",
            self.original_name,
            get_sources_display(&self.sources)
        )
    }
}

/// Ask a street name to the user until one of the matching streets is selected or the search is
/// cancelled
///
/// * `all_parsed_streets_by_data_source` - Parsed streets of each source, by normalized name
/// * `allowed` - Normalized names that can be selected, `None` for all the streets (ignored,
///   errored and validated ones included)
pub fn get_street_search_input(
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    allowed: Option<&HashSet<String>>,
) -> Result<Option<StreetSearchResult>> {
    let theme = ColorfulTheme::default();

    loop {
        let search_term: String = Input::with_theme(&theme)
            .with_prompt(format!(
                "Enter street name to search (min {MIN_SEARCH_LENGTH} characters)"
            ))
            .allow_empty(false)
            .interact_text()?;
        let search_term = search_term.trim();
        if search_term.len() < MIN_SEARCH_LENGTH {
            println!("  ⚠️  Please enter at least {MIN_SEARCH_LENGTH} characters.\n");
            continue;
        }

        print!("  🔍 Searching streets...");
        io::stdout().flush()?;
        let results =
            search_streets_by_name(search_term, all_parsed_streets_by_data_source, allowed);
        // Erase the searching message
        print!("\r                          \r");
        io::stdout().flush()?;

        if let Some(street) = select_street(search_term, &results)? {
            return Ok(Some(street));
        }

        // No result, "search again" or cancel in the results menu: ask what to do
        let retry_choice = Select::with_theme(&theme)
            .with_prompt("What would you like to do?")
            .items([
                "🔄 Try again with different search term",
                "❌ Cancel search",
            ])
            .default(0)
            .interact_opt()?;
        if retry_choice != Some(0) {
            println!("  {} Search cancelled.", "❌".yellow());
            return Ok(None);
        }
        println!();
    }
}

/// Show the streets found for `search_term` in a menu, with "search again" and "cancel" entries
///
/// Returns the selected street, `None` when there is none, or when the user searches again or cancels.
fn select_street(
    search_term: &str,
    results: &[StreetSearchResult],
) -> Result<Option<StreetSearchResult>> {
    if results.is_empty() {
        println!("❌ No streets found matching '{}'.", search_term);
        return Ok(None);
    }

    println!("\n--- Search Results for '{}' ---", search_term.green());
    for (i, result) in results.iter().enumerate() {
        println!(
            " {}. {} {}",
            (i + 1).to_string().cyan(),
            result.original_name.white(),
            format!("[{}]", get_sources_display(&result.sources)).dimmed()
        );
    }

    let mut options: Vec<String> = results
        .iter()
        .enumerate()
        .map(|(i, result)| format!("{}. {}", i + 1, result.display_name()))
        .collect();
    options.push("🔄 Search again".to_string());
    options.push("❌ Cancel".to_string());

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt(format!("Select a street (found {} matches)", results.len()))
        .items(&options)
        .default(0)
        .interact_opt()?;

    match selection {
        Some(index) if index < results.len() => {
            let selected = results[index].clone();
            println!(
                "  {} Selected: {} {}",
                "✓".green(),
                selected.original_name.green(),
                format!("[{}]", get_sources_display(&selected.sources)).dimmed()
            );
            Ok(Some(selected))
        }
        Some(index) if index == results.len() => {
            println!("  {} Please search again...", "🔄".yellow());
            Ok(None)
        }
        // Cancel entry, or Ctrl+C
        _ => {
            println!("  {} Search cancelled.", "❌".yellow());
            Ok(None)
        }
    }
}

/// Streets whose original name in any source contains `search_term` (case-insensitive), one per
/// normalized name with the sources having it, named by the source of highest priority and sorted by
/// name
///
/// * `search_term` - Part of the street name
/// * `all_parsed_streets_by_data_source` - Parsed streets of each source, by normalized name
/// * `allowed` - Normalized names to search, `None` for all the streets
pub fn search_streets_by_name(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    allowed: Option<&HashSet<String>>,
) -> Vec<StreetSearchResult> {
    let search_lower = search_term.to_lowercase();
    let mut by_normalized: HashMap<String, StreetSearchResult> = HashMap::new();

    for (source_name, streets) in all_parsed_streets_by_data_source {
        for (normalized, parsed_street) in streets {
            if allowed.is_some_and(|allowed| !allowed.contains(normalized))
                || !parsed_street
                    .original
                    .to_lowercase()
                    .contains(&search_lower)
            {
                continue;
            }
            let result =
                by_normalized
                    .entry(normalized.clone())
                    .or_insert_with(|| StreetSearchResult {
                        normalized: normalized.clone(),
                        original_name: parsed_street.original.clone(),
                        sources: Vec::new(),
                        parsed_street: parsed_street.clone(),
                    });
            if !result.sources.contains(source_name) {
                result.sources.push(source_name.clone());
            }
        }
    }

    let mut results: Vec<StreetSearchResult> = by_normalized
        .into_values()
        .map(|mut result| {
            if let Some(name) = find_original_name_with_priority(
                &result.normalized,
                all_parsed_streets_by_data_source,
            ) {
                result.original_name = name;
            }
            result
        })
        .collect();
    results.sort_by(|a, b| a.original_name.cmp(&b.original_name));
    results
}

/// Sources joined by "/", abbreviated when they have an abbreviation (ex: "PR/OSM")
fn get_sources_display(sources: &[String]) -> String {
    sources
        .iter()
        .map(|source| get_abbreviation_from_normal(source).unwrap_or(source))
        .collect::<Vec<_>>()
        .join("/")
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
        let mut pr_streets = HashMap::new();
        pr_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));
        pr_streets.insert(
            "avtest".to_string(),
            create_test_parsed_street("Avenue Test"),
        );
        let mut osm_streets = HashMap::new();
        osm_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));
        let all_parsed_streets = HashMap::from([
            ("Property Registry".to_string(), pr_streets),
            ("OpenStreetMap".to_string(), osm_streets),
        ]);
        let only_rue: HashSet<String> = HashSet::from(["ruetest".to_string()]);

        // (search term, allowed, expected names with their number of sources)
        type Case<'a> = (&'a str, Option<&'a HashSet<String>>, Vec<(&'a str, usize)>);
        let cases: [Case; 4] = [
            ("test", None, vec![("Avenue Test", 1), ("Rue Test", 2)]),
            ("TEST", Some(&only_rue), vec![("Rue Test", 2)]),
            ("avenue", Some(&only_rue), vec![]),
            ("chemin", None, vec![]),
        ];
        for (search_term, allowed, expected) in cases {
            let found: Vec<(String, usize)> =
                search_streets_by_name(search_term, &all_parsed_streets, allowed)
                    .into_iter()
                    .map(|r| (r.original_name, r.sources.len()))
                    .collect();
            let expected: Vec<(String, usize)> = expected
                .into_iter()
                .map(|(n, c)| (n.to_string(), c))
                .collect();
            assert_eq!(found, expected, "{search_term} {allowed:?}");
        }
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
