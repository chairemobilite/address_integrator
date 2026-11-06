//! Address validation CLI - main orchestration

use anyhow::Result;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::address_validation::{
    display_municipality_info, display_overall_validation_summary, helpers, rqa_first,
};
use crate::db::combined::combined_addresses_queries;
use crate::db::combined::streets_crud;
use crate::utils::canada_post::CanadaPostClient;

/// Main CLI function for address validation
pub async fn run_address_validator_cli(
    stop_at_all_addresses: bool,
    municipality_code: Option<i32>,
    start_at: Option<char>,
    confirm: bool,
    use_canada_post: bool,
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

    // Validate start_at parameter
    if let Some(start_letter) = start_at {
        if !start_letter.is_ascii_lowercase() {
            eprintln!(
                "{} The --start-at option requires a lowercase ASCII letter (a-z), got: '{}'",
                "❌".red(),
                start_letter
            );
            std::process::exit(1);
        }

        println!(
            "Starting validation at streets beginning with '{}'",
            start_letter.to_string().yellow()
        );
    }

    // Display municipality information
    display_municipality_info(
        &selected_municipality,
        stop_at_all_addresses,
        use_canada_post,
    );

    println!();
    println!(
        "{}",
        "🔍 RQA-first matching: unitless uniques, save on exact entrance-aligned PR (other sources informational)...".cyan()
    );
    println!();

    // Step 1: Fetch combined streets with "keep" action
    println!(
        "{}",
        "📋 Fetching streets with 'keep' validation action...".yellow()
    );
    let combined_streets = streets_crud::get_combined_streets_with_keep_action(
        selected_municipality.code_int.unwrap_or(0),
    )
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

    // Step 2: Fetch existing high-quality addresses (unless showing all addresses)
    let existing_high_quality_addresses = if !stop_at_all_addresses {
        println!(
            "{}",
            "📊 Fetching existing high-quality addresses to filter out...".yellow()
        );

        match combined_addresses_queries::get_existing_high_quality_addresses_for_municipality(
            selected_municipality.code_int.unwrap_or(0),
        )
        .await
        {
            Ok(addresses) => {
                println!(
                    "   {} Found {} existing high-quality addresses (will be skipped)",
                    "✓".green(),
                    addresses.len()
                );
                Some(addresses)
            }
            Err(e) => {
                println!(
                    "   {} Warning: Could not fetch existing addresses ({}), proceeding without filtering",
                    "⚠️".yellow(),
                    e
                );
                None
            }
        }
    } else {
        println!(
            "   {} Show-all-addresses mode: Will validate all addresses including existing ones",
            "🔍".cyan()
        );
        None
    };

    let canada_post_client = if use_canada_post {
        println!("{}", "🇨🇦 Initializing Canada Post API client...".yellow());
        let client = CanadaPostClient::new()?;
        println!("   {} Canada Post client ready", "✓".green());
        helpers::reset_incomplete_cp_response_count();
        Some(client)
    } else {
        println!(
            "   {} Canada Post skipped (not required for this first slice)",
            "✓".green()
        );
        None
    };

    let pb = if confirm {
        None
    } else {
        let pb = ProgressBar::new(combined_streets.len() as u64);
        pb.set_style(
            ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {pos}/{len} streets ({eta})")
                .unwrap()
                .progress_chars("#>-"),
        );
        Some(pb)
    };

    let mut total_addresses = 0;
    let mut total_valid = 0;
    let total_streets = combined_streets.len();

    println!();
    println!(
        "{}",
        "📊 Processing kept streets from RQA...".bold().green()
    );
    println!(
        "{}",
        "================================================".green()
    );

    for (street_index, street) in combined_streets.iter().enumerate() {
        if let Some(pb) = &pb {
            pb.set_message(format!(
                "Processing: {}",
                street.corrected.as_deref().unwrap_or("Unknown")
            ));
        }

        // Skip streets before start_at letter if specified
        if let Some(start_letter) = start_at {
            // Get the specific part of the street name to check (similar to street validation)
            let first_char = if let Some(specific_normalized) = &street.specific_normalized {
                specific_normalized.chars().next().unwrap_or('z')
            } else {
                // Fallback to normalized name if no specific part found
                street.normalized.chars().next().unwrap_or('z')
            };

            if first_char < start_letter {
                if let Some(pb) = &pb {
                    pb.inc(1);
                }
                continue;
            }
        }

        // Process all addresses for this street
        let (street_summary, _validation_results) = rqa_first::process_street_rqa_first(
            street,
            canada_post_client.as_ref(),
            &selected_municipality.name,
            existing_high_quality_addresses.as_ref(),
            street_index + 1,
            total_streets,
            confirm,
        )
        .await?;

        total_addresses += street_summary.total_addresses;
        // Found in Canada Post, or with a postal code of a source, as in the overall summary
        total_valid += if use_canada_post {
            street_summary.valid_in_canada_post
        } else {
            street_summary.with_source_postal
        };

        if let Some(pb) = &pb {
            pb.inc(1);
        }
    }

    if let Some(pb) = pb {
        pb.finish_with_message("Address validation completed!");
    }

    // Step 4: Display overall summary
    display_overall_validation_summary(
        total_addresses,
        total_valid,
        &selected_municipality.name,
        use_canada_post,
    );

    let incomplete_count = helpers::get_incomplete_cp_response_count();
    if use_canada_post && incomplete_count > 0 {
        println!("\n{}", "📊 Canada Post Response Summary".cyan());
        println!(
            "   {} {} incomplete Canada Post responses detected (missing municipality/postal info)",
            "⚠️".yellow(),
            incomplete_count
        );
        println!(
            "   {} This appears to be a temporary Canada Post API issue affecting ~{:.1}% of responses",
            "ℹ️".blue(),
            (incomplete_count as f64 / total_addresses as f64) * 100.0
        );
        println!(
            "   {} The responses still contain street addresses, just missing description details",
            "ℹ️".blue()
        );
    }

    Ok(())
}
