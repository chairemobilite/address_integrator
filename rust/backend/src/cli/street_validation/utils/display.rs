use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllStreetsByDataSource, DATA_SOURCES,
};
use crate::db::quebec_municipalities::queries::Municipality;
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

    print!("\n");
}

pub fn display_pre_validation_stats(
    all_streets_by_data_source: &AllStreetsByDataSource,
    existing_combined_street_data: &CombinedStreetGroup,
) -> Result<()> {
    println!();
    println!("{}", "Street Name Analysis & Statistics".bold().blue());
    println!("{}", "====================================".blue());

    // Display existing data statistics
    println!("{}", "Existing Combined Street Data:".bold().blue());
    println!(
        "   • Combined Streets: {}",
        existing_combined_street_data
            .combined_simplified_by_normalized
            .len()
    );
    println!(
        "   • Combined Street Validations: {}",
        existing_combined_street_data
            .validations_simplified_by_old_normalized
            .len()
    );

    if all_streets_by_data_source.quebec_odonyms.is_empty()
        && all_streets_by_data_source.openstreetmap.is_empty()
        && all_streets_by_data_source.stat_can_oda.is_empty()
        && all_streets_by_data_source.dgeq.is_empty()
        && all_streets_by_data_source.aq_geo_routes.is_empty()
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
        "      {}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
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
        "\n      Example: 3e Rang de la Gouttière Nord: ",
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
    println!(
        "      • {} ({}): {} unique street names",
        "Statistics Canada ODA".cyan(),
        get_abbreviation_from_normal("Statistics Canada ODA")
            .unwrap()
            .cyan(),
        all_streets_by_data_source
            .stat_can_oda
            .len()
            .to_string()
            .cyan()
    );
    println!(
        "      • {} ({}): {} unique street names",
        "DGEQ".cyan(),
        get_abbreviation_from_normal("DGEQ").unwrap().cyan(),
        all_streets_by_data_source.dgeq.len().to_string().cyan()
    );
    println!(
        "      • {} ({}): {} unique street names",
        "AQ Geo Routes".cyan(),
        get_abbreviation_from_normal("AQ Geo Routes")
            .unwrap()
            .cyan(),
        all_streets_by_data_source
            .aq_geo_routes
            .len()
            .to_string()
            .cyan()
    );

    Ok(())
}

pub fn display_count_of_streets_by_coverage_and_ignored(
    normalizeds_of_streets_with_all_sources: &HashSet<String>,
    normalizeds_of_streets_with_missing_sources: &HashSet<String>,
    normalizeds_of_ignored_streets: &HashSet<String>,
    all_normalizeds: &HashSet<String>,
) {
    println!(
        "      • Total unique normalized street names (including ignored): {}",
        all_normalizeds.len().to_string().cyan()
    );
    println!(
        "      • Streets present in all sources: {}",
        normalizeds_of_streets_with_all_sources
            .len()
            .to_string()
            .green()
    );
    println!(
        "      • Streets missing from at least one source: {}",
        normalizeds_of_streets_with_missing_sources
            .len()
            .to_string()
            .yellow()
    );
    println!(
        "      • Streets ignored: {}",
        normalizeds_of_ignored_streets
            .len()
            .to_string()
            .red()
            .italic()
    );
}

pub fn display_streets_in_all_sources(
    normalizeds_of_streets_with_all_sources: &HashSet<String>,
    normalizeds_of_streets_with_existing_combined: &HashSet<String>,
) {
    let mut sorted_normalizeds_of_streets_with_all_sources: Vec<String> =
        normalizeds_of_streets_with_all_sources
            .iter()
            .map(|s| s.clone())
            .collect();
    sorted_normalizeds_of_streets_with_all_sources.sort();

    if !normalizeds_of_streets_with_all_sources.is_empty() {
        println!("\n   {} Streets present in all sources:", "✅".green());
        for street in sorted_normalizeds_of_streets_with_all_sources {
            // Check if this street is already saved or ignored
            if normalizeds_of_streets_with_existing_combined.contains(&street) {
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
    normalizeds_of_streets_with_missing_sources: &HashSet<String>,
    normalizeds_of_streets_with_existing_combined: &HashSet<String>,
) {
    let mut sorted_normalizeds_of_streets_with_missing_sources: Vec<String> =
        normalizeds_of_streets_with_missing_sources
            .iter()
            .map(|s| s.clone())
            .collect();
    sorted_normalizeds_of_streets_with_missing_sources.sort();

    if !normalizeds_of_streets_with_missing_sources.is_empty() {
        println!(
            "\n   {} Streets missing from at least one source:",
            "⚠️".yellow()
        );
        println!("      (These will be processed for validation)");
        for street in sorted_normalizeds_of_streets_with_missing_sources {
            // Check if this street is already saved or ignored
            if normalizeds_of_streets_with_existing_combined.contains(&street) {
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

pub fn display_ignored_streets(normalizeds_of_ignored_streets: &HashSet<String>) {
    if !normalizeds_of_ignored_streets.is_empty() {
        println!("\n   {} Streets ignored:", "🚫".red());
        for street in normalizeds_of_ignored_streets {
            println!("      • {}", street.red().italic().dimmed());
        }
    }
}
