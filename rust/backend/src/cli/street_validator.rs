use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::export::csv_export::export_to_csv;
use crate::cli::street_validation::helpers::categorize_normalizeds;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::street_processing::process_perfect_matches;
use crate::cli::street_validation::utils::display::{
    display_count_of_streets_by_coverage_and_ignored, display_errored_streets,
    display_ignored_streets, display_municipality_info, display_streets_in_all_sources,
    display_streets_missing_from_at_least_one_source,
};

// use dialoguer::{theme::ColorfulTheme, Select};

/// Main CLI function for street name validation
pub async fn run_street_validator_cli(
    stop_at_all_streets: bool,
    municipality_code: Option<i32>,
) -> Result<()> {
    println!("{}", "\n\n\nStreet Name Validation CLI".bold().cyan());
    println!("{}", "==========================".cyan());
    println!();

    // Get the municipality to validate
    let selected_municipality = if let Some(code) = municipality_code {
        // Use provided municipality code
        match super::street_validation::input::municipality::get_municipality_by_code_input(code)
            .await
        {
            Ok(municipality) => {
                println!(
                    "✅ Using municipality: {} ({})",
                    municipality.name.green(),
                    code.to_string().yellow()
                );
                municipality
            }
            Err(e) => {
                eprintln!(
                    "{} Invalid municipality code {}: {}",
                    "❌".red(),
                    code.to_string().yellow(),
                    e.to_string().red()
                );
                std::process::exit(1);
            }
        }
    } else {
        // Ask for municipality interactively
        match super::street_validation::input::municipality::get_municipality_input().await {
            Ok(municipality) => municipality,
            Err(e) => {
                eprintln!("{} {}", "❌".red(), e.to_string().red());
                std::process::exit(1);
            }
        }
    };

    // If stop_at_all_streets wasn't provided via command line, ask the user interactively
    // Uncomment if you want to ask the user for stop_at_all_streets flag at launch
    // instead of using the default value from the command line
    // Also uncomment "use dialoguer::{theme::ColorfulTheme, Select};" above
    /* let stop_at_all_streets = if stop_at_all_streets {
        true
    } else {
        let theme = ColorfulTheme::default();
        Select::with_theme(&theme)
            .with_prompt("Show all streets in prompts (including perfect matches)?")
            .items(&["No (default)", "Yes"])
            .default(0)
            .interact()?
            == 1
    };*/

    display_municipality_info(&selected_municipality, stop_at_all_streets);

    // Load existing combined street data for this municipality
    // (combined streets, street validations and ignored streets)
    let municipality_code = selected_municipality.code_int.unwrap();
    let mut existing_combined_group =
        match super::street_validation::combine_data_manager::get_combined_group_for_municipality(
            municipality_code,
        )
        .await
        {
            Ok(data) => data,
            Err(e) => {
                eprintln!(
                    "{} Error loading existing street data: {}",
                    "⚠️".yellow(),
                    e.to_string().yellow()
                );
                println!("Continuing with empty street data...");
                super::street_validation::combine_data_manager::CombinedStreetGroup::new(
                    municipality_code,
                )
            }
        };

    // Fetch all street names from all sources root key is data source name, value is a
    // HashMap<normalized street name -> (data source street object, parsed street name object))
    let (all_streets_by_data_source, all_parsed_streets_by_data_source): (
        AllStreetsByDataSource,
        AllParsedStreetsByDataSource,
    ) = match super::street_validation::data_fetcher::fetch_all_streets_from_sources(
        municipality_code,
    )
    .await
    {
        Ok(data) => data,
        Err(e) => {
            eprintln!("{} Error fetching street names: {}", "❌".red(), e);
            std::process::exit(1);
        }
    };

    // Display pre-validation stats
    super::street_validation::utils::display::display_pre_validation_stats(
        &all_streets_by_data_source,
        &existing_combined_group,
    )?;

    // Find streets present in all sources
    let mut all_normalizeds: HashSet<String> = HashSet::new();
    for (_data_source_name, parsed_streets) in &all_parsed_streets_by_data_source {
        all_normalizeds.extend(parsed_streets.keys().cloned());
    }

    // Check if Statistics Canada ODA data is empty for this municipality
    let stat_can_oda_is_empty = all_parsed_streets_by_data_source
        .get("Statistics Canada ODA")
        .map(|streets| streets.is_empty())
        .unwrap_or(true);

    if stat_can_oda_is_empty {
        println!(
            "   Statistics Canada ODA data is empty for this municipality - excluding from 'all sources' check",
        );
    }

    // Categorize streets into different sets
    let (
        normalizeds_to_ignore,
        normalizeds_to_iterate,
        normalizeds_to_match_with,
        normalizeds_with_all_sources,
        normalizeds_with_missing_sources,
        normalizeds_with_existing_combined,
    ) = categorize_normalizeds(
        &all_normalizeds,
        &all_parsed_streets_by_data_source,
        &existing_combined_group,
        stop_at_all_streets,
        stat_can_oda_is_empty, // exclude empty sources from "all sources" check
    );

    // Display count of streets by coverage in data sources + count of ignored streets:
    display_count_of_streets_by_coverage_and_ignored(
        &normalizeds_with_all_sources,
        &normalizeds_with_missing_sources,
        &normalizeds_to_ignore,
        &all_normalizeds,
    );

    // Display all normalized street names present in all sources
    display_streets_in_all_sources(
        &normalizeds_with_all_sources,
        &normalizeds_with_existing_combined,
    );

    // Display all normalized street names missing from at least one source
    display_streets_missing_from_at_least_one_source(
        &normalizeds_with_missing_sources,
        &normalizeds_with_existing_combined,
    );

    // Display all normalized street names that are ignored
    display_ignored_streets(&normalizeds_to_ignore);

    // Get errored streets for display
    let normalizeds_errored: HashSet<String> = existing_combined_group
        .combined_streets_by_normalized
        .iter()
        .filter(|(_, street)| street.is_errored)
        .map(|(normalized, _)| normalized.clone())
        .collect();

    // Display all normalized street names that are errored
    display_errored_streets(&normalizeds_errored);

    // Export input data to CSV files (one file per data source)
    println!();
    if let Err(e) = export_to_csv(
        &all_parsed_streets_by_data_source,
        &all_streets_by_data_source,
        municipality_code,
    ) {
        println!(
            "   {} Error exporting CSV files: {}",
            "❌".red(),
            e.to_string().red()
        );
    }

    // Automatic processing for streets in all sources (if stop_at_all_streets is false)
    println!();
    if !normalizeds_with_all_sources.is_empty() && !stop_at_all_streets {
        process_perfect_matches(
            &normalizeds_with_all_sources,
            &all_parsed_streets_by_data_source,
            &all_streets_by_data_source,
            municipality_code,
            &existing_combined_group,
        )
        .await?;
    }

    // Analyse/validate data and display results and stats
    if let Err(e) = super::street_validation::streets_iteration::iterate_for_validation(
        &normalizeds_to_ignore,
        &normalizeds_to_iterate,
        &normalizeds_to_match_with,
        &normalizeds_with_all_sources,
        &normalizeds_with_missing_sources,
        &normalizeds_with_existing_combined,
        &all_normalizeds,
        &all_streets_by_data_source,
        &all_parsed_streets_by_data_source,
        municipality_code,
        &selected_municipality.name,
        &mut existing_combined_group,
        stop_at_all_streets,
        stat_can_oda_is_empty, // exclude empty sources from "all sources" check
    )
    .await
    {
        eprintln!("{} Error analyzing street names: {}", "❌".red(), e);
        std::process::exit(1);
    }

    Ok(())
}
