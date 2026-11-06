use crate::utils::colors::CustomColors;
use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{
    get_abbreviation_from_normal, AllStreetsByDataSource, DATA_SOURCES,
};

use crate::db::quebec_municipalities::queries::Municipality;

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
        "      {}{}{}{}{}{}{}{}{}{}{}{}{}\n      Example: 3e Rang de la Gouttière Nord (Sept-Îles): {}{}{}{}{}{}{}{}{}{}{}{}{}",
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
    let mut sorted_normalizeds_with_all_sources: Vec<String> =
        normalizeds_with_all_sources.iter().cloned().collect();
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
    let mut sorted_normalizeds_with_missing_sources: Vec<String> =
        normalizeds_with_missing_sources.iter().cloned().collect();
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
