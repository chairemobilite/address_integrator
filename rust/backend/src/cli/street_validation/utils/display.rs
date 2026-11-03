use crate::utils::colors::CustomColors;
use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::{find_original_name_with_priority, get_osm_alt_names};
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllParsedStreetsByDataSource, AllStreetsByDataSource,
    DATA_SOURCES,
};

use crate::db::quebec_municipalities::queries::Municipality;
use shared::config;
use shared::types::parsed_street::ParsedStreet;

/// Display street components with colored separators
pub fn display_street_components(parsed_street: &ParsedStreet) {
    // Name with normalized
    print!("\n");

    // Parts not normalized

    // Generic (street type)
    if let Some(gen) = &parsed_street.generic {
        print!("{}", gen.cyan());
    } else {
        print!("{}", "gen".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Determinant
    if let Some(det) = &parsed_street.determinant {
        print!("{}", det.magenta());
    } else {
        print!("{}", "det".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Specific (main part)
    if let Some(spec) = &parsed_street.specific {
        print!("{}", spec.green());
    } else {
        print!("{}", "spec".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number
    if let Some(num) = &parsed_street.number {
        print!("{}", num.to_string().yellow());
    } else {
        print!("{}", "#".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number suffix
    if let Some(suffix) = &parsed_street.number_suffix {
        print!("{}", suffix.red().italic());
    } else {
        print!("{}", "# suff".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Orientation
    if let Some(orient) = &parsed_street.orientation {
        print!("{}", orient.blue());
    } else {
        print!("{}", "orient".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Discriminator
    if let Some(disc) = &parsed_street.discriminator {
        print!("{}", disc.orange());
    } else {
        print!("{}", "disc".dimmed().italic());
    }

    println!("");
}

pub fn display_pre_validation_stats(
    all_streets_by_data_source: &AllStreetsByDataSource,
    existing_combined_group: &CombinedStreetGroup,
) -> Result<()> {
    println!();
    println!("{}", "Street Name Analysis & Statistics".bold().blue());
    println!("{}", "====================================".blue());

    // Display existing data statistics
    println!("{}", "Existing Combined Street Data:".bold().blue());
    println!(
        "   • Combined Streets: {}",
        existing_combined_group.combined_streets_by_normalized.len()
    );
    println!(
        "   • Combined Street Validations: {}",
        existing_combined_group
            .validations_simplified_by_old_normalized
            .len()
    );

    if all_streets_by_data_source.quebec_odonyms.is_empty()
        && all_streets_by_data_source.openstreetmap.is_empty()
        && all_streets_by_data_source.stat_can_oda.is_empty()
        && all_streets_by_data_source.dgeq.is_empty()
        && all_streets_by_data_source.rqa.is_empty()
        && all_streets_by_data_source.property_registry.is_empty()
    {
        return Err(anyhow::anyhow!(
            "No street names found from any source for this municipality"
        ));
    }

    // Display legend for abbreviations
    println!();
    println!("   Source Abbreviations:");
    for data_source in DATA_SOURCES.iter() {
        println!(
            "      • {} = {}",
            data_source.abbreviation.cyan(),
            data_source.normal
        );
    }

    // Display legend for street component format
    println!();
    println!("   Street Component Format:");
    println!(
        "      {}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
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
        " | ".dimmed(),
        "DISCRIMINATOR".orange(),
        "\n      Example: 3e Rang de la Gouttière Nord (Sept-Îles): ",
        "Rang".cyan(),
        " | ".dimmed(),
        "de la".magenta(),
        " | ".dimmed(),
        "Gouttière".green(),
        " | ".dimmed(),
        "3".yellow(),
        " | ".dimmed(),
        "e".red().italic(),
        " | ".dimmed(),
        "Nord".blue(),
        " | ".dimmed(),
        "Sept-Îles".orange(),
    );
    println!();

    println!("   Basic Counts:");

    println!(
        "      • {} ({}): {} unique street names",
        "Property Registry".cyan(),
        get_abbreviation_from_normal("Property Registry")
            .unwrap()
            .cyan(),
        all_streets_by_data_source
            .property_registry
            .len()
            .to_string()
            .cyan()
    );
    println!(
        "      • {} ({}): {} unique street names",
        "Quebec Odonyms".cyan(),
        get_abbreviation_from_normal("Quebec Odonyms")
            .unwrap()
            .cyan(),
        all_streets_by_data_source
            .quebec_odonyms
            .len()
            .to_string()
            .cyan()
    );
    println!(
        "      • {} ({}): {} unique street names",
        "OpenStreetMap".cyan(),
        get_abbreviation_from_normal("OpenStreetMap")
            .unwrap()
            .cyan(),
        all_streets_by_data_source
            .openstreetmap
            .len()
            .to_string()
            .cyan()
    );
    let stat_can_oda_count = all_streets_by_data_source.stat_can_oda.len();
    let stat_can_oda_text = if stat_can_oda_count == 0 {
        format!(
            "{} unique street names (empty - excluded from 'all sources' check)",
            stat_can_oda_count
        )
        .red()
    } else {
        format!("{} unique street names", stat_can_oda_count).cyan()
    };

    println!(
        "      • {} ({}): {}",
        "Statistics Canada ODA".cyan(),
        get_abbreviation_from_normal("Statistics Canada ODA")
            .unwrap()
            .cyan(),
        stat_can_oda_text
    );
    println!(
        "      • {} ({}): {} unique street names",
        "DGEQ".cyan(),
        get_abbreviation_from_normal("DGEQ").unwrap().cyan(),
        all_streets_by_data_source.dgeq.len().to_string().cyan()
    );
    println!(
        "      • {} ({}): {} unique street names",
        "RQA".cyan(),
        get_abbreviation_from_normal("RQA").unwrap().cyan(),
        all_streets_by_data_source.rqa.len().to_string().cyan()
    );

    Ok(())
}

pub fn display_count_of_streets_by_coverage_and_ignored(
    normalizeds_with_all_sources: &HashSet<String>,
    normalizeds_with_missing_sources: &HashSet<String>,
    normalizeds_to_ignore: &HashSet<String>,
    all_normalizeds: &HashSet<String>,
) {
    println!(
        "      • Total unique normalized street names (including ignored): {}",
        all_normalizeds.len().to_string().cyan()
    );
    println!(
        "      • Streets present in all sources: {}",
        normalizeds_with_all_sources.len().to_string().green()
    );
    println!(
        "      • Streets missing from at least one source: {}",
        normalizeds_with_missing_sources.len().to_string().yellow()
    );
    println!(
        "      • Streets ignored: {}",
        normalizeds_to_ignore.len().to_string().red().italic()
    );
}

pub fn display_streets_in_all_sources(
    normalizeds_with_all_sources: &HashSet<String>,
    normalizeds_with_existing_combined: &HashSet<String>,
) {
    let mut sorted_normalizeds_with_all_sources: Vec<String> = normalizeds_with_all_sources
        .iter()
        .map(|s| s.clone())
        .collect();
    sorted_normalizeds_with_all_sources.sort();

    if !normalizeds_with_all_sources.is_empty() {
        println!("\n   {} Streets present in all sources:", "✅".green());
        for street in sorted_normalizeds_with_all_sources {
            // Check if this street is already saved or ignored
            if normalizeds_with_existing_combined.contains(&street) {
                println!(
                    "      • {} {}",
                    "✓".green(),
                    street.green().italic().dimmed()
                );
            } else {
                println!("      • {}", street.green());
            }
        }
    } else {
        println!("   No streets present in all sources");
    }
}

pub fn display_streets_missing_from_at_least_one_source(
    normalizeds_with_missing_sources: &HashSet<String>,
    normalizeds_with_existing_combined: &HashSet<String>,
) {
    let mut sorted_normalizeds_with_missing_sources: Vec<String> = normalizeds_with_missing_sources
        .iter()
        .map(|s| s.clone())
        .collect();
    sorted_normalizeds_with_missing_sources.sort();

    if !normalizeds_with_missing_sources.is_empty() {
        println!(
            "\n   {} Streets missing from at least one source:",
            "⚠️".yellow()
        );
        println!("      (These will be processed for validation)");
        for street in sorted_normalizeds_with_missing_sources {
            // Check if this street is already saved or ignored
            if normalizeds_with_existing_combined.contains(&street) {
                println!(
                    "      • {} {}",
                    "✓".green(),
                    street.green().italic().dimmed()
                );
            } else {
                println!("      • {}", street.yellow());
            }
        }
    } else {
        println!("   No streets missing from at least one source");
    }
}

pub fn display_municipality_info(selected_municipality: &Municipality, stop_at_all_streets: bool) {
    println!();
    println!("{}", "Selected Municipality:".bold().green());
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
    if stop_at_all_streets {
        println!(
            "   {}: {}",
            "Mode".bold(),
            "You will be prompted for each street, including already saved streets, perfect matches and ignored streets".magenta()
        );
    } else {
        println!("   {}: {}", "Mode".bold(), "You will be prompted only for streets that are not yet validated/saved as combined street".magenta());
    }
}

pub fn display_counts_for_all_sources_and_missing_streets(
    streets_to_process: &Vec<String>,
    normalizeds_in_all_sources: &Vec<String>,
    normalizeds_missing_sources: &Vec<String>,
    all_normalizeds: &HashSet<String>,
    stop_at_all_streets: bool,
) {
    // The total number of prompts is the number of streets we'll process
    println!("\n{}", "🔍 Starting street processing...".bold().blue());
    println!("Total streets to process: {}", streets_to_process.len());
    println!(
        "Streets missing from sources: {}",
        normalizeds_missing_sources.len()
    );
    println!(
        "Streets in all sources: {}",
        normalizeds_in_all_sources.len()
    );
    println!("Total unique normalized streets: {}", all_normalizeds.len());
    println!(
        "Show all streets: {}",
        if stop_at_all_streets { "Yes" } else { "No" }
    );
}

pub fn display_ignored_streets(normalizeds_to_ignore: &HashSet<String>) {
    if !normalizeds_to_ignore.is_empty() {
        println!("\n   {} Streets ignored:", "🚫".red());
        for street in normalizeds_to_ignore {
            println!("      • {}", street.red().italic().dimmed());
        }
    }
}

pub fn display_errored_streets(normalizeds_errored: &HashSet<String>) {
    if !normalizeds_errored.is_empty() {
        println!(
            "\n   {} Streets with errors (need data source correction):",
            "❌".red()
        );
        for street in normalizeds_errored {
            println!("      • {}", street.red().bold());
        }
    }
}

/// Display potential matches with similarity scores
/// Returns the number of matches displayed (for validation)
pub fn display_potential_matches(
    potential_matches: &Vec<(String, i16, i16)>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
) -> usize {
    let mut displayed_count = 0;

    for (idx, (normalized2, specific_similarity_percentage, global_similarity_percentage)) in
        potential_matches.iter().enumerate()
    {
        // Hard limit of 25 matches maximum
        if idx >= 25 {
            break;
        }

        // Use dimmed style for matches with core similarity less than 50%
        let is_strong_match =
            *specific_similarity_percentage >= 50 || *global_similarity_percentage >= 50;

        // Stop showing matches if more than 10 and we are past the better than 50% ones
        if idx >= 10 && !is_strong_match {
            break;
        }

        displayed_count += 1;

        // Get alt names for this match if available
        let match_alt_names =
            get_osm_alt_names(normalized2, &all_streets_by_data_source.openstreetmap);
        let match_alt_names_text = if !match_alt_names.is_empty() {
            format!(" (OSM alt: {})", match_alt_names.join("|"))
                .yellow()
                .to_string()
        } else {
            String::new()
        };

        // Get sources for this matching street
        let match_sources = crate::cli::street_validation::helpers::get_sources_for_normalized(
            normalized2,
            all_parsed_streets_by_data_source,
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

        // Get the original name for display using priority order: QO, RQA, OSM, ODA, DGEQ, PR
        let prioritized_name =
            find_original_name_with_priority(normalized2, all_parsed_streets_by_data_source);
        let display_original_name = prioritized_name.as_deref().unwrap_or(normalized2);

        let address_counts_text =
            address_counts_text(normalized2, &match_sources, all_streets_by_data_source)
                .cyan()
                .to_string();

        // Format the line differently based on match strength
        let formatted_name = if is_strong_match {
            display_original_name.blue().bold().to_string()
        } else {
            display_original_name.blue().dimmed().to_string()
        };

        let formatted_specific = if is_strong_match {
            format!("{}%", specific_similarity_percentage)
                .green()
                .bold()
                .to_string()
        } else {
            format!("{}%", specific_similarity_percentage)
                .green()
                .dimmed()
                .to_string()
        };

        let formatted_global = if is_strong_match {
            format!("{}%", global_similarity_percentage)
                .yellow()
                .bold()
                .to_string()
        } else {
            format!("{}%", global_similarity_percentage)
                .yellow()
                .dimmed()
                .to_string()
        };

        let match_line = format!(
            " {}. {} (Core {}, Global {}) [{}]{}{}",
            idx + 1,
            formatted_name,
            formatted_specific,
            formatted_global,
            abbreviated_sources.join("/"),
            address_counts_text,
            match_alt_names_text
        );

        println!("{}", match_line);
    }

    displayed_count
}

/// Address counts of the RQA and DGEQ sources of a street, e.g. " [RQA:12,DGEQ:10]", empty without counts
pub fn address_counts_text(
    normalized: &str,
    sources: &[String],
    all_streets_by_data_source: &AllStreetsByDataSource,
) -> String {
    let has = |source: &str| sources.iter().any(|s| s == source);
    let counts: Vec<String> = [
        (
            "RQA",
            has("RQA")
                .then(|| all_streets_by_data_source.rqa.get(normalized))
                .flatten()
                .and_then(|s| s.address_count),
        ),
        (
            "DGEQ",
            has("DGEQ")
                .then(|| all_streets_by_data_source.dgeq.get(normalized))
                .flatten()
                .and_then(|s| s.address_count),
        ),
    ]
    .into_iter()
    .filter_map(|(source, count)| count.map(|count| format!("{source}:{count}")))
    .collect();
    if counts.is_empty() {
        String::new()
    } else {
        format!(" [{}]", counts.join(","))
    }
}

/// Display search links for the current street
/// If coordinates are provided, also shows direct map links with zoom level 20
/// Coordinates come from the RQA street when available
pub fn display_search_links(
    original_street_name: &str,
    municipality_name: &str,
    coordinates: Option<(f64, f64)>, // (latitude, longitude) from route geometry
) {
    use colored::*;
    use urlencoding::encode;

    // Create the search query: "street name, municipality name"
    let search_query = format!("{}, {}", original_street_name, municipality_name);
    let encoded_query = encode(&search_query);

    // Google Search URL
    let google_search_url = format!("https://www.google.com/search?q={}", encoded_query);

    // Google Maps URL
    let google_maps_url = format!("https://www.google.com/maps/search/{}", encoded_query);

    // OpenStreetMap URL (with double encoding as per example)
    let query_string = encoded_query.to_string();
    let osm_encoded_query = encode(&query_string);
    let osm_search_url = format!(
        "https://www.openstreetmap.org/search?query={}",
        osm_encoded_query
    );

    // Toponymie Québec URL (uses only street name)
    let toponymie_encoded_street = encode(original_street_name);
    let toponymie_url = format!(
        "https://toponymie.gouv.qc.ca/ct/ToposWeb/recherche.aspx?s={}",
        toponymie_encoded_street
    );

    println!();
    println!("      • Google: {}", google_search_url.blue().underline());
    println!(
        "      • Google Maps: {}",
        google_maps_url.green().underline()
    );
    println!(
        "      • OpenStreetMap: {}",
        osm_search_url.cyan().underline()
    );
    println!(
        "      • Toponymie Québec: {}",
        toponymie_url.magenta().underline()
    );

    // If coordinates are available, show direct map links
    if let Some((lat, lon)) = coordinates {
        // Google Maps with exact coordinates at zoom 20
        let google_maps_coords_url = format!("https://www.google.com/maps/@{},{},20z", lat, lon);
        println!(
            "      • Google Maps: {}",
            google_maps_coords_url.green().bold().underline()
        );

        // OpenStreetMap with exact coordinates at zoom 20
        let osm_coords_url = format!("https://www.openstreetmap.org/#map=20/{}/{}", lat, lon);
        println!("      • OSM: {}", osm_coords_url.cyan().bold().underline());

        // OSM Editor link with coordinates at zoom 20
        let editor_base_url = config::get_env_value("EDIT_OSM_IN_ID_EDITOR_URL", "");
        if !editor_base_url.is_empty() {
            let osm_editor_url = format!("{}#map=20/{}/{}", editor_base_url, lat, lon);
            println!(
                "      • OSM Editor: {}",
                osm_editor_url.yellow().bold().underline()
            );
        }

        // Show the coordinates themselves
        println!("      • Coordinates: {:.6},{:.6}", lat, lon);
        println!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::dgeq::queries::DgeqStreet;
    use crate::db::rqa::queries::RqaStreet;

    #[test]
    fn test_address_counts_text() {
        let street = "rue des pins".to_string();
        let mut streets = AllStreetsByDataSource::default();
        streets.rqa.insert(
            street.clone(),
            RqaStreet {
                municipality_code: 1,
                street_name: street.clone(),
                address_ids: None,
                address_count: Some(12),
                latitude: None,
                longitude: None,
            },
        );
        streets.dgeq.insert(
            street.clone(),
            DgeqStreet {
                municipality_code: 1,
                street_name: street.clone(),
                dgeq_odonym_no_sequence: 1,
                address_count: Some(10),
            },
        );
        let cases: [(&[&str], &str); 4] = [
            (&[], ""),
            (&["RQA"], " [RQA:12]"),
            (&["DGEQ", "OSM"], " [DGEQ:10]"),
            (&["RQA", "DGEQ"], " [RQA:12,DGEQ:10]"),
        ];
        for (sources, expected) in cases {
            let sources: Vec<String> = sources.iter().map(|s| s.to_string()).collect();
            assert_eq!(
                address_counts_text(&street, &sources, &streets),
                expected,
                "{sources:?}"
            );
        }
    }
}
