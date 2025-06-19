use anyhow::{anyhow, Result};
use colored::*;
use csv::Writer;
use dialoguer::{theme::ColorfulTheme, Input, Select};
use shared::config::normalize_latin_text;
use std::collections::{HashMap, HashSet};
use std::fs;
use strsim;

use crate::cli::street_processing::process_perfect_matches;
use crate::db::adresses_quebec::queries::{
    fetch_street_names_by_municipality_code as fetch_aq_street_names, AdressesQuebecStreetName,
};
use crate::db::dgeq::queries::{
    fetch_street_names_by_municipality_code as fetch_dgeq_street_names, DgeqStreetName,
};
use crate::db::openstreetmap::queries::{
    fetch_street_names_by_municipality_code as fetch_osm_street_names, OsmStreetName,
};
use crate::db::property_registry::queries::{
    fetch_street_names_by_municipality_code as fetch_property_registry_street_names,
    PropertyRegistryStreetName,
};
use crate::db::quebec_municipalities::queries::{
    get_municipality_by_code, search_municipalities, Municipality,
};
use crate::db::quebec_odonyms::queries::{
    fetch_street_names_by_municipality_code as fetch_odonym_street_names, QuebecOdonymStreetName,
};
use crate::db::stat_can_oda::queries::{
    fetch_street_names_by_municipality_code as fetch_stat_can_oda_street_names,
    StatCanOdaStreetName,
};
use crate::utils::is_municipality_code;
use crate::utils::municipality::parse_municipality_code;
use crate::utils::street_name_comparison::StreetNameComparer;

// Constants for menu options
const STREET_VARIANT_MENU_ITEMS: &[&str] = &[
    "keep as is as a separate street name (k)",
    "replace by similar name found in other sources (r)",
    "add as alternate name (a)",
    "ignore for all municipalities (i)",
    "ignore only for this municipality (m)",
    "add to the investigate/validate later list (v)",
    "edit name (e)",
];

// Define action constants that match the menu options
const ACTION_KEEP: &str = "keep";
const ACTION_REPLACE: &str = "replace";
const ACTION_ADD_ALTERNATE: &str = "add_alternate";
const ACTION_IGNORE_ALL: &str = "ignore_all";
const ACTION_IGNORE_MUNICIPALITY: &str = "ignore_municipality";
const ACTION_VALIDATE_LATER: &str = "validate_later";
const ACTION_EDIT: &str = "edit";

pub struct AllStreetNames {
    pub property_registry: Vec<PropertyRegistryStreetName>,
    pub quebec_odonyms: Vec<QuebecOdonymStreetName>,
    pub openstreetmap: Vec<OsmStreetName>,
    pub stat_can_oda: Vec<StatCanOdaStreetName>,
    pub dgeq: Vec<DgeqStreetName>,
    pub adresses_quebec: Vec<AdressesQuebecStreetName>,
    //municipality_code: i32,
}

/// Get municipality input from user with autocomplete
pub async fn get_municipality_input() -> Result<Municipality> {
    let theme = ColorfulTheme::default();

    let user_input: String = Input::with_theme(&theme)
        .with_prompt("Enter municipality code (1-5 digits) or municipality name")
        .interact_text()?;

    let trimmed_input = user_input.trim();

    if is_municipality_code(trimmed_input) {
        match get_municipality_by_code(parse_municipality_code(trimmed_input)?).await? {
            Some(municipality) => {
                println!(
                    "{} Found municipality: {} ({})",
                    "✅".green(),
                    municipality.name.cyan(),
                    municipality.code_int.unwrap_or(0).to_string().yellow()
                );
                Ok(municipality)
            }
            None => Err(anyhow!(
                "No municipality found with code: {}",
                trimmed_input
            )),
        }
    } else {
        let search_results = search_municipalities(trimmed_input, 10).await?;

        if search_results.is_empty() {
            return Err(anyhow!(
                "No municipalities found matching: {}",
                trimmed_input
            ));
        }

        if search_results.len() == 1 {
            let municipality = search_results.into_iter().next().unwrap();
            println!(
                "{} Found municipality: {} ({})",
                "✅".green(),
                municipality.name.cyan(),
                municipality.code_int.unwrap_or(0).to_string().yellow()
            );
            Ok(municipality)
        } else {
            let display_names: Vec<String> =
                search_results.iter().map(|m| m.display_name()).collect();

            let selection = Select::with_theme(&theme)
                .with_prompt("Select a municipality")
                .items(&display_names)
                .interact()?;

            Ok(search_results[selection].clone())
        }
    }
}

/// Normalize street name for comparison
fn normalize_street_name(name: &str) -> String {
    let mut result = normalize_latin_text(name)
        .replace("' ", "'")
        .to_lowercase()
        .trim()
        .to_string();
    result = result
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    result
}

/// Export street names to CSV files for analysis
fn export_to_csv(street_data: &AllStreetNames, municipality_code: i32) -> Result<()> {
    let tmp_dir = "tmp";
    fs::create_dir_all(tmp_dir)?;

    let pr_filename = format!(
        "{}/{}_streets_property_registry.csv",
        tmp_dir, municipality_code
    );
    let mut pr_writer = Writer::from_path(&pr_filename)?;
    pr_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.property_registry {
        pr_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    pr_writer.flush()?;

    let odonym_filename = format!(
        "{}/{}_streets_quebec_odonyms.csv",
        tmp_dir, municipality_code
    );
    let mut odonym_writer = Writer::from_path(&odonym_filename)?;
    odonym_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.quebec_odonyms {
        odonym_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    odonym_writer.flush()?;

    let osm_filename = format!("{}/{}_streets_osm.csv", tmp_dir, municipality_code);
    let mut osm_writer = Writer::from_path(&osm_filename)?;
    osm_writer.write_record(&["original_name", "normalized_name", "alt_names"])?;
    for street in &street_data.openstreetmap {
        osm_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
            &street.alt_names.join("; "),
        ])?;
    }
    osm_writer.flush()?;

    let stat_can_oda_filename =
        format!("{}/{}_streets_stat_can_oda.csv", tmp_dir, municipality_code);
    let mut stat_can_oda_writer = Writer::from_path(&stat_can_oda_filename)?;
    stat_can_oda_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.stat_can_oda {
        stat_can_oda_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    stat_can_oda_writer.flush()?;

    let dgeq_filename = format!("{}/{}_streets_dgeq.csv", tmp_dir, municipality_code);
    let mut dgeq_writer = Writer::from_path(&dgeq_filename)?;
    dgeq_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.dgeq {
        dgeq_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    dgeq_writer.flush()?;

    let aq_filename = format!(
        "{}/{}_streets_adresses_quebec.csv",
        tmp_dir, municipality_code
    );
    let mut aq_writer = Writer::from_path(&aq_filename)?;
    aq_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.adresses_quebec {
        aq_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    aq_writer.flush()?;

    println!("   {} Exported data to CSV files:", "💾".green());
    println!("      • Property Registry: {}", pr_filename.cyan());
    println!("      • Quebec Odonyms: {}", odonym_filename.cyan());
    println!("      • OpenStreetMap: {}", osm_filename.cyan());
    println!(
        "      • Statistics Canada ODA: {}",
        stat_can_oda_filename.cyan()
    );
    println!("      • DGEQ: {}", dgeq_filename.cyan());
    println!("      • Adresses Quebec: {}", aq_filename.cyan());

    Ok(())
}

/// Helper function to find OSM streets with alt_names
fn find_osm_alt_names<'a>(
    street_name: &str,
    osm_streets: &'a [OsmStreetName],
) -> Option<&'a Vec<String>> {
    for osm_street in osm_streets {
        let normalized = normalize_street_name(&osm_street.street_name);
        if normalized == street_name && !osm_street.alt_names.is_empty() {
            return Some(&osm_street.alt_names);
        }
    }
    None
}

async fn fetch_all_street_names_from_sources(municipality_code: i32) -> Result<AllStreetNames> {
    println!();
    println!(
        "{}",
        "🔍 Fetching street names from all sources...".bold().blue()
    );

    println!("   {} Fetching from Property Registry...", "📋".yellow());
    let property_registry_streets =
        match fetch_property_registry_street_names(municipality_code, None).await {
            Ok(streets) => {
                println!(
                    "   {} Found {} street names from Property Registry",
                    "✅".green(),
                    streets.len().to_string().cyan()
                );
                streets
            }
            Err(e) => {
                println!(
                    "   {} Error fetching from Property Registry: {}",
                    "❌".red(),
                    e.to_string().red()
                );
                Vec::new()
            }
        };

    println!("   {} Fetching from Quebec Odonyms...", "🏛️".yellow());
    let odonym_streets = match fetch_odonym_street_names(municipality_code).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from Quebec Odonyms",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from Quebec Odonyms: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!("   {} Fetching from OpenStreetMap...", "🗺️".yellow());
    let osm_streets = match fetch_osm_street_names(municipality_code).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from OpenStreetMap",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from OpenStreetMap: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!(
        "   {} Fetching from Statistics Canada ODA...",
        "🇨🇦".yellow()
    );
    let stat_can_oda_streets = match fetch_stat_can_oda_street_names(municipality_code).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from Statistics Canada ODA",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from Statistics Canada ODA: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!("   {} Fetching from DGEQ...", "🏛️".yellow());
    let dgeq_streets = match fetch_dgeq_street_names(municipality_code).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from DGEQ",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from DGEQ: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!("   {} Fetching from Adresses Quebec...", "🗺️".yellow());
    let aq_streets = match fetch_aq_street_names(municipality_code, None).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from Adresses Quebec",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from Adresses Quebec: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    Ok(AllStreetNames {
        property_registry: property_registry_streets,
        quebec_odonyms: odonym_streets,
        openstreetmap: osm_streets,
        stat_can_oda: stat_can_oda_streets,
        dgeq: dgeq_streets,
        adresses_quebec: aq_streets,
        //municipality_code: municipality_code,
    })
}

async fn analyze_and_display_results(
    street_data: &AllStreetNames,
    municipality_code: i32,
    show_all: bool,
) -> Result<()> {
    println!();
    println!("{}", "📊 Street Name Analysis & Statistics".bold().blue());
    println!("{}", "====================================".blue());

    if street_data.property_registry.is_empty()
        && street_data.quebec_odonyms.is_empty()
        && street_data.openstreetmap.is_empty()
        && street_data.stat_can_oda.is_empty()
        && street_data.dgeq.is_empty()
        && street_data.adresses_quebec.is_empty()
    {
        println!("   {} No street names found from any source", "⚠️".yellow());
        return Ok(());
    }

    let comparer = StreetNameComparer::new().await?;

    let pr_normalized: HashSet<String> = street_data
        .property_registry
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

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

    // Define source abbreviations
    let sources_with_abbrev = [
        ("Property Registry", "PR", &pr_normalized),
        ("Quebec Odonyms", "QO", &odonym_normalized),
        ("OpenStreetMap", "OSM", &osm_normalized),
        ("Statistics Canada ODA", "ODA", &stat_can_oda_normalized),
        ("DGEQ", "DGEQ", &dgeq_normalized),
        ("AQ Geo Routes", "AQ", &aq_normalized),
    ];

    // Display legend for abbreviations
    println!("   {} Source Abbreviations:", "ℹ️".blue());
    for (name, abbrev, _) in &sources_with_abbrev {
        println!("      • {} = {}", abbrev.cyan(), name);
    }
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

    // --- Automatic processing for streets present in all sources (if show_all is false) ---
    if !show_all && !streets_in_all_sources.is_empty() {
        process_perfect_matches(
            &streets_in_all_sources,
            street_data,
            &comparer,
            municipality_code,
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
            println!("      • {}", street.green());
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
            println!("      • {}", street.yellow());
        }
    }

    println!("\n--- Street Name Similarity Analysis ---");

    // Create a mapping from full source name to abbreviation
    let source_abbrevs: HashMap<String, String> = sources_with_abbrev
        .iter()
        .map(|(name, abbrev, _)| (name.to_string(), abbrev.to_string()))
        .collect();

    let mut unique_streets_by_source: HashMap<String, Vec<String>> = HashMap::new();
    let mut unique_streets_by_source_abbrev: HashMap<String, Vec<String>> = HashMap::new();

    for (source_name, _, name_set) in &sources_with_abbrev {
        let source_abbrev = source_abbrevs.get(*source_name).unwrap();
        for name in *name_set {
            unique_streets_by_source
                .entry(name.clone())
                .or_default()
                .push(source_name.to_string());

            unique_streets_by_source_abbrev
                .entry(name.clone())
                .or_default()
                .push(source_abbrev.clone());
        }
    }

    let mut unique_streets: Vec<_> = unique_streets_by_source.keys().cloned().collect();
    unique_streets.sort();

    // First, build a map of all potential matches
    let mut all_potential_matches: HashMap<String, Vec<(String, f64, f64)>> = HashMap::new();

    let streets_to_check_similarity = if show_all {
        unique_streets.clone()
    } else {
        streets_missing_sources.clone()
    };

    for i in 0..streets_to_check_similarity.len() {
        let street1 = &streets_to_check_similarity[i];

        let mut street_matches = Vec::new();

        // Find all matches with at least 25% similarity
        for j in 0..streets_to_check_similarity.len() {
            if i == j {
                continue; // Skip comparing with self
            }

            let street2 = &streets_to_check_similarity[j];

            // Calculate core similarity (based on processed core names)
            let core_name1 = comparer.get_processed_core_name(street1);
            let core_name2 = comparer.get_processed_core_name(street2);

            let core_similarity = strsim::levenshtein(&core_name1, &core_name2);
            let core_max_len = std::cmp::max(core_name1.len(), core_name2.len());
            let core_similarity_percentage = if core_max_len > 0 {
                (1.0 - (core_similarity as f64 / core_max_len as f64)) * 100.0
            } else {
                100.0
            };

            // Calculate global similarity (based on full normalized names)
            let normalized1 = normalize_street_name(street1);
            let normalized2 = normalize_street_name(street2);

            let global_similarity = strsim::levenshtein(&normalized1, &normalized2);
            let global_max_len = std::cmp::max(normalized1.len(), normalized2.len());
            let global_similarity_percentage = if global_max_len > 0 {
                (1.0 - (global_similarity as f64 / global_max_len as f64)) * 100.0
            } else {
                100.0
            };

            // Add to potential matches if core similarity is at least 25%
            if core_similarity_percentage >= 25.0 {
                street_matches.push((
                    street2.clone(),
                    core_similarity_percentage,
                    global_similarity_percentage,
                ));
            }
        }

        // Sort matches by decreasing core similarity
        street_matches.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // Store all matches for this street
        if !street_matches.is_empty() {
            all_potential_matches.insert(street1.clone(), street_matches);
        }
    }

    let mut streets_to_process = Vec::new();

    // First, identify all streets that will be processed
    for street1 in &unique_streets {
        // Check if this street is present in all sources
        let sources = &unique_streets_by_source_abbrev[(*street1).as_str()];
        let is_in_all_sources = sources.len() == sources_with_abbrev.len();

        // If not showing all, and street is in all sources, skip the prompt as it was automated.
        if !show_all && is_in_all_sources {
            continue;
        }

        // Count streets not in all sources
        if !is_in_all_sources {
            // If not showing all streets, only add streets not in all sources
            streets_to_process.push(street1.clone());
        } else if show_all {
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
    println!("Show all streets: {}", if show_all { "Yes" } else { "No" });

    // Debug: Print all streets that will be processed
    println!("\nStreets that will be processed:");
    for (i, street) in streets_to_process.iter().enumerate() {
        println!("  {}. {}", i + 1, street);
    }

    // Choose which streets to process based on the show_all flag
    let streets_to_iterate = if show_all {
        // Process all streets when show_all is true
        unique_streets.iter().collect::<Vec<_>>()
    } else {
        // Process only streets missing from at least one source
        streets_missing_sources.iter().collect::<Vec<_>>()
    };

    // Sort the streets alphabetically for consistent display
    let mut sorted_streets = streets_to_iterate.clone();
    sorted_streets.sort();

    // Loop through the selected streets
    for (idx, street1) in sorted_streets.iter().enumerate() {
        // Set the prompt counter
        let prompt_counter = idx + 1;

        // Get total count based on which set we're using
        let total_count = if show_all {
            unique_streets.len()
        } else {
            streets_missing_sources.len()
        };

        println!(
            "\nProcessing street {}/{}: '{}'",
            prompt_counter, total_count, street1
        );

        // Check if this street is present in all sources
        let sources = &unique_streets_by_source_abbrev[(*street1).as_str()];
        let is_in_all_sources = sources.len() == sources_with_abbrev.len();

        // If not showing all, and street is in all sources, skip the prompt as it was automated.
        if !show_all && is_in_all_sources {
            continue;
        }

        // If we have matches, display them
        if all_potential_matches.contains_key((*street1).as_str()) {
            let top_matches: Vec<(String, f64, f64)> = all_potential_matches[(*street1).as_str()]
                .iter()
                .take(10)
                .cloned()
                .collect();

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
                unique_streets_by_source_abbrev[(*street1).as_str()].join(", "),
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
                top_matches.iter().enumerate()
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
                    unique_streets_by_source_abbrev[match_street].join(", "),
                    match_alt_names_text
                );

                println!("{}", match_line);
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

            let _selection = Select::with_theme(&theme)
                .with_prompt(prompt_text)
                .items(STREET_VARIANT_MENU_ITEMS)
                .default(0)
                .interact_opt()?;
        } else {
            // It's a single street with no matches
            let sources_abbrev = unique_streets_by_source_abbrev[(*street1).as_str()].join(", ");

            if is_in_all_sources {
                println!(
                    "{}",
                    format!("\nStreet: '{}' [{}] (All Sources)", street1, sources_abbrev).green()
                );
            } else {
                println!("\nStreet: '{}' [{}]", street1, sources_abbrev);
            }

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

            let _selection = Select::with_theme(&theme)
                .with_prompt(prompt_text)
                .items(STREET_VARIANT_MENU_ITEMS)
                .default(0)
                .interact_opt()?;
        }

        // Debug: Print progress after each street
        println!(
            "Progress: {} of {} streets processed{}",
            prompt_counter,
            total_count,
            if show_all {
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

/// Main CLI function for street name validation
pub async fn run_street_name_validation_cli(show_all: bool) -> Result<()> {
    println!("{}", "🏘️  Street Name Validation CLI".bold().cyan());
    println!("{}", "================================".cyan());
    println!();

    let selected_municipality = match get_municipality_input().await {
        Ok(municipality) => municipality,
        Err(e) => {
            eprintln!("{} {}", "❌".red(), e.to_string().red());
            std::process::exit(1);
        }
    };

    // If show_all wasn't provided via command line, ask the user interactively
    let show_all = if show_all {
        true
    } else {
        let theme = ColorfulTheme::default();
        Select::with_theme(&theme)
            .with_prompt("Show all streets in prompts (including perfect matches)?")
            .items(&["No (default)", "Yes"])
            .default(0)
            .interact()?
            == 1
    };

    println!();
    println!("{}", "🎯 Selected Municipality:".bold().green());
    println!("   {}: {}", "ID".bold(), selected_municipality.id);
    println!(
        "   {}: {}",
        "Code".bold(),
        selected_municipality.code_int.unwrap().to_string().yellow()
    );
    println!(
        "   {}: {}",
        "Name".bold(),
        selected_municipality.name.cyan()
    );
    if show_all {
        println!("   {}: {}", "Mode".bold(), "Showing ALL streets".magenta());
    }

    let street_data =
        match fetch_all_street_names_from_sources(selected_municipality.code_int.unwrap()).await {
            Ok(data) => data,
            Err(e) => {
                eprintln!("{} Error fetching street names: {}", "❌".red(), e);
                std::process::exit(1);
            }
        };

    if let Err(e) = analyze_and_display_results(
        &street_data,
        selected_municipality.code_int.unwrap(),
        show_all,
    )
    .await
    {
        eprintln!("{} Error analyzing street names: {}", "❌".red(), e);
        std::process::exit(1);
    }

    println!();
    println!("🎉 Street name analysis completed!");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::quebec_municipalities::queries::Municipality;

    #[test]
    fn test_municipality_display_name() {
        let municipality = Municipality {
            id: 1,
            code_int: Some(12345),
            name: "Montreal".to_string(),
        };
        assert_eq!(municipality.display_name(), "Montreal (12345)");
    }

    #[test]
    fn test_normalize_street_name() {
        assert_eq!(normalize_street_name("Rue  de  la  Paix"), "rue de la paix");
        assert_eq!(
            normalize_street_name("  AVENUE PRINCIPALE  "),
            "avenue principale"
        );
        assert_eq!(
            normalize_street_name("Boulevard Saint-Laurent"),
            "boulevard saint-laurent"
        );
        assert_eq!(normalize_street_name("Rue des Érables"), "rue des erables");
        assert_eq!(
            normalize_street_name("Avenue du Château"),
            "avenue du chateau"
        );
        assert_eq!(
            normalize_street_name("Chemin de l'Église"),
            "chemin de l'eglise"
        );
        assert_eq!(
            normalize_street_name("Boulevard Côte-Vertu"),
            "boulevard cote-vertu"
        );
        assert_eq!(normalize_street_name("Rue François"), "rue francois");
        assert_eq!(normalize_street_name("Café"), "cafe");
        assert_eq!(normalize_street_name("Montréal"), "montreal");
        assert_eq!(normalize_street_name("Québec"), "quebec");
        assert_eq!(normalize_street_name("Rivière"), "riviere");
        assert_eq!(
            normalize_street_name("  RUE  DES  CÈDRES  "),
            "rue des cedres"
        );
        assert_eq!(
            normalize_street_name("AVENUE  CÔTE-D'OR"),
            "avenue cote-d'or"
        );
        assert_eq!(normalize_street_name("Rue Napoléon"), "rue napoleon");
        assert_eq!(normalize_street_name("Place Jérôme"), "place jerome");
    }
}
