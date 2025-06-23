use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::actions::menu::get_user_action;
use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::{
    calculate_global_similarity, calculate_number_similarity, calculate_specific_similarity,
    get_osm_alt_names, get_sources_for_normalized,
};
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllParsedStreetsByDataSource, AllStreetsByDataSource,
    STREET_VARIANT_MENU_ITEMS,
};
use crate::cli::street_validation::utils::display::display_street_components;

/// Analyze street names and display results with interactive prompts
pub async fn iterate_for_validation(
    _normalizeds_of_ignored_streets: &HashSet<String>,
    normalizeds_of_streets_to_iterate: &HashSet<String>,
    normalizeds_of_streets_to_match_with: &HashSet<String>,
    normalizeds_of_streets_with_all_sources: &HashSet<String>,
    normalizeds_of_streets_with_missing_sources: &HashSet<String>,
    normalizeds_of_streets_with_existing_combined: &HashSet<String>,
    all_normalizeds: &HashSet<String>,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    municipality_code: i32,
    existing_combined_street_data: &CombinedStreetGroup,
) -> Result<()> {
    // sort normalizeds_of_streets_to_iterate alphabetically
    let mut normalizeds_of_streets_to_iterate_sorted: Vec<String> =
        normalizeds_of_streets_to_iterate
            .iter()
            .map(|s| s.clone())
            .collect();
    normalizeds_of_streets_to_iterate_sorted.sort();

    let total_count = normalizeds_of_streets_to_iterate_sorted.len();

    // Loop through the selected streets
    for (idx, normalized1) in normalizeds_of_streets_to_iterate_sorted.iter().enumerate() {
        let is_in_all_sources = normalizeds_of_streets_with_all_sources.contains(normalized1);
        let _is_missing_from_sources =
            normalizeds_of_streets_with_missing_sources.contains(normalized1);
        let _is_in_existing_combined =
            normalizeds_of_streets_with_existing_combined.contains(normalized1);

        // get the parsed street name object from the first matching data source
        let parsed_street1 = all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| source_data.get(normalized1))
            .unwrap();

        // Check if this street is present in all sources
        let sources = get_sources_for_normalized(&normalized1, &all_parsed_streets_by_data_source);

        let sources_abbrev_for_display = sources
            .iter()
            .map(|source| get_abbreviation_from_normal(&source.as_str()).unwrap())
            .collect::<Vec<_>>()
            .join("|");

        println!(
            "\n\n\n\n=== Street {}/{}: {} ===\n  Corrected: {}\n  Normalized: {}\n  Sources: {} {}",
            idx + 1,
            total_count,
            parsed_street1.original.cyan(),
            parsed_street1.corrected.green(),
            normalized1.magenta().italic(),
            sources_abbrev_for_display,
            if is_in_all_sources { "(All)" } else { "" }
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

        // Find similar streets:
        let mut potential_matches = Vec::new();

        // Similarity calculation against ALL streets (including those already processed)
        for normalized2 in normalizeds_of_streets_to_match_with.iter() {
            // Skip comparing the street with itself
            if normalized2 == normalized1 {
                continue;
            }

            // Get precomputed parsed street for street2
            let parsed_street2 = all_parsed_streets_by_data_source
                .values()
                .find_map(|source_data| source_data.get(normalized2))
                .unwrap();

            // If both streets have numbers, they must match exactly to be considered
            let specific_similarity_percentage =
                if parsed_street1.number.is_some() && parsed_street2.number.is_some() {
                    calculate_number_similarity(&parsed_street1, &parsed_street2)
                } else {
                    calculate_specific_similarity(&parsed_street1, &parsed_street2)
                };

            let global_similarity_percentage =
                calculate_global_similarity(parsed_street1, parsed_street2);

            // Early optimization: if core similarity is below threshold, skip global calculation
            if specific_similarity_percentage < 25 || global_similarity_percentage < 25 {
                continue;
            }

            // Add to potential matches
            potential_matches.push((
                normalized2,
                specific_similarity_percentage,
                global_similarity_percentage,
            ));

            // Keep all matches with >=50% specific similarity, otherwise limit to 10 for display
            if specific_similarity_percentage < 50 && potential_matches.len() >= 10 {
                break;
            }
        }

        // Sort matches by decreasing core similarity
        potential_matches
            .sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // Display matches for this street
        if !potential_matches.is_empty() {
            let header_text = format!("\n--- Potential matches ---");

            // Use green for streets present in all sources
            if is_in_all_sources {
                println!("{}", header_text.green());
            } else {
                println!("{}", header_text);
            }

            for (
                idx,
                (normalized2, specific_similarity_percentage, global_similarity_percentage),
            ) in potential_matches.iter().enumerate()
            {
                // Use dimmed style for matches with core similarity less than 50%
                let is_strong_match =
                    *specific_similarity_percentage >= 50 || *global_similarity_percentage >= 50;

                // Stop showing matches if more than 10 and we are pass the better than 50% ones
                if idx >= 10 && !is_strong_match {
                    break;
                }

                // Get alt names for this match if available
                let match_alt_names =
                    get_osm_alt_names(&normalized2, &all_streets_by_data_source.openstreetmap);
                let match_alt_names_text = if !match_alt_names.is_empty() {
                    format!(" (OSM alt: {})", match_alt_names.join("|"))
                        .yellow()
                        .to_string()
                } else {
                    String::new()
                };

                // Get sources for this matching street
                let match_sources =
                    get_sources_for_normalized(normalized2, all_parsed_streets_by_data_source);

                // Abbreviate source names for display
                let abbreviated_sources: Vec<String> = match_sources
                    .iter()
                    .map(|source| {
                        get_abbreviation_from_normal(source.as_str())
                            .unwrap_or(source.as_str())
                            .to_string()
                    })
                    .collect();

                // Format the line differently based on match strength
                let match_line = format!(
                    " {}. {} (Core {}, Global {}) [{}]{}",
                    idx + 1,
                    if is_strong_match {
                        normalized2.blue().bold()
                    } else {
                        normalized2.blue().dimmed()
                    },
                    if is_strong_match {
                        format!("{}%", specific_similarity_percentage)
                            .green()
                            .bold()
                    } else {
                        format!("{}%", specific_similarity_percentage)
                            .green()
                            .dimmed()
                    },
                    if is_strong_match {
                        format!("{}%", global_similarity_percentage).yellow().bold()
                    } else {
                        format!("{}%", global_similarity_percentage)
                            .yellow()
                            .dimmed()
                    },
                    abbreviated_sources.join("/"),
                    match_alt_names_text
                );

                println!("{}", match_line);

                // Display components for match candidates
                if is_strong_match {
                    // We no longer display components for matches
                }
            }

            println!(); // Add a newline for better spacing
            for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
                println!("  {}", item);
            }

            let prompt_text = format!(
                "({} of {}) Action for \"{}\"{}? ",
                idx + 1,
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
                &existing_combined_street_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                all_normalizeds,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }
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
                idx + 1,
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
                &existing_combined_street_data,
                all_streets_by_data_source,
                all_parsed_streets_by_data_source,
                all_normalizeds,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }
        }

        // Debug: Print progress after each street
        println!("Progress: {} of {} streets processed", idx + 1, total_count,);
    }

    println!();
    println!("Street name analysis completed!");
    Ok(())
}
