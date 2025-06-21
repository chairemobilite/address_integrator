use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::models::{
    AllParsedStreetNamesByDataSource, AllStreetNamesByDataSource,
};
use crate::cli::street_validation::street_processing::process_perfect_matches;
use crate::cli::street_validation::utils::data_aggregation::get_sorted_streets_in_all_sources_and_with_missing_sources;
use crate::cli::street_validation::utils::display::{
    display_municipality_info, display_street_coverage, display_streets_in_all_sources,
    display_streets_missing_from_at_least_one_source,
};

// use dialoguer::{theme::ColorfulTheme, Select};

/// Main CLI function for street name validation
pub async fn run_street_name_validation_cli(stop_at_all_streets: bool) -> Result<()> {
    println!("{}", "\n\n\nStreet Name Validation CLI".bold().cyan());
    println!("{}", "==========================".cyan());
    println!();

    // Get the municipality to validate
    let selected_municipality =
        match super::street_validation::input::municipality::get_municipality_input().await {
            Ok(municipality) => municipality,
            Err(e) => {
                eprintln!("{} {}", "❌".red(), e.to_string().red());
                std::process::exit(1);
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
    let existing_combined_street_data =
        match super::street_validation::persistence::load_municipality_street_data(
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
                super::street_validation::persistence::CombinedStreetData::new()
            }
        };

    // Fetch all street names from all sources root key is data source name, value is a
    // HashMap<normalized street name -> (data source street object, parsed street name object))
    let (all_street_names_by_data_source, all_parsed_street_names_by_data_source): (
        AllStreetNamesByDataSource,
        AllParsedStreetNamesByDataSource,
    ) = match super::street_validation::data_fetcher::fetch_all_street_names_from_sources(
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
        &all_street_names_by_data_source,
        &existing_combined_street_data,
    )?;

    // Find streets present in all sources
    let mut all_normalized_street_names: HashSet<String> = HashSet::new();
    for (_data_source_name, parsed_street_names) in &all_parsed_street_names_by_data_source {
        all_normalized_street_names.extend(parsed_street_names.keys().cloned());
    }

    // Separate streets into those present in all sources and those missing from at least one source
    let (normalized_street_names_in_all_sources, normalized_street_names_missing_sources) =
        get_sorted_streets_in_all_sources_and_with_missing_sources(
            &all_normalized_street_names,
            &all_parsed_street_names_by_data_source,
        );

    // Display streets coverage in data sources:
    display_street_coverage(
        &normalized_street_names_in_all_sources,
        &normalized_street_names_missing_sources,
        &all_normalized_street_names,
    );

    // Display streets present in all sources
    display_streets_in_all_sources(
        &normalized_street_names_in_all_sources,
        &existing_combined_street_data,
    );

    // Display streets missing from at least one source
    display_streets_missing_from_at_least_one_source(
        &normalized_street_names_missing_sources,
        &existing_combined_street_data,
    );

    // Automatic processing for streets in all sources (if stop_at_all_streets is false)
    if !normalized_street_names_in_all_sources.is_empty() && !stop_at_all_streets {
        println!(
            "{} ({} streets)",
            "Processing perfect matches...".bold().green(),
            normalized_street_names_in_all_sources.len()
        );
        process_perfect_matches(
            &normalized_street_names_in_all_sources,
            &all_parsed_street_names_by_data_source,
            &all_street_names_by_data_source,
            municipality_code,
            &existing_combined_street_data,
        )
        .await?;
    }

    // Analyse/validate data and display results and stats
    if let Err(e) = super::street_validation::analysis::analyze_and_display_results(
        &normalized_street_names_in_all_sources,
        &normalized_street_names_missing_sources,
        &all_normalized_street_names,
        &all_street_names_by_data_source,
        &all_parsed_street_names_by_data_source,
        municipality_code,
        stop_at_all_streets,
        &existing_combined_street_data,
    )
    .await
    {
        eprintln!("{} Error analyzing street names: {}", "❌".red(), e);
        std::process::exit(1);
    }

    println!();
    println!("Street name analysis completed!");

    Ok(())
}
