use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::actions::menu::get_user_action;
use crate::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, CombinedStreetGroup,
};
use crate::cli::street_validation::helpers::{
    calculate_potential_matches, get_osm_alt_names, get_sources_for_normalized,
};
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllParsedStreetsByDataSource, AllStreetsByDataSource,
    STREET_VARIANT_MENU_ITEMS,
};
use crate::cli::street_validation::utils::display::{
    display_potential_matches, display_street_components,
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
    existing_combined_group: &mut CombinedStreetGroup,
    stop_at_all_streets: bool,
    exclude_empty_sources: bool,
) -> Result<()> {
    // Import the categorize function to recalculate iteration list
    use crate::cli::street_validation::helpers::categorize_normalizeds;

    // Track current iteration state
    let mut current_normalizeds_to_iterate: HashSet<String> = normalizeds_to_iterate.clone();
    let mut processed_streets: HashSet<String> = HashSet::new();
    let mut iteration_count = 0;

    loop {
        // Filter out already processed streets from current iteration list
        current_normalizeds_to_iterate = current_normalizeds_to_iterate
            .difference(&processed_streets)
            .cloned()
            .collect();

        // Sort current streets to iterate alphabetically
        let mut normalizeds_to_iterate_sorted: Vec<String> = current_normalizeds_to_iterate
            .iter()
            .map(|s| s.clone())
            .collect();
        normalizeds_to_iterate_sorted.sort();

        // If no more streets to process, break
        if normalizeds_to_iterate_sorted.is_empty() {
            println!("✅ All streets have been processed!");
            break;
        }

        let total_count = normalizeds_to_iterate_sorted.len();

        // Get the next street to process
        let normalized1 = &normalizeds_to_iterate_sorted[0];
        iteration_count += 1;

        // Mark this street as processed to prevent reprocessing
        processed_streets.insert(normalized1.clone());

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
        if sources.iter().any(|s| s == "AQ Geo Routes") {
            if let Some(aq_street) = all_streets_by_data_source.aq_geo_routes.get(normalized1) {
                if let Some(count) = aq_street.address_count {
                    address_count_info.push(format!("AQ:{}", count));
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
            total_count,
            parsed_street1.original.cyan(),
            parsed_street1.corrected.green(),
            normalized1.magenta().italic(),
            sources_abbrev_for_display,
            address_count_text.cyan(),
            if is_in_all_sources { " (All)" } else { "" }
        );

        // Display street components
        display_street_components(&parsed_street1);

        // Show alt_names if available for OpenStreetMap streets
        if let Some(osm_street) = all_streets_by_data_source.openstreetmap.get(normalized1) {
            let alt_names = &osm_street.alt_names;
            if !alt_names.is_empty() {
                println!("   OSM alt names: {}", alt_names.join(" / ").yellow());
            }
        }

        println!();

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
            for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
                println!("  {}", item);
            }

            let prompt_text = format!(
                "({} of {}) Action for \"{}\"{}? ",
                iteration_count,
                total_count,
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

            // Print menu before prompt
            for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
                println!("  {}", item);
            }

            let prompt_text = format!(
                "({} of {}) Action for \"{}\"{}? ",
                iteration_count,
                total_count,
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
            iteration_count, total_count,
        );
    }

    println!();
    println!("Street name analysis completed!");
    Ok(())
}
