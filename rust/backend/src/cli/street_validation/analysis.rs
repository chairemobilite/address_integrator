use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Select};
use std::collections::{HashMap, HashSet};
use strsim;

use crate::cli::street_validation::export::csv_export::export_to_csv;
use crate::cli::street_validation::models::{AllStreetNames, STREET_VARIANT_MENU_ITEMS};
use crate::cli::street_validation::persistence::{
    save_ignored_street, save_street_validation, MunicipalityStreetData,
};
use crate::cli::street_validation::street_processing::process_perfect_matches;
use crate::cli::street_validation::utils::normalization::normalize_street_name;
use crate::cli::street_validation::utils::osm_helpers::find_osm_alt_names;
use crate::utils::street_name_comparison::{
    extract_street_components, ParsedStreetName, StreetNameComparer,
};
use shared::types::combined_street_validations::CombinedStreetValidationType;

/// Display street components with colored separators
fn display_street_components(street_name: &str) {
    // Extract components
    let (_normalized, generic, specific, determinant, orientation, number, number_suffix) =
        extract_street_components(street_name);

    // Generic (street type)
    if let Some(gen) = &generic {
        print!("{}", gen.cyan());
    } else {
        print!("{}", "gen".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Determinant
    if let Some(det) = &determinant {
        print!("{}", det.magenta());
    } else {
        print!("{}", "det".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Specific (main part)
    if let Some(spec) = &specific {
        print!("{}", spec.green());
    } else {
        print!("{}", "spec".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number
    if let Some(num) = &number {
        print!("{}", num.to_string().yellow());
    } else {
        print!("{}", "#".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number suffix
    if let Some(suffix) = &number_suffix {
        print!("{}", suffix.red().italic());
    } else {
        print!("{}", "# suff".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Orientation
    if let Some(orient) = &orientation {
        print!("{}", orient.blue());
    } else {
        print!("{}", "orient".dimmed().italic());
    }

    println!();
}

/// Process "keep" action for a street
async fn process_keep_action(
    street_name: &str,
    normalized_name: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &MunicipalityStreetData,
) -> Result<()> {
    println!("  {} Keeping street name: {}", "✓".green(), street_name);

    // Determine which sources this street appears in
    let in_property_registry = sources.contains(&"PR".to_string());
    let in_quebec_odonyms = sources.contains(&"QO".to_string());
    let in_openstreetmap = sources.contains(&"OSM".to_string());
    let in_stat_can_oda = sources.contains(&"ODA".to_string());
    let in_dgeq = sources.contains(&"DGEQ".to_string());
    let in_adresses_quebec = sources.contains(&"AQ".to_string());

    // Create source tuple for the save function
    let sources_tuple = (
        in_property_registry,
        in_quebec_odonyms,
        in_openstreetmap,
        in_stat_can_oda,
        in_dgeq,
        in_adresses_quebec,
    );

    // Save the street with "keep" action
    if let Err(e) = save_street_validation(
        street_name,
        normalized_name,
        CombinedStreetValidationType::Keep,
        municipality_code,
        None, // No new name for "keep" action
        Some("User selected to keep this street name"),
        sources_tuple,
        existing_data,
    )
    .await
    {
        println!(
            "  {} Error saving street validation: {}",
            "❌".red(),
            e.to_string().red()
        );
    } else {
        println!("  {} Street saved successfully", "✓".green());
    }

    Ok(())
}

/// Process "replace" action for a street
async fn process_replace_action(
    _street_name: &str,
    _normalized_name: &str,
    _sources: &Vec<String>,
    _municipality_code: i32,
    _existing_data: &MunicipalityStreetData,
) -> Result<()> {
    // "replace by similar name found in other sources"
    println!(
        "  {} Replace functionality will be implemented soon",
        "⚠️".yellow()
    );
    // TODO: Implement replace functionality

    Ok(())
}

/// Process "ignore_all" action for a street
async fn process_ignore_all_action(
    street_name: &str,
    normalized_name: &str,
    _sources: &Vec<String>,
    _municipality_code: i32,
    _existing_data: &MunicipalityStreetData,
) -> Result<()> {
    println!(
        "  {} Ignoring street name globally: {}",
        "✓".green(),
        street_name
    );

    // Save the street with "ignore_all" action - municipality_code is None for global ignore
    if let Err(e) = save_ignored_street(
        street_name,
        normalized_name,
        None, // No municipality code for global ignore
        Some("User selected to ignore this street name globally"),
    )
    .await
    {
        println!(
            "  {} Error saving ignored street: {}",
            "❌".red(),
            e.to_string().red()
        );
    } else {
        println!(
            "  {} Street added to global ignore list successfully",
            "✓".green()
        );
    }

    Ok(())
}

/// Process "ignore_municipality" action for a street
async fn process_ignore_municipality_action(
    street_name: &str,
    normalized_name: &str,
    _sources: &Vec<String>,
    municipality_code: i32,
    _existing_data: &MunicipalityStreetData,
) -> Result<()> {
    println!(
        "  {} Ignoring street name for municipality {}: {}",
        "✓".green(),
        municipality_code,
        street_name
    );

    // Save the street with "ignore_municipality" action
    if let Err(e) = save_ignored_street(
        street_name,
        normalized_name,
        Some(municipality_code), // Specific municipality code
        Some(&format!(
            "User selected to ignore this street name for municipality {}",
            municipality_code
        )),
    )
    .await
    {
        println!(
            "  {} Error saving ignored street: {}",
            "❌".red(),
            e.to_string().red()
        );
    } else {
        println!(
            "  {} Street added to municipality ignore list successfully",
            "✓".green()
        );
    }

    Ok(())
}

/// Process user's menu selection
async fn handle_menu_selection(
    selection_index: usize,
    street_name: &str,
    normalized_name: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    existing_data: &MunicipalityStreetData,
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
            process_ignore_all_action(
                street_name,
                normalized_name,
                sources,
                municipality_code,
                existing_data,
            )
            .await
        }
        4 => {
            // "ignore only for this municipality (m)"
            process_ignore_municipality_action(
                street_name,
                normalized_name,
                sources,
                municipality_code,
                existing_data,
            )
            .await
        }
        // Add other actions here as they are implemented
        _ => {
            println!("  {} Action not yet implemented", "⚠️".yellow());
            Ok(())
        }
    }
}

/// Analyze street names and display results with interactive prompts
pub async fn analyze_and_display_results(
    street_data: &AllStreetNames,
    municipality_code: i32,
    stop_at_all_streets: bool,
    existing_data: &crate::cli::street_validation::persistence::MunicipalityStreetData,
) -> Result<()> {
    println!();
    println!("{}", "📊 Street Name Analysis & Statistics".bold().blue());
    println!("{}", "====================================".blue());

    // Display existing data statistics
    println!("{}", "🔄 Existing Data:".bold().blue());
    println!(
        "   • Combined Streets: {}",
        existing_data.combined_streets.len()
    );
    println!(
        "   • Street Validations: {}",
        existing_data.street_validations.len()
    );

    if street_data.quebec_odonyms.is_empty()
        && street_data.openstreetmap.is_empty()
        && street_data.stat_can_oda.is_empty()
        && street_data.dgeq.is_empty()
        && street_data.adresses_quebec.is_empty()
        && street_data.property_registry.is_empty()
    {
        println!("   {} No street names found from any source", "⚠️".yellow());
        return Ok(());
    }

    let comparer = StreetNameComparer::new().await?;

    let odonym_normalized: HashSet<String> = street_data
        .quebec_odonyms
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let osm_normalized: HashSet<String> = street_data
        .openstreetmap
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let stat_can_oda_normalized: HashSet<String> = street_data
        .stat_can_oda
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let dgeq_normalized: HashSet<String> = street_data
        .dgeq
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let aq_normalized: HashSet<String> = street_data
        .adresses_quebec
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let pr_normalized: HashSet<String> = street_data
        .property_registry
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    // Define source abbreviations
    let sources_with_abbrev = [
        ("Quebec Odonyms", "QO", &odonym_normalized),
        ("OpenStreetMap", "OSM", &osm_normalized),
        ("Statistics Canada ODA", "ODA", &stat_can_oda_normalized),
        ("DGEQ", "DGEQ", &dgeq_normalized),
        ("AQ Geo Routes", "AQ", &aq_normalized),
        ("Property Registry", "PR", &pr_normalized),
    ];

    // Display legend for abbreviations
    println!("   {} Source Abbreviations:", "ℹ️".blue());
    for (name, abbrev, _) in &sources_with_abbrev {
        println!("      • {} = {}", abbrev.cyan(), name);
    }
    println!();

    // Display legend for street component format
    println!("   {} Street Component Format:", "ℹ️".blue());
    println!(
        "      {}{}{}{}{}{}{}{}{}{}{}{}",
        "GENERIC".cyan(),
        " | ".dimmed(),
        "DETERMINANT".magenta(),
        " | ".dimmed(),
        "SPECIFIC".green(),
        " | ".dimmed(),
        "NUMBER".yellow(),
        " | ".dimmed(),
        "NUMBER_SUFFIX".red().italic(),
        " | ".dimmed(),
        "ORIENTATION".blue(),
        " (e.g., rue | de la | saint-laurent | # | # suff | nord)"
    );
    println!();

    println!("   {} Basic Counts:", "📈".blue());
    for (name, abbrev, set) in &sources_with_abbrev {
        println!(
            "      • {} ({}): {} unique street names",
            name,
            abbrev.cyan(),
            set.len().to_string().cyan()
        );
    }

    // Find streets present in all sources
    let mut all_streets: HashSet<String> = HashSet::new();
    for (_, _, set) in &sources_with_abbrev {
        all_streets.extend(set.iter().cloned());
    }

    let mut streets_in_all_sources = Vec::new();
    let mut streets_missing_sources = Vec::new();

    for street in &all_streets {
        let mut present_in_all = true;
        for (_, _, set) in &sources_with_abbrev {
            if !set.contains(street) {
                present_in_all = false;
                break;
            }
        }

        if present_in_all {
            streets_in_all_sources.push(street.clone());
        } else {
            streets_missing_sources.push(street.clone());
        }
    }

    // Sort the lists alphabetically
    streets_in_all_sources.sort();
    streets_missing_sources.sort();

    // --- Automatic processing for streets present in all sources (if stop_at_all_streets is false) ---
    if !stop_at_all_streets && !streets_in_all_sources.is_empty() {
        // Always process perfect matches regardless of stop_at_all_streets setting
        println!("\n{}", "🔄 Processing perfect matches...".bold().green());
        println!(
            "   Found {} streets present in all sources",
            streets_in_all_sources.len()
        );

        process_perfect_matches(
            &streets_in_all_sources,
            street_data,
            &comparer,
            municipality_code,
            existing_data,
        )
        .await?;
    }

    println!("\n   {} Street Name Coverage:", "🔍".blue());
    println!(
        "      • Streets present in all sources: {}",
        streets_in_all_sources.len().to_string().green()
    );
    println!(
        "      • Streets missing from at least one source: {}",
        streets_missing_sources.len().to_string().yellow()
    );
    println!(
        "      • Total unique normalized street names: {}",
        all_streets.len().to_string().cyan()
    );

    // Display streets present in all sources
    if !streets_in_all_sources.is_empty() {
        println!("\n   {} Streets present in all sources:", "✅".green());
        for street in &streets_in_all_sources {
            // Check if this street is already saved or ignored
            if existing_data.is_ignored(street) {
                println!("      • {} {}", "🚫".red(), street.red().italic().dimmed());
            } else if existing_data.has_street(street) {
                println!(
                    "      • {} {}",
                    "✓".green(),
                    street.green().italic().dimmed()
                );
            } else {
                println!("      • {}", street.green());
            }
        }
    }

    // Display streets missing from at least one source
    if !streets_missing_sources.is_empty() {
        println!(
            "\n   {} Streets missing from at least one source:",
            "⚠️".yellow()
        );
        println!("      (These will be processed for validation)");
        for street in &streets_missing_sources {
            // Check if this street is already saved or ignored
            if existing_data.is_ignored(street) {
                println!("      • {} {}", "🚫".red(), street.red().italic().dimmed());
            } else if existing_data.has_street(street) {
                println!(
                    "      • {} {}",
                    "✓".green(),
                    street.green().italic().dimmed()
                );
            } else {
                println!("      • {}", street.yellow());
            }
        }
    }

    println!("\n--- Street Name Similarity Analysis ---");

    // Create a mapping from full source name to abbreviation
    let source_abbrevs: HashMap<String, String> = sources_with_abbrev
        .iter()
        .map(|(name, abbrev, _)| (name.to_string(), abbrev.to_string()))
        .collect();

    // Map each street to the list of source abbreviations it appears in
    let mut sources_abbrev_by_unique_street: HashMap<String, Vec<String>> = HashMap::new();

    for (source_name, _, name_set) in &sources_with_abbrev {
        let source_abbrev = source_abbrevs.get(*source_name).unwrap();
        for name in *name_set {
            sources_abbrev_by_unique_street
                .entry(name.clone())
                .or_default()
                .push(source_abbrev.clone());
        }
    }

    let mut unique_streets: Vec<_> = sources_abbrev_by_unique_street.keys().cloned().collect();
    unique_streets.sort();

    let mut streets_to_process = Vec::new();

    // First, identify all streets that will be processed
    for street1 in &unique_streets {
        // Skip streets that are already in the ignored list
        if existing_data.is_ignored(street1) {
            println!(
                "   {} {} {}",
                "🚫".red(),
                "Ignored:".red().italic().dimmed(),
                street1.red().italic().dimmed()
            );
            continue;
        }

        // Skip streets that are already in the combined streets
        if existing_data.has_street(street1) {
            println!(
                "   {} {} {}",
                "✓".green(),
                "Already saved in combined streets:"
                    .green()
                    .italic()
                    .dimmed(),
                street1.green().italic().dimmed()
            );
            // Don't continue here, as we might still want to process these streets
            // depending on the stop_at_all_streets flag
        }

        // Check if this street is present in all sources
        let sources = &sources_abbrev_by_unique_street[(*street1).as_str()];
        let is_in_all_sources = sources.len() == sources_with_abbrev.len();

        // If not showing all, and street is in all sources, skip the prompt as it was automated.
        if !stop_at_all_streets && is_in_all_sources {
            continue;
        }

        // Count streets not in all sources
        if !is_in_all_sources {
            // If not showing all streets, only add streets not in all sources
            streets_to_process.push(street1.clone());
        } else if stop_at_all_streets {
            // If showing all streets, add streets in all sources too
            streets_to_process.push(street1.clone());
        }
    }

    // The total number of prompts is the number of streets we'll process
    println!("\n{}", "🔍 Starting street processing...".bold().blue());
    println!("Total streets to process: {}", streets_to_process.len());
    println!(
        "Streets missing from sources: {}",
        streets_missing_sources.len()
    );
    println!("Streets in all sources: {}", streets_in_all_sources.len());
    println!("Total unique normalized streets: {}", all_streets.len());
    println!(
        "Show all streets: {}",
        if stop_at_all_streets { "Yes" } else { "No" }
    );

    // Choose which streets to process based on the stop_at_all_streets flag
    let streets_to_iterate = if stop_at_all_streets {
        // Process all streets when stop_at_all_streets is true
        unique_streets.iter().collect::<Vec<_>>()
    } else {
        // Process only streets missing from at least one source
        streets_missing_sources.iter().collect::<Vec<_>>()
    };

    // Sort the streets alphabetically for consistent display
    println!("Sorting streets alphabetically...");
    let mut sorted_streets = streets_to_iterate.clone();
    sorted_streets.sort();

    // Precompute processed core names for all streets to avoid recalculating
    println!("Precomputing processed core names...");
    let mut processed_core_names: HashMap<&String, String> = HashMap::new();
    for street in &sorted_streets {
        let core_name = comparer.get_processed_core_name(street);
        processed_core_names.insert(street, core_name);
    }

    // Also precompute normalized street names
    println!("Precomputing normalized street names...");
    let mut normalized_names: HashMap<&String, String> = HashMap::new();
    for street in &sorted_streets {
        let normalized = normalize_street_name(street);
        normalized_names.insert(street, normalized);
    }

    // Precompute parsed streets to avoid repeated parsing in the inner loop
    println!("Precomputing parsed streets...");
    let mut parsed_streets: HashMap<&String, ParsedStreetName> = HashMap::new();
    for street in &sorted_streets {
        let parsed = comparer.parse(street);
        parsed_streets.insert(street, parsed);
    }

    // Loop through the selected streets
    for (idx, street1) in sorted_streets.iter().enumerate() {
        // Set the prompt counter
        let prompt_counter = idx + 1;

        // Get total count based on which set we're using
        let total_count = if stop_at_all_streets {
            unique_streets.len()
        } else {
            streets_missing_sources.len()
        };

        println!(
            "\n\n\n\n=== Processing street {}/{}: '{}' ===",
            prompt_counter, total_count, street1
        );

        // Display street components
        display_street_components(street1);

        // Check if this street is present in all sources
        let sources = &sources_abbrev_by_unique_street[(*street1).as_str()];
        let is_in_all_sources = sources.len() == sources_with_abbrev.len();

        // If not showing all, and street is in all sources, skip the prompt as it was automated.
        if !stop_at_all_streets && is_in_all_sources {
            continue;
        }

        // Skip similarity calculations for streets present in all sources
        if is_in_all_sources {
            // Just display the street without calculating similarities
            let sources_abbrev = sources_abbrev_by_unique_street[(*street1).as_str()].join(", ");
            println!(
                "{}",
                format!("\nStreet: '{}' [{}] (All Sources)", street1, sources_abbrev).green()
            );

            // Display street components
            display_street_components(street1);

            // Show alt_names if available for OpenStreetMap streets
            if let Some(alt_names) = find_osm_alt_names(street1, &street_data.openstreetmap) {
                println!(
                    "   {} Alternative names: {}",
                    "ℹ️".blue(),
                    alt_names.join(", ").yellow()
                );
            }

            let theme = ColorfulTheme::default();
            let prompt_text = format!(
                "({} of {}) The street \"{}\" (in all sources) was found. What do you want to do?",
                prompt_counter, total_count, street1
            );

            let selection = Select::with_theme(&theme)
                .with_prompt(prompt_text)
                .items(STREET_VARIANT_MENU_ITEMS)
                .default(0)
                .interact_opt()?;

            // Handle user selection
            if let Some(selection_index) = selection {
                handle_menu_selection(
                    selection_index,
                    street1,
                    &normalized_names.get(street1).unwrap(),
                    sources,
                    municipality_code,
                    existing_data,
                )
                .await?;
            }

            continue; // Skip to the next street
        }

        // Find similar streets:
        let mut potential_matches = Vec::new();

        // Get the precomputed parsed street for street1
        let parsed_street1 = parsed_streets.get(street1).unwrap();

        // Similarity calculation only on potential candidates
        for street2 in sorted_streets.iter().filter(|s| *s != street1) {
            // Get precomputed parsed street for street2
            let parsed_street2 = parsed_streets.get(street2).unwrap();

            // If both streets have numbers, they must match exactly to be considered
            if parsed_street1.is_number && parsed_street2.is_number {
                // If the numbers don't match exactly, skip this comparison
                if parsed_street1.number != parsed_street2.number {
                    continue;
                }
            }

            // Calculate core similarity (based on processed core names)
            let core_name1 = processed_core_names.get(street1).unwrap();
            let core_name2 = processed_core_names.get(street2).unwrap();

            let core_similarity = strsim::levenshtein(core_name1, core_name2);
            let core_max_len = std::cmp::max(core_name1.len(), core_name2.len());
            let core_similarity_percentage = if core_max_len > 0 {
                (1.0 - (core_similarity as f64 / core_max_len as f64)) * 100.0
            } else {
                100.0
            };

            // Early optimization: if core similarity is below threshold, skip global calculation
            if core_similarity_percentage < 25.0 {
                continue;
            }

            // Calculate global similarity (based on full normalized names)
            let normalized1 = normalized_names.get(street1).unwrap();
            let normalized2 = normalized_names.get(street2).unwrap();

            let global_similarity = strsim::levenshtein(normalized1, normalized2);
            let global_max_len = std::cmp::max(normalized1.len(), normalized2.len());
            let global_similarity_percentage = if global_max_len > 0 {
                (1.0 - (global_similarity as f64 / global_max_len as f64)) * 100.0
            } else {
                100.0
            };

            // Add to potential matches
            potential_matches.push((
                street2,
                core_similarity_percentage,
                global_similarity_percentage,
            ));

            // Limit the number of matches to 10 for display
            if potential_matches.len() >= 10 {
                break;
            }
        }

        // Sort matches by decreasing core similarity
        potential_matches
            .sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // Display matches for this street
        if !potential_matches.is_empty() {
            // Format the header
            let alt_names_text = match find_osm_alt_names(street1, &street_data.openstreetmap) {
                Some(alt_names) if !alt_names.is_empty() => {
                    format!(" (alt: {})", alt_names.join("|"))
                        .yellow()
                        .to_string()
                }
                _ => String::new(),
            };

            let header_text = format!(
                "\n--- Matches for '{}' [{}] {}---{}",
                street1,
                sources_abbrev_by_unique_street[(*street1).as_str()].join(", "),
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

            for (idx, (match_street, core_similarity_percentage, global_similarity_percentage)) in
                potential_matches.iter().enumerate()
            {
                // Use dimmed style for matches with core similarity less than 50%
                let is_strong_match = *core_similarity_percentage >= 50.0;

                // Get alt names for this match if available
                let match_alt_names_text =
                    match find_osm_alt_names(match_street, &street_data.openstreetmap) {
                        Some(alt_names) if !alt_names.is_empty() => {
                            format!(" (alt: {})", alt_names.join("|"))
                                .yellow()
                                .to_string()
                        }
                        _ => String::new(),
                    };

                // Format the line differently based on match strength
                let match_line = format!(
                    " {}. {} (Core {}, Global {}) [{}]{}",
                    idx + 1,
                    if is_strong_match {
                        match_street.blue().bold()
                    } else {
                        match_street.blue().dimmed()
                    },
                    if is_strong_match {
                        format!("{}%", core_similarity_percentage.round() as i32)
                            .green()
                            .bold()
                    } else {
                        format!("{}%", core_similarity_percentage.round() as i32)
                            .green()
                            .dimmed()
                    },
                    if is_strong_match {
                        format!("{}%", global_similarity_percentage.round() as i32)
                            .yellow()
                            .bold()
                    } else {
                        format!("{}%", global_similarity_percentage.round() as i32)
                            .yellow()
                            .dimmed()
                    },
                    sources_abbrev_by_unique_street[match_street.as_str()].join(", "),
                    match_alt_names_text
                );

                println!("{}", match_line);

                // Display components for match candidates
                if is_strong_match {
                    // We no longer display components for matches
                }
            }

            let theme = ColorfulTheme::default();
            println!("");
            let prompt_text = format!(
                "({} of {}) What do you want to do with street \"{}\"{}?",
                prompt_counter,
                total_count,
                street1,
                if is_in_all_sources {
                    " (in all sources)"
                } else {
                    ""
                }
            );

            let selection = Select::with_theme(&theme)
                .with_prompt(prompt_text)
                .items(STREET_VARIANT_MENU_ITEMS)
                .default(0)
                .interact_opt()?;

            // Handle user selection for streets with matches
            if let Some(selection_index) = selection {
                handle_menu_selection(
                    selection_index,
                    street1,
                    &normalized_names.get(street1).unwrap(),
                    sources,
                    municipality_code,
                    existing_data,
                )
                .await?;
            }
        } else {
            // It's a single street with no matches
            let sources_abbrev = sources_abbrev_by_unique_street[(*street1).as_str()].join(", ");

            if is_in_all_sources {
                println!(
                    "{}",
                    format!("\nStreet: '{}' [{}] (All Sources)", street1, sources_abbrev).green()
                );
            } else {
                println!("\nStreet: '{}' [{}]", street1, sources_abbrev);
            }

            // Display street components
            display_street_components(street1);

            // Show alt_names if available for OpenStreetMap streets
            if let Some(alt_names) = find_osm_alt_names(street1, &street_data.openstreetmap) {
                println!(
                    "   {} Alternative names: {}",
                    "ℹ️".blue(),
                    alt_names.join(", ").yellow()
                );
            }

            println!("  -> No potential matches found");

            let theme = ColorfulTheme::default();
            let prompt_text = format!(
                "({} of {}) The street \"{}\"{}was found. What do you want to do?",
                prompt_counter,
                total_count,
                street1,
                if is_in_all_sources {
                    " (in all sources) "
                } else {
                    " "
                }
            );

            let selection = Select::with_theme(&theme)
                .with_prompt(prompt_text)
                .items(STREET_VARIANT_MENU_ITEMS)
                .default(0)
                .interact_opt()?;

            // Handle user selection for streets with no matches
            if let Some(selection_index) = selection {
                handle_menu_selection(
                    selection_index,
                    street1,
                    &normalized_names.get(street1).unwrap(),
                    sources,
                    municipality_code,
                    existing_data,
                )
                .await?;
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

    if let Err(e) = export_to_csv(street_data, municipality_code) {
        println!(
            "   {} Error exporting CSV files: {}",
            "❌".red(),
            e.to_string().red()
        );
    }
    Ok(())
}
