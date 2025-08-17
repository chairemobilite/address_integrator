//! Address validation CLI - main orchestration

use anyhow::Result;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::address_validation::{
    count_canada_post_responses, display_municipality_info, display_overall_validation_summary,
    display_street_validation_results, process_street_validation,
};
use crate::db::combined::queries;
use crate::utils::canada_post::CanadaPostClient;

/// Main CLI function for address validation
pub async fn run_address_validator_cli(
    stop_at_all_addresses: bool,
    municipality_code: Option<i32>,
) -> Result<()> {
    println!("{}", "\n\n\nAddress Validation CLI".bold().cyan());
    println!("{}", "======================".cyan());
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

    // Display municipality information
    display_municipality_info(&selected_municipality, stop_at_all_addresses);

    println!();
    println!("{}", "🔍 Starting Canada Post query process...".cyan());
    println!();

    // Step 1: Fetch combined streets with "keep" action
    println!(
        "{}",
        "📋 Fetching streets with 'keep' validation action...".yellow()
    );
    let combined_streets =
        queries::get_combined_streets_with_keep_action(selected_municipality.code_int.unwrap_or(0))
            .await?;

    println!(
        "   {} Found {} streets to validate",
        "✓".green(),
        combined_streets.len()
    );

    if combined_streets.is_empty() {
        println!(
            "{}",
            "⚠️  No streets found with 'keep' action. Run street validator first.".yellow()
        );
        return Ok(());
    }

    // Step 2: Initialize Canada Post client
    println!("{}", "🇨🇦 Initializing Canada Post API client...".yellow());
    let canada_post_client = CanadaPostClient::new()?;
    println!("   {} Canada Post client ready", "✓".green());

    // Step 3: Process each street
    let pb = ProgressBar::new(combined_streets.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {pos}/{len} streets ({eta})")
            .unwrap()
            .progress_chars("#>-"),
    );

    let mut total_addresses = 0;
    let mut total_valid = 0;
    let total_streets = combined_streets.len();

    println!();
    println!(
        "{}",
        "📊 Processing streets and querying Canada Post..."
            .bold()
            .green()
    );
    println!(
        "{}",
        "================================================".green()
    );

    for (street_index, street) in combined_streets.iter().enumerate() {
        pb.set_message(format!(
            "Processing: {}",
            street.corrected.as_deref().unwrap_or("Unknown")
        ));

        // Process all addresses for this street
        let (street_summary, validation_results) =
            process_street_validation(street, &canada_post_client, &selected_municipality.name)
                .await?;

        if validation_results.is_empty() {
            println!();
            println!(
                "🏠 [{}/{}] {} - No addresses found",
                street_index + 1,
                total_streets,
                street.corrected.as_deref().unwrap_or("Unknown").bold()
            );
            pb.inc(1);
            continue;
        }

        // Update counters
        total_addresses += validation_results.len();
        total_valid += count_canada_post_responses(&validation_results);

        // Display results for this street immediately
        display_street_validation_results(
            &street_summary,
            &validation_results,
            street_index + 1,
            total_streets,
        );

        pb.inc(1);
    }

    pb.finish_with_message("Address validation completed!");

    // Step 4: Display overall summary
    display_overall_validation_summary(total_addresses, total_valid, &selected_municipality.name);

    Ok(())
}
