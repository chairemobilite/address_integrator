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
    calculate_potential_matches, get_osm_alt_names, get_sources_for_normalized,
};
use crate::cli::street_validation::models::{
    display_menu_with_current_status, get_abbreviation_from_normal, sort_by_specific,
    AllParsedStreetsByDataSource, AllStreetsByDataSource,
};
use crate::cli::street_validation::utils::display::{
    display_potential_matches, display_search_links, display_street_components,
};

/// Analyze street names and display results with interactive prompts
pub async fn iterate_for_validation(
    _normalizeds_to_ignore: &HashSet<String>,
    normalizeds_to_iterate: &HashSet<String>,
    normalizeds_to_match_with: &HashSet<String>,
    normalizeds_with_all_sources: &HashSet<String>,
    normalizeds_with_missing_sources: &HashSet<String>,
    normalizeds_with_existing_combined: &HashSet<String>,
    all_normalizeds: &HashSet<String>,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    municipality_code: i32,
    municipality_name: &str,
    existing_combined_group: &mut CombinedStreetGroup,
    stop_at_all_streets: bool,
    exclude_empty_sources: bool,
    start_at: Option<char>,
) -> Result<()> {
    // Import the categorize function to recalculate iteration list
    use crate::cli::street_validation::helpers::categorize_normalizeds;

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
        if normalizeds_to_iterate_sorted.is_empty() {
            println!("✅ All streets have been processed!");
            println!();

            let theme = ColorfulTheme::default();
            let selection = Select::with_theme(&theme)
                .with_prompt("No matching issues found. What would you like to do?")
                .items(&["Edit a custom street", "Quit"])
                .default(0)
                .interact()?;

            if selection == 0 {
                // User chose to edit a custom street
                match process_custom_street_edit_action(
                    municipality_code,
                    all_streets_by_data_source,
                    all_parsed_streets_by_data_source,
                    normalizeds_to_match_with,
                    existing_combined_group,
                )
                .await
                {
                    Ok(_) => {
                        // After editing, refresh the data and recalculate iteration list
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

                        // Recalculate normalizeds_to_iterate after refresh
                        let (_, new_normalizeds_to_iterate, _, _, _, _) = categorize_normalizeds(
                            all_normalizeds,
                            all_parsed_streets_by_data_source,
                            existing_combined_group,
                            stop_at_all_streets,
                            exclude_empty_sources,
                        );
                        current_normalizeds_to_iterate = new_normalizeds_to_iterate;
                        // Continue the loop to check if there are new streets to process
                        continue;
                    }
                    Err(e) => {
                        eprintln!("  {} Error editing custom street: {}", "❌".red(), e);
                        println!("Exiting...");
                        return Ok(());
                    }
                }
            } else {
                // User chose to quit
                println!("Exiting...");
                break;
            }
        }

        // Get the next street to process
        let normalized1 = &normalizeds_to_iterate_sorted[0];
        iteration_count += 1;

        // Mark this street as processed to prevent reprocessing
        processed_streets.insert(normalized1.clone());

        // Skip streets before start_at letter if specified (only when stop_at_all_streets is true)
        if let Some(start_letter) = start_at {
            if stop_at_all_streets {
                // Get the specific part of the street name to check
                let parsed_street = all_parsed_streets_by_data_source
                    .values()
                    .find_map(|source_data| source_data.get(normalized1));

                if let Some(street) = parsed_street {
                    if let Some(specific_normalized) = &street.specific_normalized {
                        let first_char = specific_normalized.chars().next().unwrap_or('z');
                        if first_char < start_letter {
                            continue; // Skip this street
                        }
                    } else {
                        // Fallback to normalized name if no specific part found
                        let first_char = normalized1.chars().next().unwrap_or('z');
                        if first_char < start_letter {
                            continue; // Skip this street
                        }
                    }
                } else {
                    // Fallback to normalized name if no parsed data found
                    let first_char = normalized1.chars().next().unwrap_or('z');
                    if first_char < start_letter {
                        continue; // Skip this street
                    }
                }
            }
        }

        let is_in_all_sources = normalizeds_with_all_sources.contains(normalized1);
        let _is_missing_from_sources = normalizeds_with_missing_sources.contains(normalized1);
        let _is_in_existing_combined = normalizeds_with_existing_combined.contains(normalized1);

        // get the parsed street name object from the first matching data source using priority order
        use crate::cli::street_validation::helpers::find_original_name_with_priority;

        let prioritized_original_name =
            find_original_name_with_priority(normalized1, all_parsed_streets_by_data_source);

        // Get the parsed street object from the prioritized source or fallback to first available
        let parsed_street1 = if let Some(priority_name) = &prioritized_original_name {
            // Find the source that has this prioritized name
            all_parsed_streets_by_data_source
                .values()
                .find_map(|source_data| {
                    source_data
                        .get(normalized1)
                        .filter(|parsed| &parsed.original == priority_name)
                })
                .or_else(|| {
                    // Fallback to first available if something goes wrong
                    all_parsed_streets_by_data_source
                        .values()
                        .find_map(|source_data| source_data.get(normalized1))
                })
                .unwrap()
        } else {
            // Fallback to first available
            all_parsed_streets_by_data_source
                .values()
                .find_map(|source_data| source_data.get(normalized1))
                .unwrap()
        };

        // Check if this street is present in all sources
        let sources = get_sources_for_normalized(&normalized1, &all_parsed_streets_by_data_source);

        let sources_abbrev_for_display = sources
            .iter()
            .map(|source| get_abbreviation_from_normal(&source.as_str()).unwrap())
            .collect::<Vec<_>>()
            .join("|");

        // Get address counts for current street if available
        let mut address_count_info = Vec::new();

        // Check AQ address count
        if sources.iter().any(|s| s == "RQA") {
            if let Some(rqa_street) = all_streets_by_data_source.rqa.get(normalized1) {
                if let Some(count) = rqa_street.address_count {
                    address_count_info.push(format!("RQA:{}", count));
                }
            }
        }

        // Check DGEQ address count
        if sources.iter().any(|s| s == "DGEQ") {
            if let Some(dgeq_street) = all_streets_by_data_source.dgeq.get(normalized1) {
                if let Some(count) = dgeq_street.address_count {
                    address_count_info.push(format!("DGEQ:{}", count));
                }
            }
        }

        let address_count_text = if !address_count_info.is_empty() {
            format!(" [{}]", address_count_info.join(","))
        } else {
            String::new()
        };

        println!(
            "\n\n\n\n=== Street {}/{}: {} ===\n  Corrected: {}\n  Normalized: {}\n  Sources: {}{}{}",
            iteration_count,
            original_total_count,
            parsed_street1.original.cyan(),
            parsed_street1.corrected.green(),
            normalized1.magenta().italic(),
            sources_abbrev_for_display,
            address_count_text.cyan(),
            if is_in_all_sources { " (All)" } else { "" }
        );

        // Show current validation status if stop_at_all_streets is enabled
        if stop_at_all_streets {
            let mut status_parts = Vec::new();

            // Check for combined street
            if existing_combined_group.has_combined(normalized1) {
                status_parts.push("Combined".to_string());
            }

            // Check for validation actions
            if let Some(validations) =
                existing_combined_group.get_validations_simplified_for_old_normalized(normalized1)
            {
                for validation in validations {
                    let validation_type = match validation.action.as_str() {
                        "keep" => "Keep".to_string(),
                        "replace" => {
                            if let Some(new_normalized) = &validation.new_normalized {
                                format!("Replace (replaced by {})", new_normalized)
                            } else {
                                "Replace".to_string()
                            }
                        }
                        "add_alternate" => {
                            if let Some(new_normalized) = &validation.new_normalized {
                                format!("Add Alternate (added as alternate to {})", new_normalized)
                            } else {
                                "Add Alternate".to_string()
                            }
                        }
                        "edit" => {
                            if let Some(new_normalized) = &validation.new_normalized {
                                // Try to get the corrected name from the combined street data
                                let corrected_name = existing_combined_group
                                    .get_combined_street(new_normalized)
                                    .and_then(|street| street.corrected.as_ref())
                                    .unwrap_or(new_normalized);

                                format!("Edit (corrected to '{}')", corrected_name)
                            } else {
                                "Edit".to_string()
                            }
                        }
                        "future" => "Future".to_string(),
                        "validate_later" => "Validate Later".to_string(),
                        _ => validation.action.clone(),
                    };
                    status_parts.push(validation_type);
                }
            }

            // Check for ignored status
            if existing_combined_group.is_ignored(normalized1) {
                let ignore_reason = existing_combined_group
                    .get_combined_street(normalized1)
                    .and_then(|street| street.ignored_reason.as_ref())
                    .map(|s| s.as_str())
                    .unwrap_or("No reason");

                let ignore_type =
                    if ignore_reason.contains("Street touches boundary but not in municipality") {
                        "Ignored (Boundary)"
                    } else {
                        "Ignored (Municipality)" // Municipality-specific ignore
                    };
                status_parts.push(ignore_type.to_string());
            }

            // Check for errored status
            if existing_combined_group.is_errored(normalized1) {
                status_parts.push("Errored".to_string());
            }

            // Check for missing discriminator
            if existing_combined_group.has_missing_discriminator(normalized1) {
                status_parts.push("Missing Discriminator".to_string());
            }

            // Display current status if any exists
            if !status_parts.is_empty() {
                println!("  Current status: {}", status_parts.join(", ").green());
            }
        }

        // Display street components
        display_street_components(&parsed_street1);

        // Get coordinates from AQ data if available
        let rqa_coordinates =
            all_streets_by_data_source
                .rqa
                .get(normalized1)
                .and_then(
                    |rqa_street| match (rqa_street.latitude, rqa_street.longitude) {
                        (Some(lat), Some(lon)) => Some((lat, lon)),
                        _ => None,
                    },
                );

        // Display search links for the current street
        display_search_links(&parsed_street1.original, municipality_name, rqa_coordinates);

        // Show alt_names if available for OpenStreetMap streets
        if let Some(osm_street) = all_streets_by_data_source.openstreetmap.get(normalized1) {
            let alt_names = &osm_street.alt_names;
            if !alt_names.is_empty() {
                println!("   OSM alt names: {}", alt_names.join(" / ").yellow());
            }
        }

        // Find similar streets using the helper function
        let potential_matches = calculate_potential_matches(
            normalized1,
            normalizeds_to_match_with,
            all_parsed_streets_by_data_source,
        );

        // Display matches for this street
        if !potential_matches.is_empty() {
            let header_text = format!("\n--- Potential matches ---");

            // Use green for streets present in all sources
            if is_in_all_sources {
                println!("{}", header_text.green());
            } else {
                println!("{}", header_text);
            }

            // Display matches using the helper function
            display_potential_matches(
                &potential_matches,
                all_parsed_streets_by_data_source,
                all_streets_by_data_source,
            );

            println!(); // Add a newline for better spacing

            // Check if we should show the "don't change current status" option
            let has_existing_data = existing_combined_group.has_combined(normalized1)
                || existing_combined_group.is_ignored(normalized1)
                || existing_combined_group.is_errored(normalized1)
                || existing_combined_group.has_missing_discriminator(normalized1);

            display_menu_with_current_status(
                normalized1,
                existing_combined_group,
                has_existing_data,
            );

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
                &normalized1,
                &sources,
                municipality_code,
                &existing_combined_group,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }

            // Refresh the combined street data after successful action
            // This ensures that any new combined streets created during the action
            // (e.g., for matching streets in replace/add alternate actions) are
            // reflected in subsequent iterations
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

            // Recalculate normalizeds_to_iterate after refresh
            let (_, new_normalizeds_to_iterate, _, _, _, _) = categorize_normalizeds(
                all_normalizeds,
                all_parsed_streets_by_data_source,
                &existing_combined_group,
                stop_at_all_streets,
                exclude_empty_sources,
            );
            current_normalizeds_to_iterate = new_normalizeds_to_iterate;
        } else {
            let alt_names =
                get_osm_alt_names(normalized1, &all_streets_by_data_source.openstreetmap);
            if !alt_names.is_empty() {
                println!("   Alternative names: {}", alt_names.join(", ").yellow());
            }

            println!("  -> No potential matches found");

            // Check if we should show the "don't change current status" option
            let has_existing_data = existing_combined_group.has_combined(normalized1)
                || existing_combined_group.is_ignored(normalized1)
                || existing_combined_group.is_errored(normalized1)
                || existing_combined_group.has_missing_discriminator(normalized1);

            display_menu_with_current_status(
                normalized1,
                existing_combined_group,
                has_existing_data,
            );

            let prompt_text = format!(
                "({} of {}) Action for \"{}\"{}? ",
                iteration_count,
                original_total_count,
                normalized1,
                if is_in_all_sources {
                    " (in all sources) "
                } else {
                    " "
                }
            );

            let action_taken = get_user_action(
                &prompt_text,
                &parsed_street1.original,
                &normalized1,
                &sources,
                municipality_code,
                &existing_combined_group,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                normalizeds_to_match_with,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }

            // Refresh the combined street data after successful action
            // This ensures that any new combined streets created during the action
            // (e.g., for matching streets in replace/add alternate actions) are
            // reflected in subsequent iterations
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

            // Recalculate normalizeds_to_iterate after refresh
            let (_, new_normalizeds_to_iterate, _, _, _, _) = categorize_normalizeds(
                all_normalizeds,
                all_parsed_streets_by_data_source,
                &existing_combined_group,
                stop_at_all_streets,
                exclude_empty_sources,
            );
            current_normalizeds_to_iterate = new_normalizeds_to_iterate;
        }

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
