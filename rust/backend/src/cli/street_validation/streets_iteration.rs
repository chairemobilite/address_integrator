use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Select};
use shared::types::parsed_street::ParsedStreet;
use std::collections::HashSet;

use crate::cli::street_validation::actions::menu::{
    get_user_action, process_custom_street_edit_action,
};
use crate::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, CombinedStreetGroup,
};
use crate::cli::street_validation::helpers::{
    calculate_potential_matches, categorize_normalizeds, find_parsed_street_with_priority,
    get_osm_alt_names, get_sources_for_normalized, NormalizedCategories,
};
use crate::cli::street_validation::models::{
    display_menu_with_current_status, get_abbreviation_from_normal, sort_by_specific,
    AllParsedStreetsByDataSource, AllStreetsByDataSource,
};
use crate::cli::street_validation::service::ValidationData;
use crate::cli::street_validation::utils::display::{
    address_counts_text, display_potential_matches, display_search_links, display_street_components,
};

/// How the street validator iterates over the streets
pub struct IterationOptions {
    /// Show all the streets, including the ignored and validated ones (otherwise only the streets to
    /// validate)
    pub stop_at_all_streets: bool,
    /// With `stop_at_all_streets`, skip the streets whose specific part starts before this letter
    pub start_at: Option<char>,
}

/// Analyze street names and display results with interactive prompts
pub async fn iterate_for_validation(
    categories: &NormalizedCategories,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    municipality_code: i32,
    municipality_name: &str,
    existing_combined_group: &mut CombinedStreetGroup,
    options: &IterationOptions,
) -> Result<()> {
    let NormalizedCategories {
        to_iterate: normalizeds_to_iterate,
        to_match_with: normalizeds_to_match_with,
        with_all_sources: normalizeds_with_all_sources,
        ..
    } = categories;
    let IterationOptions {
        stop_at_all_streets,
        start_at,
    } = *options;
    // All the normalized names of the sources
    let all_normalizeds = &all_parsed_streets_by_data_source
        .values()
        .flat_map(|streets| streets.keys().cloned())
        .collect::<HashSet<String>>();

    // Track current iteration state
    let mut current_normalizeds_to_iterate: HashSet<String> = normalizeds_to_iterate.clone();
    let mut processed_streets: HashSet<String> = HashSet::new();
    let mut iteration_count = 0;

    // Capture the original total count at the beginning
    let original_total_count = normalizeds_to_iterate.len();

    loop {
        // Filter out already processed streets from current iteration list
        current_normalizeds_to_iterate = current_normalizeds_to_iterate
            .difference(&processed_streets)
            .cloned()
            .collect();

        // Sort current streets to iterate by specific part (e.g., "Alfred" for both "Chemin Alfred" and "Rue Alfred")
        let current_streets_vec: Vec<String> =
            current_normalizeds_to_iterate.iter().cloned().collect();
        let normalizeds_to_iterate_sorted =
            sort_by_specific(&current_streets_vec, all_parsed_streets_by_data_source);

        // If no more streets to process, ask if user wants to edit a custom street
        let Some(normalized1) = normalizeds_to_iterate_sorted.first() else {
            println!("✅ All streets have been processed!");
            println!();
            match edit_custom_street_if_asked(
                municipality_code,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
                existing_combined_group,
            )
            .await?
            {
                CustomStreetEdit::Edited => {
                    // Refresh the data and check if there are new streets to process
                    current_normalizeds_to_iterate = refresh_streets_to_iterate(
                        municipality_code,
                        all_normalizeds,
                        all_parsed_streets_by_data_source,
                        existing_combined_group,
                        stop_at_all_streets,
                    )
                    .await;
                    continue;
                }
                CustomStreetEdit::Failed => return Ok(()),
                CustomStreetEdit::Quit => break,
            }
        };
        iteration_count += 1;

        // Mark this street as processed to prevent reprocessing
        processed_streets.insert(normalized1.clone());

        // A normalized street to iterate comes from the sources, but not always from a source of
        // the priority order
        let parsed_street1 =
            find_parsed_street_with_priority(normalized1, all_parsed_streets_by_data_source)
                .or_else(|| {
                    all_parsed_streets_by_data_source
                        .values()
                        .find_map(|source_data| source_data.get(normalized1))
                })
                .expect("A street to iterate is in at least one source");

        // Skip streets before start_at letter if specified (only when stop_at_all_streets is true)
        if let Some(start_letter) = start_at {
            if stop_at_all_streets && starts_before(parsed_street1, start_letter) {
                continue;
            }
        }

        let is_in_all_sources = normalizeds_with_all_sources.contains(normalized1);
        let sources = get_sources_for_normalized(normalized1, all_parsed_streets_by_data_source);

        println!(
            "\n\n\n\n=== Street {}/{}: {} ===",
            iteration_count,
            original_total_count,
            parsed_street1.original.cyan()
        );
        let data = ValidationData {
            municipality_code,
            existing_data: existing_combined_group,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
        };
        display_street(
            parsed_street1,
            &sources,
            is_in_all_sources,
            &data,
            municipality_name,
            stop_at_all_streets,
            normalizeds_to_match_with,
        );

        // Check if we should show the "don't change current status" option
        let has_existing_data = existing_combined_group.has_combined(normalized1)
            || existing_combined_group.is_ignored(normalized1)
            || existing_combined_group.is_errored(normalized1)
            || existing_combined_group.has_missing_discriminator(normalized1);

        display_menu_with_current_status(normalized1, existing_combined_group, has_existing_data);

        let prompt_text = format!(
            "({} of {}) Action for \"{}\"{}? ",
            iteration_count,
            original_total_count,
            normalized1,
            if is_in_all_sources {
                " (in all sources)"
            } else {
                ""
            }
        );

        let action_taken = get_user_action(
            &prompt_text,
            &parsed_street1.original,
            normalized1,
            &sources,
            &data,
            normalizeds_to_match_with,
        )
        .await?;

        if !action_taken {
            println!("Exiting...");
            return Ok(());
        }

        current_normalizeds_to_iterate = refresh_streets_to_iterate(
            municipality_code,
            all_normalizeds,
            all_parsed_streets_by_data_source,
            existing_combined_group,
            stop_at_all_streets,
        )
        .await;

        // Debug: Print progress after each street
        println!(
            "Progress: {} of {} streets processed",
            iteration_count, original_total_count,
        );
    }

    println!();
    println!("Street name analysis completed!");
    Ok(())
}

/// Whether the street sorts before `start_letter`: the first letter of its specific part, or of its
/// normalized name when it has no specific part
fn starts_before(parsed_street: &ParsedStreet, start_letter: char) -> bool {
    let name = parsed_street
        .specific_normalized
        .as_deref()
        .unwrap_or(&parsed_street.normalized);
    name.chars().next().unwrap_or('z') < start_letter
}

/// Outcome of the prompt shown once all the streets are processed
enum CustomStreetEdit {
    /// A custom street was edited: the streets to iterate may have changed
    Edited,
    /// The edit failed: the validation stops
    Failed,
    /// The user quit
    Quit,
}

/// Ask whether to edit a custom street, and edit it
async fn edit_custom_street_if_asked(
    municipality_code: i32,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    normalizeds_to_match_with: &HashSet<String>,
    existing_combined_group: &mut CombinedStreetGroup,
) -> Result<CustomStreetEdit> {
    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("No matching issues found. What would you like to do?")
        .items(["Edit a custom street", "Quit"])
        .default(0)
        .interact()?;
    if selection != 0 {
        println!("Exiting...");
        return Ok(CustomStreetEdit::Quit);
    }
    match process_custom_street_edit_action(
        municipality_code,
        all_streets_by_data_source,
        all_parsed_streets_by_data_source,
        normalizeds_to_match_with,
        existing_combined_group,
    )
    .await
    {
        Ok(_) => Ok(CustomStreetEdit::Edited),
        Err(e) => {
            eprintln!("  {} Error editing custom street: {}", "❌".red(), e);
            println!("Exiting...");
            Ok(CustomStreetEdit::Failed)
        }
    }
}

/// Print a street to validate: its names, sources, status, components, search links, OSM
/// alternative names and potential matches
///
/// * `parsed_street` - Parsed street of the priority source
/// * `sources` - Sources having the street
/// * `is_in_all_sources` - The street is in all the required sources
/// * `data` - Municipality, combined streets and streets of the sources
/// * `municipality_name` - Name of the municipality, for the search links
/// * `show_status` - Print the current validation status of the street
/// * `normalizeds_to_match_with` - Streets the potential matches are searched in
fn display_street(
    parsed_street: &ParsedStreet,
    sources: &[String],
    is_in_all_sources: bool,
    data: &ValidationData,
    municipality_name: &str,
    show_status: bool,
    normalizeds_to_match_with: &HashSet<String>,
) {
    let normalized = &parsed_street.normalized;
    let all_streets_by_data_source = data.all_streets_by_data_source;
    let all_parsed_streets_by_data_source = data.all_parsed_streets_by_data_source;

    let sources_abbrev_for_display = sources
        .iter()
        .map(|source| get_abbreviation_from_normal(source.as_str()).unwrap())
        .collect::<Vec<_>>()
        .join("|");
    println!(
        "  Corrected: {}\n  Normalized: {}\n  Sources: {}{}{}",
        parsed_street.corrected.green(),
        normalized.magenta().italic(),
        sources_abbrev_for_display,
        address_counts_text(normalized, sources, all_streets_by_data_source).cyan(),
        if is_in_all_sources { " (All)" } else { "" }
    );

    if show_status {
        let status_parts = data.existing_data.status_labels(normalized);
        if !status_parts.is_empty() {
            println!("  Current status: {}", status_parts.join(", ").green());
        }
    }

    display_street_components(parsed_street);

    // Coordinates of the RQA street, if any
    let rqa_coordinates = all_streets_by_data_source
        .rqa
        .get(normalized)
        .and_then(|rqa_street| rqa_street.latitude.zip(rqa_street.longitude));
    display_search_links(&parsed_street.original, municipality_name, rqa_coordinates);

    // Show alt_names if available for OpenStreetMap streets
    if let Some(osm_street) = all_streets_by_data_source.openstreetmap.get(normalized) {
        let alt_names = &osm_street.alt_names;
        if !alt_names.is_empty() {
            println!("   OSM alt names: {}", alt_names.join(" / ").yellow());
        }
    }

    let potential_matches = calculate_potential_matches(
        normalized,
        normalizeds_to_match_with,
        all_parsed_streets_by_data_source,
    );
    if potential_matches.is_empty() {
        let alt_names = get_osm_alt_names(normalized, &all_streets_by_data_source.openstreetmap);
        if !alt_names.is_empty() {
            println!("   Alternative names: {}", alt_names.join(", ").yellow());
        }
        println!("  -> No potential matches found");
        return;
    }
    // Use green for streets present in all sources
    let header_text = "\n--- Potential matches ---";
    if is_in_all_sources {
        println!("{}", header_text.green());
    } else {
        println!("{}", header_text);
    }
    display_potential_matches(
        &potential_matches,
        all_parsed_streets_by_data_source,
        all_streets_by_data_source,
    );
    println!(); // Add a newline for better spacing
}

/// Reload the combined streets of the municipality after an action (it can create combined streets
/// for other names, ex: the matching street of a replacement), and return the streets left to iterate.
/// On a reload error, the current combined streets are kept.
async fn refresh_streets_to_iterate(
    municipality_code: i32,
    all_normalizeds: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    existing_combined_group: &mut CombinedStreetGroup,
    stop_at_all_streets: bool,
) -> HashSet<String> {
    println!("  {} Refreshing street data...", "🔄".yellow());
    match get_combined_group_for_municipality(municipality_code).await {
        Ok(refreshed_data) => {
            *existing_combined_group = refreshed_data;
            println!("  {} Street data refreshed successfully", "✅".green());
        }
        Err(e) => {
            println!(
                "  {} Warning: Failed to refresh street data: {}",
                "⚠️".yellow(),
                e
            );
            println!("  Continuing with existing data...");
        }
    }
    categorize_normalizeds(
        all_normalizeds,
        all_parsed_streets_by_data_source,
        existing_combined_group,
        stop_at_all_streets,
    )
    .to_iterate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_starts_before() {
        // (specific part, normalized name, start letter, expected)
        let cases = [
            (Some("alfred"), "rue alfred", 'b', true),
            (Some("bernard"), "rue bernard", 'b', false),
            (None, "chemin", 'd', true),
            (None, "rue", 'd', false),
            // No letter: sorted at the end
            (None, "", 'y', false),
        ];
        for (specific, normalized, start_letter, expected) in cases {
            let parsed_street = ParsedStreet {
                specific_normalized: specific.map(str::to_string),
                normalized: normalized.to_string(),
                ..Default::default()
            };
            assert_eq!(
                starts_before(&parsed_street, start_letter),
                expected,
                "{specific:?} {normalized} {start_letter}"
            );
        }
    }
}
