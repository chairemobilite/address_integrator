//! Address validation CLI - main orchestration

use anyhow::{Context, Result};
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};
use std::collections::HashSet;

use crate::cli::address_validation::{
    display_municipality_info, display_overall_validation_summary, helpers, rqa_first,
};
use crate::cli::street_validation::helpers::{check_start_letter, starts_before};
use crate::cli::street_validation::input::municipality::select_municipality;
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

    let selected_municipality = select_municipality(municipality_code).await?;
    check_start_letter(start_at)?;
    let municipality_code = selected_municipality
        .code_int
        .context("The selected municipality has no code")?;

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

    // Fetch combined streets with "keep" action
    println!(
        "{}",
        "📋 Fetching streets with 'keep' validation action...".yellow()
    );
    let combined_streets =
        streets_crud::get_combined_streets_with_keep_action(municipality_code).await?;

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

    let existing_high_quality_addresses = if stop_at_all_addresses {
        println!(
            "   {} Show-all-addresses mode: Will validate all addresses including existing ones",
            "🔍".cyan()
        );
        None
    } else {
        fetch_existing_high_quality_addresses(municipality_code).await
    };
    let canada_post_client = if use_canada_post {
        Some(init_canada_post_client()?)
    } else {
        println!(
            "   {} Canada Post skipped (not required for this first slice)",
            "✓".green()
        );
        None
    };
    // The progress bar is shown only without the pause after each street
    let pb = (!confirm).then(|| streets_progress_bar(combined_streets.len()));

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
            if starts_before(
                street.specific_normalized.as_deref(),
                &street.normalized,
                start_letter,
            ) {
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

    // Display overall summary
    display_overall_validation_summary(
        total_addresses,
        total_valid,
        &selected_municipality.name,
        use_canada_post,
    );

    let incomplete_count = helpers::get_incomplete_cp_response_count();
    if use_canada_post && incomplete_count > 0 {
        print_incomplete_canada_post_responses(incomplete_count, total_addresses);
    }

    Ok(())
}

/// Existing high-quality addresses of the municipality, skipped by the validation; `None`, after a
/// warning, when they cannot be fetched
async fn fetch_existing_high_quality_addresses(municipality_code: i32) -> Option<HashSet<String>> {
    println!(
        "{}",
        "📊 Fetching existing high-quality addresses to filter out...".yellow()
    );
    match combined_addresses_queries::get_existing_high_quality_addresses_for_municipality(
        municipality_code,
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
}

/// Canada Post client, with the count of incomplete responses reset
fn init_canada_post_client() -> Result<CanadaPostClient> {
    println!("{}", "🇨🇦 Initializing Canada Post API client...".yellow());
    let client = CanadaPostClient::new()?;
    println!("   {} Canada Post client ready", "✓".green());
    helpers::reset_incomplete_cp_response_count();
    Ok(client)
}

/// Progress bar of the validated streets
fn streets_progress_bar(streets_count: usize) -> ProgressBar {
    let pb = ProgressBar::new(streets_count as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {pos}/{len} streets ({eta})")
            .unwrap()
            .progress_chars("#>-"),
    );
    pb
}

/// Print the number of Canada Post responses without municipality or postal information
///
/// * `incomplete_count` - Incomplete responses
/// * `total_addresses` - Addresses sent to Canada Post
fn print_incomplete_canada_post_responses(incomplete_count: usize, total_addresses: usize) {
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
