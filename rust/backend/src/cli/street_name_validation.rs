use anyhow::{anyhow, Result};
use colored::*;
use csv::Writer;
use dialoguer::{theme::ColorfulTheme, Input, Select};
use shared::config::normalize_latin_text;
use std::collections::HashSet;
use std::fs;

use crate::utils::municipality::parse_municipality_code;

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

// Pre-compiled regex patterns for efficient normalization
//static BOROUGH_REGEX: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s*\([^)]*\)").unwrap());
//static ORDINAL_REGEX: Lazy<Regex> =
//    Lazy::new(|| Regex::new(r"(\d+)(e|er|re|st|nd|rd|th)\b").unwrap());

/// Get municipality input from user with autocomplete
pub async fn get_municipality_input() -> Result<Municipality> {
    let theme = ColorfulTheme::default();

    // Ask user for municipality code or name
    let user_input: String = Input::with_theme(&theme)
        .with_prompt("Enter municipality code (1-5 digits) or municipality name")
        .interact_text()?;

    let trimmed_input = user_input.trim();

    if is_municipality_code(trimmed_input) {
        // User entered a code, try to find exact match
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
        // User entered a name, show search results
        let search_results = search_municipalities(trimmed_input, 10).await?;

        if search_results.is_empty() {
            return Err(anyhow!(
                "No municipalities found matching: {}",
                trimmed_input
            ));
        }

        if search_results.len() == 1 {
            // Only one result, use it directly
            let municipality = search_results.into_iter().next().unwrap();
            println!(
                "{} Found municipality: {} ({})",
                "✅".green(),
                municipality.name.cyan(),
                municipality.code_int.unwrap_or(0).to_string().yellow()
            );
            Ok(municipality)
        } else {
            // Multiple results, let user choose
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

/// Normalize street name for comparison (remove extra spaces, convert to lowercase, convert Latin to ASCII)
/// Uses the shared configuration for Latin character mappings
fn normalize_street_name(name: &str) -> String {
    let mut result = normalize_latin_text(name).to_lowercase().trim().to_string();

    // TODO: Remove borough abbreviations in parentheses (e.g., "(P.-a.-T.)", "(R.-d.-P.)")
    // result = BOROUGH_REGEX.replace_all(&result, "").to_string();

    // Remove extra whitespace and normalize
    result = result
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();

    result
}

/// Export street names to CSV files for analysis
fn export_to_csv(
    property_registry_streets: &[PropertyRegistryStreetName],
    odonym_streets: &[QuebecOdonymStreetName],
    osm_streets: &[OsmStreetName],
    stat_can_oda_streets: &[StatCanOdaStreetName],
    dgeq_streets: &[DgeqStreetName],
    municipality_code: i32,
) -> Result<()> {
    // Create tmp directory if it doesn't exist
    let tmp_dir = "tmp";
    fs::create_dir_all(tmp_dir)?;

    // Export Property Registry data
    let pr_filename = format!(
        "{}/{}_streets_property_registry.csv",
        tmp_dir, municipality_code
    );
    let mut pr_writer = Writer::from_path(&pr_filename)?;

    // Write header
    pr_writer.write_record(&["original_name", "normalized_name"])?;

    // Write data
    for street in property_registry_streets {
        let normalized = normalize_street_name(&street.street_name);
        pr_writer.write_record(&[&street.street_name, &normalized])?;
    }
    pr_writer.flush()?;

    // Export Quebec Odonyms data
    let odonym_filename = format!(
        "{}/{}_streets_quebec_odonyms.csv",
        tmp_dir, municipality_code
    );
    let mut odonym_writer = Writer::from_path(&odonym_filename)?;

    // Write header
    odonym_writer.write_record(&["original_name", "normalized_name"])?;

    // Write data
    for street in odonym_streets {
        let normalized = normalize_street_name(&street.street_name);
        odonym_writer.write_record(&[&street.street_name, &normalized])?;
    }
    odonym_writer.flush()?;

    // Export OpenStreetMap data
    let osm_filename = format!("{}/{}_streets_osm.csv", tmp_dir, municipality_code);
    let mut osm_writer = Writer::from_path(&osm_filename)?;

    // Write header
    osm_writer.write_record(&["original_name", "normalized_name"])?;

    // Write data
    for street in osm_streets {
        let normalized = normalize_street_name(&street.street_name);
        osm_writer.write_record(&[&street.street_name, &normalized])?;
    }
    osm_writer.flush()?;

    // Export Statistics Canada ODA data
    let stat_can_oda_filename =
        format!("{}/{}_streets_stat_can_oda.csv", tmp_dir, municipality_code);
    let mut stat_can_oda_writer = Writer::from_path(&stat_can_oda_filename)?;

    // Write header
    stat_can_oda_writer.write_record(&["original_name", "normalized_name"])?;

    // Write data
    for street in stat_can_oda_streets {
        let normalized = normalize_street_name(&street.street_name);
        stat_can_oda_writer.write_record(&[&street.street_name, &normalized])?;
    }
    stat_can_oda_writer.flush()?;

    // Export DGEQ data
    let dgeq_filename = format!("{}/{}_streets_dgeq.csv", tmp_dir, municipality_code);
    let mut dgeq_writer = Writer::from_path(&dgeq_filename)?;

    // Write header
    dgeq_writer.write_record(&["original_name", "normalized_name"])?;

    // Write data
    for street in dgeq_streets {
        let normalized = normalize_street_name(&street.street_name);
        dgeq_writer.write_record(&[&street.street_name, &normalized])?;
    }
    dgeq_writer.flush()?;

    println!("   {} Exported data to CSV files:", "💾".green());
    println!("      • Property Registry: {}", pr_filename.cyan());
    println!("      • Quebec Odonyms: {}", odonym_filename.cyan());
    println!("      • OpenStreetMap: {}", osm_filename.cyan());
    println!(
        "      • Statistics Canada ODA: {}",
        stat_can_oda_filename.cyan()
    );
    println!("      • DGEQ: {}", dgeq_filename.cyan());

    Ok(())
}

/// Fetch street names from all available sources and provide detailed statistics
async fn fetch_all_street_names(municipality_code: i32) -> Result<()> {
    println!();
    println!(
        "{}",
        "🔍 Fetching street names from all sources...".bold().blue()
    );

    // Fetch from Property Registry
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

    // Fetch from Quebec Odonyms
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

    // Fetch from OpenStreetMap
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

    // Fetch from Statistics Canada ODA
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

    // Fetch from DGEQ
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

    // Generate detailed statistics
    println!();
    println!("{}", "📊 Street Name Analysis & Statistics".bold().blue());
    println!("{}", "====================================".blue());

    if property_registry_streets.is_empty()
        && odonym_streets.is_empty()
        && osm_streets.is_empty()
        && stat_can_oda_streets.is_empty()
        && dgeq_streets.is_empty()
    {
        println!("   {} No street names found from any source", "⚠️".yellow());
        return Ok(());
    }

    // Create normalized sets for comparison
    let pr_normalized: HashSet<String> = property_registry_streets
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let odonym_normalized: HashSet<String> = odonym_streets
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let osm_normalized: HashSet<String> = osm_streets
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    let stat_can_oda_normalized: HashSet<String> = stat_can_oda_streets
        .iter()
        .map(|s| normalize_street_name(&s.street_name))
        .collect();

    // Calculate statistics
    let pr_count = pr_normalized.len();
    let odonym_count = odonym_normalized.len();
    let osm_count = osm_normalized.len();
    let stat_can_oda_count = stat_can_oda_normalized.len();

    // Calculate unique streets (present in only one source)
    let pr_only: HashSet<String> = pr_normalized
        .difference(&odonym_normalized)
        .cloned()
        .collect::<HashSet<String>>();
    let pr_unique_from_osm: HashSet<String> =
        pr_only.difference(&osm_normalized).cloned().collect();

    let odonym_only: HashSet<String> = odonym_normalized
        .difference(&pr_normalized)
        .cloned()
        .collect::<HashSet<String>>();
    let odonym_unique_from_osm: HashSet<String> =
        odonym_only.difference(&osm_normalized).cloned().collect();

    let osm_only: HashSet<String> = osm_normalized
        .difference(&pr_normalized)
        .cloned()
        .collect::<HashSet<String>>();
    let osm_unique_from_odonym: HashSet<String> =
        osm_only.difference(&odonym_normalized).cloned().collect();

    // Calculate StatCan ODA unique streets (not in any other source)
    let stat_can_oda_only: HashSet<String> = stat_can_oda_normalized
        .difference(&pr_normalized)
        .cloned()
        .collect::<HashSet<String>>();
    let stat_can_oda_unique_from_odonym: HashSet<String> = stat_can_oda_only
        .difference(&odonym_normalized)
        .cloned()
        .collect();
    let stat_can_oda_unique: HashSet<String> = stat_can_oda_unique_from_odonym
        .difference(&osm_normalized)
        .cloned()
        .collect();

    let pr_unique = pr_unique_from_osm.len();
    let odonym_unique = odonym_unique_from_osm.len();
    let osm_unique = osm_unique_from_odonym.len();
    let stat_can_oda_unique_count = stat_can_oda_unique.len();

    // Display basic counts
    println!("   {} Basic Counts:", "📈".blue());
    println!(
        "      • Property Registry: {} unique street names",
        pr_count.to_string().cyan()
    );
    println!(
        "      • Quebec Odonyms: {} unique street names",
        odonym_count.to_string().cyan()
    );
    println!(
        "      • OpenStreetMap: {} unique street names",
        osm_count.to_string().cyan()
    );
    println!(
        "      • Statistics Canada ODA: {} unique street names",
        stat_can_oda_count.to_string().cyan()
    );
    // Display matching statistics

    if pr_count > 0 || odonym_count > 0 || osm_count > 0 || stat_can_oda_count > 0 {
        // Unique to each source
        println!();
        println!("      {} Unique to each source:", "🎯".cyan());
        if pr_count > 0 {
            println!(
                "         • Only in Property Registry: {} ({:.1}%)",
                pr_unique.to_string().yellow(),
                (pr_unique as f64 / pr_count as f64) * 100.0
            );
        }
        if odonym_count > 0 {
            println!(
                "         • Only in Quebec Odonyms: {} ({:.1}%)",
                odonym_unique.to_string().yellow(),
                (odonym_unique as f64 / odonym_count as f64) * 100.0
            );
        }
        if osm_count > 0 {
            println!(
                "         • Only in OpenStreetMap: {} ({:.1}%)",
                osm_unique.to_string().yellow(),
                (osm_unique as f64 / osm_count as f64) * 100.0
            );
        }
        if stat_can_oda_count > 0 {
            println!(
                "         • Only in Statistics Canada ODA: {} ({:.1}%)",
                stat_can_oda_unique_count.to_string().yellow(),
                (stat_can_oda_unique_count as f64 / stat_can_oda_count as f64) * 100.0
            );
        }
    } else {
        println!("      • Cannot calculate matching statistics (all sources empty)");
    }

    // Export data to CSV files for analysis
    println!();
    if let Err(e) = export_to_csv(
        &property_registry_streets,
        &odonym_streets,
        &osm_streets,
        &stat_can_oda_streets,
        &dgeq_streets,
        municipality_code,
    ) {
        println!(
            "   {} Error exporting CSV files: {}",
            "❌".red(),
            e.to_string().red()
        );
    }

    println!();
    println!("🎉 Street name analysis completed!");

    Ok(())
}

/// Main CLI function for street name validation
pub async fn run_street_name_validation_cli() -> Result<()> {
    println!("{}", "🏘️  Street Name Validation CLI".bold().cyan());
    println!("{}", "================================".cyan());
    println!();

    // Get municipality from user
    let selected_municipality = match get_municipality_input().await {
        Ok(municipality) => municipality,
        Err(e) => {
            eprintln!("{} {}", "❌".red(), e.to_string().red());
            std::process::exit(1);
        }
    };

    // Display selected municipality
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

    // Fetch street names from all sources and show statistics
    if let Err(e) = fetch_all_street_names(selected_municipality.code_int.unwrap()).await {
        eprintln!(
            "{} Error fetching street names: {}",
            "❌".red(),
            e.to_string().red()
        );
        std::process::exit(1);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // Basic whitespace and case normalization
        assert_eq!(normalize_street_name("Rue  de  la  Paix"), "rue de la paix");
        assert_eq!(
            normalize_street_name("  AVENUE PRINCIPALE  "),
            "avenue principale"
        );
        assert_eq!(
            normalize_street_name("Boulevard Saint-Laurent"),
            "boulevard saint-laurent"
        );

        // French diacritics and accents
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

        // Various accented characters
        assert_eq!(normalize_street_name("Café"), "cafe");
        assert_eq!(normalize_street_name("Montréal"), "montreal");
        assert_eq!(normalize_street_name("Québec"), "quebec");
        assert_eq!(normalize_street_name("Rivière"), "riviere");

        // Mixed case with accents and extra spaces
        assert_eq!(
            normalize_street_name("  RUE  DES  CÈDRES  "),
            "rue des cedres"
        );
        assert_eq!(
            normalize_street_name("AVENUE  CÔTE-D'OR"),
            "avenue cote-d'or"
        );

        // Special characters
        assert_eq!(normalize_street_name("Rue Napoléon"), "rue napoleon");
        assert_eq!(normalize_street_name("Place Jérôme"), "place jerome");
    }
}
