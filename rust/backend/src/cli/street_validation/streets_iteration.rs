use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Select};
use std::collections::HashSet;

use crate::cli::street_validation::actions::menu::{
    get_user_action, process_custom_street_edit_action,
};
use crate::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, CombinedStreetGroup,
};
use crate::cli::street_validation::helpers::{
    categorize_normalizeds, find_parsed_street, get_sources_for_normalized, starts_before,
    NormalizedCategories,
};
use crate::cli::street_validation::models::{
    display_menu_with_current_status, sort_by_specific, AllParsedStreetsByDataSource,
    AllStreetsByDataSource,
};
use crate::cli::street_validation::service::ValidationData;
use crate::cli::street_validation::utils::street_display::display_street;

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

        let parsed_street1 = find_parsed_street(normalized1, all_parsed_streets_by_data_source)
            .expect("A street to iterate is in at least one source");

        // Skip streets before start_at letter if specified (only when stop_at_all_streets is true)
        if let Some(start_letter) = start_at {
            if stop_at_all_streets
                && starts_before(
                    parsed_street1.specific_normalized.as_deref(),
                    &parsed_street1.normalized,
                    start_letter,
                )
            {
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
