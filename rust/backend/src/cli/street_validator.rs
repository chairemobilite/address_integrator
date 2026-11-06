use anyhow::{bail, Context, Result};
use colored::*;
use dialoguer::{theme::ColorfulTheme, Confirm};
use std::collections::HashSet;

use crate::cli::import_osm::{import_osm, ImportOsmOptions};
use crate::cli::osm::existing_data::check_existing_osm_data;
use crate::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, CombinedStreetGroup,
};
use crate::cli::street_validation::data_fetcher::fetch_all_streets_from_sources;
use crate::cli::street_validation::export::csv_export::export_to_csv;
use crate::cli::street_validation::helpers::{categorize_normalizeds, NormalizedCategories};
use crate::cli::street_validation::input::municipality::{
    get_municipality_by_code_input, get_municipality_input,
};
use crate::cli::street_validation::street_processing::{
    get_keys_to_check, process_perfect_matches,
};
use crate::cli::street_validation::streets_iteration::{iterate_for_validation, IterationOptions};
use crate::cli::street_validation::utils::display::{
    display_count_of_streets_by_coverage_and_ignored, display_errored_streets,
    display_ignored_streets, display_municipality_info, display_pre_validation_stats,
    display_streets_in_all_sources, display_streets_missing_from_at_least_one_source,
};
use crate::db::combined::completeness::refresh_completeness;
use crate::db::combined::osm_sync_queries::{
    cleanup_obsolete_osm_validations, update_osm_names_in_combined_streets,
};
use crate::db::quebec_municipalities::queries::Municipality;
use crate::db::rqrr::osm_mismatches::get_osm_mismatched_keys;

/// Records per insert of the OSM import, the default of the import-osm CLI
const OSM_IMPORT_BATCH_SIZE: usize = 1000;
/// Timeout in seconds of the Overpass requests of the OSM import, the default of the import-osm CLI
const OSM_IMPORT_TIMEOUT_SECONDS: u64 = 120;

/// Main CLI function for street name validation
///
/// * `stop_at_all_streets` - Also prompt for the streets present in all the sources
/// * `municipality_code` - Municipality to validate, asked when `None`
/// * `start_at` - With `stop_at_all_streets`, first letter of the streets to validate
pub async fn run_street_validator_cli(
    stop_at_all_streets: bool,
    municipality_code: Option<i32>,
    start_at: Option<char>,
) -> Result<()> {
    println!("{}", "\n\n\nStreet Name Validation CLI".bold().cyan());
    println!("{}", "==========================".cyan());
    println!();

    let selected_municipality = select_municipality(municipality_code).await?;
    check_start_at(start_at, stop_at_all_streets)?;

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

    let municipality_code = selected_municipality
        .code_int
        .context("The selected municipality has no code")?;

    let osm_imported = import_osm_if_asked(municipality_code).await?;

    sync_combined_streets_with_osm(municipality_code, osm_imported).await;

    // Load existing combined street data for this municipality, after the OSM sync that changes it
    // (combined streets, street validations and ignored streets)
    let mut existing_combined_group =
        match get_combined_group_for_municipality(municipality_code).await {
            Ok(data) => data,
            Err(e) => {
                eprintln!(
                    "{} Error loading existing street data: {}",
                    "⚠️".yellow(),
                    e.to_string().yellow()
                );
                println!("Continuing with empty street data...");
                CombinedStreetGroup::new(municipality_code)
            }
        };

    // Fetch all street names from all sources root key is data source name, value is a
    // HashMap<normalized street name -> (data source street object, parsed street name object))
    let (all_streets_by_data_source, all_parsed_streets_by_data_source) =
        fetch_all_streets_from_sources(municipality_code)
            .await
            .context("Error fetching street names")?;

    display_pre_validation_stats(&all_streets_by_data_source, &existing_combined_group)?;

    let all_normalizeds: HashSet<String> = all_parsed_streets_by_data_source
        .values()
        .flat_map(|parsed_streets| parsed_streets.keys().cloned())
        .collect();
    let categories = categorize_normalizeds(
        &all_normalizeds,
        &all_parsed_streets_by_data_source,
        &existing_combined_group,
        stop_at_all_streets,
    );
    display_street_lists(&categories, &all_normalizeds, &existing_combined_group);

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
    if !categories.with_all_sources.is_empty() && !stop_at_all_streets {
        process_perfect_matches(
            &categories.with_all_sources,
            &all_parsed_streets_by_data_source,
            &all_streets_by_data_source,
            municipality_code,
            &existing_combined_group,
            &get_osm_mismatched_keys(municipality_code)
                .await?
                .union(
                    &get_keys_to_check(municipality_code, &all_parsed_streets_by_data_source)
                        .await?,
                )
                .cloned()
                .collect(),
        )
        .await?;
    }

    // Analyse/validate data and display results and stats
    iterate_for_validation(
        &categories,
        &all_streets_by_data_source,
        &all_parsed_streets_by_data_source,
        municipality_code,
        &selected_municipality.name,
        &mut existing_combined_group,
        &IterationOptions {
            stop_at_all_streets,
            start_at,
        },
    )
    .await
    .context("Error analyzing street names")?;
    refresh_completeness(municipality_code).await?;

    Ok(())
}

/// Municipality of `municipality_code`, or asked to the user when `None`
async fn select_municipality(municipality_code: Option<i32>) -> Result<Municipality> {
    let Some(code) = municipality_code else {
        return get_municipality_input().await;
    };
    let municipality = get_municipality_by_code_input(code)
        .await
        .with_context(|| format!("Invalid municipality code {code}"))?;
    println!(
        "✅ Using municipality: {} ({})",
        municipality.name.green(),
        code.to_string().yellow()
    );
    Ok(municipality)
}

/// Check the `--start-at` option: a lowercase ASCII letter, only with `--stop-at-all-streets`
fn check_start_at(start_at: Option<char>, stop_at_all_streets: bool) -> Result<()> {
    let Some(start_letter) = start_at else {
        return Ok(());
    };
    if !stop_at_all_streets {
        bail!("The --start-at option can only be used with --stop-at-all-streets");
    }
    if !start_letter.is_ascii_lowercase() {
        bail!(
            "The --start-at option requires a lowercase ASCII letter (a-z), got: '{}'",
            start_letter
        );
    }
    println!(
        "Starting validation at streets beginning with '{}'",
        start_letter.to_string().yellow()
    );
    Ok(())
}

/// Print the command importing the OSM data of the municipality
fn print_osm_import_command(municipality_code: i32) {
    println!(
        "   cargo run --bin import-osm -- --municipality-code {} --streets --addresses",
        municipality_code
    );
}

/// Ask whether to import the OSM streets and addresses of the municipality (proposed when there is
/// none, otherwise to refresh them), and import them
///
/// Returns whether the user asked for the import, even when it failed.
async fn import_osm_if_asked(municipality_code: i32) -> Result<bool> {
    println!();
    println!("{}", "Checking OpenStreetMap data...".cyan());

    let (streets_count, _addresses_count) = match check_existing_osm_data(municipality_code).await {
        Ok(counts) => counts,
        Err(e) => {
            eprintln!(
                "   {} Error checking OSM data: {}",
                "⚠️".yellow(),
                e.to_string().yellow()
            );
            println!("   Continuing with validation...");
            (0, 0) // Assume empty if we can't check
        }
    };

    let (prompt, default) = if streets_count == 0 {
        println!(
            "   {} OpenStreetMap data is empty for municipality {}",
            "⚠️".yellow(),
            municipality_code.to_string().yellow()
        );
        println!("   To get complete validation results, OSM data should be imported.");
        (
            "Would you like to import OpenStreetMap street data for this municipality?",
            true,
        )
    } else {
        println!(
            "   Found {} existing streets in OpenStreetMap data",
            streets_count
        );
        (
            "Would you like to refresh/update the OpenStreetMap street data?",
            false,
        )
    };
    let should_import = Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt(prompt)
        .default(default)
        .interact()?;

    if !should_import {
        println!("   Skipping OpenStreetMap import/update. You can run it manually later:");
        print_osm_import_command(municipality_code);
        return Ok(false);
    }

    println!();
    println!(
        "{}",
        "Importing/updating OpenStreetMap street data...".cyan()
    );
    let import_options = ImportOsmOptions {
        relation_id: None,
        municipality_code: Some(municipality_code),
        geojson_polygon_file: None,
        import_streets: true,
        import_addresses: true,
        batch_size: OSM_IMPORT_BATCH_SIZE,
        dry_run: false,
        truncate: true, // Now uses municipality-specific deletion when municipality_code is provided
        skip_db: false,
        output_file: None,
        timeout: OSM_IMPORT_TIMEOUT_SECONDS,
        yes: false,
    };
    match import_osm(import_options).await {
        Ok(()) => println!(
            "   {} OpenStreetMap data imported/updated successfully!",
            "✓".green()
        ),
        Err(e) => {
            eprintln!(
                "   {} Error importing OpenStreetMap data: {}",
                "❌".red(),
                e.to_string().red()
            );
            println!("   You may need to run the import manually later:");
            print_osm_import_command(municipality_code);
        }
    }
    Ok(true)
}

/// Update the OSM names of the combined streets after an OSM import, and always remove the validations
/// of OSM streets that no longer exist; errors are printed, the validation continues
async fn sync_combined_streets_with_osm(municipality_code: i32, osm_imported: bool) {
    if osm_imported {
        println!();
        println!(
            "{}",
            "Updating OpenStreetMap data in combined streets...".cyan()
        );
        match update_osm_names_in_combined_streets(municipality_code).await {
            Ok((0, 0)) => println!("   {} No OpenStreetMap updates needed", "✓".green()),
            Ok((updated, cleared)) => println!(
                "   {} Updated {} records, cleared {} records",
                "✓".green(),
                updated,
                cleared
            ),
            Err(e) => {
                eprintln!(
                    "   {} Error updating OpenStreetMap data: {}",
                    "⚠️".yellow(),
                    e.to_string().yellow()
                );
                println!("   Continuing with validation...");
            }
        }
    }

    println!();
    println!(
        "{}",
        "Checking for obsolete OSM validation records...".cyan()
    );
    match cleanup_obsolete_osm_validations(municipality_code).await {
        Ok(0) => println!("   {} No obsolete validations found", "✓".green()),
        Ok(deleted_count) => println!(
            "   {} Removed {} obsolete validation record(s)",
            "✓".green(),
            deleted_count
        ),
        Err(e) => {
            eprintln!(
                "   {} Error cleaning up validations: {}",
                "⚠️".yellow(),
                e.to_string().yellow()
            );
            println!("   Continuing with validation...");
        }
    }
}

/// Print the counts of streets by coverage of the sources, then the lists of streets in all the
/// sources, missing from a source, ignored and errored
fn display_street_lists(
    categories: &NormalizedCategories,
    all_normalizeds: &HashSet<String>,
    existing_combined_group: &CombinedStreetGroup,
) {
    let NormalizedCategories {
        to_ignore,
        with_all_sources,
        with_missing_sources,
        with_existing_combined,
        ..
    } = categories;
    display_count_of_streets_by_coverage_and_ignored(
        with_all_sources,
        with_missing_sources,
        to_ignore,
        all_normalizeds,
    );
    display_streets_in_all_sources(with_all_sources, with_existing_combined);
    display_streets_missing_from_at_least_one_source(with_missing_sources, with_existing_combined);
    display_ignored_streets(to_ignore);

    let errored: HashSet<String> = existing_combined_group
        .combined_streets_by_normalized
        .iter()
        .filter(|(_, street)| street.is_errored)
        .map(|(normalized, _)| normalized.clone())
        .collect();
    display_errored_streets(&errored);
}
