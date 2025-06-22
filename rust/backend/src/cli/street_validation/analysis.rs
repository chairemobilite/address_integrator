use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::actions::menu::get_user_action;
use crate::cli::street_validation::export::csv_export::export_to_csv;
use crate::cli::street_validation::helpers::{
    calculate_global_similarity, calculate_number_similarity, calculate_specific_similarity,
    get_osm_alt_names, get_sources_for_normalized_street_name,
};
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllParsedStreetNamesByDataSource, AllStreetNamesByDataSource,
    STREET_VARIANT_MENU_ITEMS,
};
use crate::cli::street_validation::utils::display::display_street_components;

/// Analyze street names and display results with interactive prompts
pub async fn analyze_and_display_results(
    normalized_street_names_in_all_sources: &Vec<String>,
    normalized_street_names_missing_sources: &Vec<String>,
    all_normalized_street_names: &HashSet<String>,
    all_street_names_by_data_source: &AllStreetNamesByDataSource,
    all_parsed_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
    municipality_code: i32,
    stop_at_all_streets: bool,
    existing_combined_street_data: &crate::cli::street_validation::persistence::CombinedStreetData,
) -> Result<()> {
    println!("\n--- Street Name Similarity Analysis ---");

    let mut streets_to_process = Vec::new();

    // First, identify all streets that will be processed
    for normalized_street_name1 in all_normalized_street_names.iter() {
        // Skip streets that are already in the ignored list
        if existing_combined_street_data.is_ignored(normalized_street_name1) {
            println!(
                "   {} {} {}",
                "🚫".red(),
                "Ignored:".red().italic().dimmed(),
                normalized_street_name1.red().italic().dimmed()
            );
            continue;
        }

        // Skip streets that are already in the combined streets
        if existing_combined_street_data.has_street(normalized_street_name1) {
            println!(
                "   {} {} {}",
                "✓".green(),
                "Already saved in combined streets:"
                    .green()
                    .italic()
                    .dimmed(),
                normalized_street_name1.green().italic().dimmed()
            );
            // We might still want to process these streets
            // depending on the stop_at_all_streets flag
        }

        // Check if this street is present in all sources
        let sources = get_sources_for_normalized_street_name(
            &normalized_street_name1,
            &all_parsed_street_names_by_data_source,
        );
        let is_in_all_sources = sources.len() == all_parsed_street_names_by_data_source.len();

        // If not showing all, and street is in all sources, skip the prompt as it was automated.
        if !stop_at_all_streets && is_in_all_sources {
            continue;
        }

        // Count streets not in all sources
        if !is_in_all_sources {
            // If not showing all streets, only add streets not in all sources
            streets_to_process.push(normalized_street_name1.clone());
        } else if stop_at_all_streets {
            // If showing all streets, add streets in all sources too
            streets_to_process.push(normalized_street_name1.clone());
        }
    }

    // The total number of prompts is the number of streets we'll process
    println!("\n{}", "🔍 Starting street processing...".bold().blue());
    println!("Total streets to process: {}", streets_to_process.len());
    println!(
        "Streets missing from sources: {}",
        normalized_street_names_missing_sources.len()
    );
    println!(
        "Streets in all sources: {}",
        normalized_street_names_in_all_sources.len()
    );
    println!(
        "Total unique normalized streets: {}",
        all_normalized_street_names.len()
    );
    println!(
        "Show all streets: {}",
        if stop_at_all_streets { "Yes" } else { "No" }
    );

    // Choose which streets to process based on the stop_at_all_streets flag
    let streets_to_iterate = if stop_at_all_streets {
        // Process all unique streets when stop_at_all_streets is true, but exclude ignored ones
        // When stop_at_all_streets is true, we show all streets including those with existing validations
        all_normalized_street_names
            .iter()
            .filter(|street| !existing_combined_street_data.is_ignored(street))
            .collect::<Vec<_>>()
    } else {
        // Process only streets missing from at least one source, exclude ignored ones,
        // and exclude streets that already have validation actions (keep or replace)
        normalized_street_names_missing_sources
            .iter()
            .filter(|street| {
                !existing_combined_street_data.is_ignored(street)
                    && !existing_combined_street_data.has_validation_actions(street)
            })
            .collect::<Vec<_>>()
    };

    // Count streets with existing validations for display
    let streets_with_validations = if stop_at_all_streets {
        0 // We don't filter these out when showing all streets
    } else {
        normalized_street_names_missing_sources
            .iter()
            .filter(|street| existing_combined_street_data.has_validation_actions(street))
            .count()
    };

    // Sort the streets alphabetically for consistent display
    println!("Sorting streets alphabetically...");
    let mut sorted_streets: Vec<String> =
        streets_to_iterate.into_iter().map(|s| s.clone()).collect();
    sorted_streets.sort();

    // Display filtering statistics
    println!(
        "Streets with existing validations (filtered out): {}",
        streets_with_validations
    );

    // Loop through the selected streets
    for (idx, normalized_street_name1) in sorted_streets.iter().enumerate() {
        // Set the prompt counter
        let prompt_counter = idx + 1;

        // Get total count based on which set we're using
        let total_count = if stop_at_all_streets {
            // When showing all streets, use the count of streets we're actually iterating over
            sorted_streets.len()
        } else {
            // When not showing all streets, use the count of streets missing from sources
            // that haven't been ignored or validated yet
            sorted_streets.len()
        };

        // get the parsed street name object from the first matching data source
        let parsed_street1 = all_parsed_street_names_by_data_source
            .values()
            .find_map(|source_data| source_data.get(normalized_street_name1))
            .unwrap();

        println!(
            "\n\n\n\n=== Processing street {}/{}: '{}' ===",
            prompt_counter, total_count, parsed_street1.original
        );

        // Check if this street is present in all sources
        let sources = get_sources_for_normalized_street_name(
            &normalized_street_name1,
            &all_parsed_street_names_by_data_source,
        );
        let is_in_all_sources = sources.len() == all_parsed_street_names_by_data_source.len();

        // If not showing all, and street is in all sources, skip the prompt as it was automated.
        if !stop_at_all_streets && is_in_all_sources {
            continue;
        }

        // Skip similarity calculations for streets present in all sources
        if is_in_all_sources {
            // Just display the street without calculating similarities
            let sources_abbrev = sources.join(", ");
            println!(
                "{}",
                format!(
                    "\nStreet: '{}' [{}] (All Sources)",
                    normalized_street_name1, sources_abbrev
                )
                .green()
            );

            // Display street components
            display_street_components(&parsed_street1);

            // Show alt_names if available for OpenStreetMap streets
            if let Some(osm_street) = all_street_names_by_data_source
                .openstreetmap
                .get(normalized_street_name1)
            {
                let alt_names = &osm_street.alt_names;
                if !alt_names.is_empty() {
                    println!("   OSM alt names: {}", alt_names.join(" / ").yellow());
                }
            }

            println!(); // Add a newline for better spacing
            for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
                println!("  {}", item);
            }

            let prompt_text = format!(
                "({} of {}) Action for \"{}\" (in all sources)? ",
                prompt_counter, total_count, normalized_street_name1
            );

            let action_taken = get_user_action(
                &prompt_text,
                normalized_street_name1,
                &parsed_street1.normalized,
                &sources,
                municipality_code,
                existing_combined_street_data,
                all_street_names_by_data_source,
                all_parsed_street_names_by_data_source,
                all_normalized_street_names,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }

            continue; // Skip to the next street
        }

        // Find similar streets:
        let mut potential_matches = Vec::new();

        // Similarity calculation against ALL streets (including those already processed)
        for normalized_street_name2 in all_normalized_street_names.iter() {
            // Skip comparing the street with itself
            if normalized_street_name2 == normalized_street_name1 {
                continue;
            }

            // Get precomputed parsed street for street2
            let parsed_street2 = all_parsed_street_names_by_data_source
                .values()
                .find_map(|source_data| source_data.get(normalized_street_name2))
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
                normalized_street_name2,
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
            // Display street components first
            display_street_components(&parsed_street1);

            // Format the header
            let alt_names = get_osm_alt_names(
                normalized_street_name1,
                &all_street_names_by_data_source.openstreetmap,
            );
            let alt_names_text = if !alt_names.is_empty() {
                format!(" (OSM alt: {})", alt_names.join("|"))
                    .yellow()
                    .to_string()
            } else {
                String::new()
            };

            let header_text = format!(
                "\n--- Matches for '{}' [{}] {}---{}",
                normalized_street_name1,
                sources.join("/"),
                if is_in_all_sources {
                    "(All Sources) "
                } else {
                    ""
                },
                alt_names_text
            );

            // Use green for streets present in all sources
            if is_in_all_sources {
                println!("{}", header_text.green());
            } else {
                println!("{}", header_text);
            }

            for (
                idx,
                (
                    normalized_street_name2,
                    specific_similarity_percentage,
                    global_similarity_percentage,
                ),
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
                let match_alt_names = get_osm_alt_names(
                    &normalized_street_name2,
                    &all_street_names_by_data_source.openstreetmap,
                );
                let match_alt_names_text = if !match_alt_names.is_empty() {
                    format!(" (OSM alt: {})", match_alt_names.join("|"))
                        .yellow()
                        .to_string()
                } else {
                    String::new()
                };

                // Get sources for this matching street
                let match_sources = get_sources_for_normalized_street_name(
                    normalized_street_name2,
                    all_parsed_street_names_by_data_source,
                );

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
                        normalized_street_name2.blue().bold()
                    } else {
                        normalized_street_name2.blue().dimmed()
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
                prompt_counter,
                total_count,
                normalized_street_name1,
                if is_in_all_sources {
                    " (in all sources)"
                } else {
                    ""
                }
            );

            let action_taken = get_user_action(
                &prompt_text,
                &parsed_street1.original,
                &normalized_street_name1,
                &sources,
                municipality_code,
                &existing_combined_street_data,
                all_street_names_by_data_source,
                all_parsed_street_names_by_data_source,
                all_normalized_street_names,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }
        } else {
            if is_in_all_sources {
                println!(
                    "{}",
                    format!(
                        "\nStreet: '{}' [{}] (All Sources)",
                        normalized_street_name1,
                        sources.join("/")
                    )
                    .green()
                );
            } else {
                println!(
                    "\nStreet: '{}' [{}]",
                    normalized_street_name1,
                    sources.join("/")
                );
            }

            // Display street components
            display_street_components(&parsed_street1);

            let alt_names = get_osm_alt_names(
                normalized_street_name1,
                &all_street_names_by_data_source.openstreetmap,
            );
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
                prompt_counter,
                total_count,
                normalized_street_name1,
                if is_in_all_sources {
                    " (in all sources) "
                } else {
                    " "
                }
            );

            let action_taken = get_user_action(
                &prompt_text,
                &parsed_street1.original,
                &normalized_street_name1,
                &sources,
                municipality_code,
                &existing_combined_street_data,
                all_street_names_by_data_source,
                all_parsed_street_names_by_data_source,
                all_normalized_street_names,
            )
            .await?;

            if !action_taken {
                println!("Exiting...");
                return Ok(());
            }
        }

        // Debug: Print progress after each street
        println!(
            "Progress: {} of {} streets processed{}",
            prompt_counter,
            total_count,
            if stop_at_all_streets {
                " (showing all streets)"
            } else {
                " (showing only streets missing from sources)"
            }
        );
    }

    if let Err(e) = export_to_csv(&all_parsed_street_names_by_data_source, municipality_code) {
        println!(
            "   {} Error exporting CSV files: {}",
            "❌".red(),
            e.to_string().red()
        );
    }
    Ok(())
}
