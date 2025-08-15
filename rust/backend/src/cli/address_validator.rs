use anyhow::Result;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};
use shared::types::address_validation::{AddressValidationResult, StreetValidationSummary};

use crate::db::combined::{address_queries, queries};
use crate::utils::canada_post::CanadaPostClient;
use crate::utils::canada_post_formatting::format_address_for_canada_post;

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

        // Fetch all addresses for this street from all data sources
        let addresses = address_queries::fetch_addresses_for_street(
            street.municipality_code.unwrap_or(0),
            &street.normalized,
        )
        .await?;

        if addresses.is_empty() {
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

        // Create street summary
        let mut street_summary = StreetValidationSummary::new(
            street
                .corrected
                .clone()
                .unwrap_or_else(|| "Unknown".to_string()),
            street.normalized.clone(),
            street.municipality_code.unwrap_or(0),
        );

        // Validate each unique address with Canada Post
        let mut validation_results = Vec::new();

        for address in addresses {
            total_addresses += 1;

            // Format address for Canada Post
            let formatted_address =
                format_address_for_canada_post(&street, &address, &selected_municipality.name)
                    .await?;

            // Use comprehensive validation with 100% matching logic
            let validation_result = canada_post_client
                .validate_address_comprehensive(
                    &formatted_address,
                    address.postal_code.as_deref(),
                    street,
                )
                .await?;

            // Extract the combined response for display
            let canada_post_response = if validation_result.response.combined_response.is_empty() {
                None
            } else {
                Some(validation_result.response.combined_response.clone())
            };

            let is_valid = validation_result.is_valid;

            // Count as "found" if we got a response from Canada Post, count as "valid" if 100% match
            if canada_post_response.is_some() {
                total_valid += 1;
            }

            let result = AddressValidationResult::new_with_details(
                address,
                is_valid,
                canada_post_response,
                formatted_address,
                Some(validation_result.validation_details),
            );

            street_summary.add_result(&result);
            validation_results.push(result);
        }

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

/// Display municipality information and validation settings
fn display_municipality_info(
    municipality: &crate::db::quebec_municipalities::queries::Municipality,
    stop_at_all_addresses: bool,
) {
    println!("{}", "Municipality Information".bold().green());
    println!("{}", "========================".green());
    println!(
        "{}: {}",
        "Municipality ID".bold(),
        municipality.id.to_string().cyan()
    );
    println!(
        "{}: {}",
        "Municipality Code".bold(),
        municipality.code_int.unwrap_or(0).to_string().cyan()
    );
    println!(
        "{}: {}",
        "Municipality Name".bold(),
        municipality.name.cyan()
    );
    println!();
    println!("{}", "Validation Settings".bold().green());
    println!("{}", "===================".green());
    println!(
        "{}: {}",
        "Stop at all addresses".bold(),
        if stop_at_all_addresses {
            "Yes".green()
        } else {
            "No".red()
        }
    );
    if stop_at_all_addresses {
        println!(
            "   {}",
            "Will show prompts for all addresses, including perfect matches".yellow()
        );
    } else {
        println!(
            "   {}",
            "Will auto-process perfect matches without prompts".yellow()
        );
    }
}

/// Display validation results for a single street immediately after processing
fn display_street_validation_results(
    street_summary: &StreetValidationSummary,
    validation_results: &[AddressValidationResult],
    street_index: usize,
    total_streets: usize,
) {
    let rate = street_summary.get_validation_rate() * 100.0;
    let rate_color = if rate >= 90.0 {
        rate.to_string().green()
    } else if rate >= 70.0 {
        rate.to_string().yellow()
    } else {
        rate.to_string().red()
    };

    println!();
    println!(
        "🏠 [{}/{}] {}",
        street_index,
        total_streets,
        street_summary.street_name.bold()
    );
    println!(
        "   Summary: {} addresses | {} found | {} not found | {}% found rate",
        street_summary.total_addresses.to_string().cyan(),
        street_summary.valid_in_canada_post.to_string().green(),
        street_summary.invalid_in_canada_post.to_string().red(),
        rate_color
    );

    // Show data sources
    let sources: Vec<String> = street_summary
        .data_sources
        .iter()
        .map(|s| match s.as_str() {
            "DGEQ" => "DGEQ".to_string(),
            "Property Registry" => "PR".to_string(),
            "Adresses Quebec" => "AQ".to_string(),
            "OSM" => "OSM".to_string(),
            "StatCan ODA" => "ODA".to_string(),
            _ => s.clone(),
        })
        .collect();
    println!("   Data Sources: {}", sources.join(", ").blue());
    println!();

    // Display detailed address table
    display_address_table(validation_results);
}

/// Display overall validation summary at the end
fn display_overall_validation_summary(
    total_addresses: usize,
    total_valid: usize,
    municipality_name: &str,
) {
    let overall_rate = if total_addresses == 0 {
        0.0
    } else {
        (total_valid as f64 / total_addresses as f64) * 100.0
    };

    println!();
    println!("{}", "📊 Overall Canada Post Query Summary".bold().green());
    println!("{}", "===================================".green());
    println!();

    println!("{}: {}", "Municipality".bold(), municipality_name.cyan());
    println!(
        "{}: {}",
        "Total Addresses".bold(),
        total_addresses.to_string().cyan()
    );
    println!(
        "{}: {}",
        "Found in Canada Post".bold(),
        total_valid.to_string().green()
    );
    println!(
        "{}: {}",
        "Not Found in Canada Post".bold(),
        (total_addresses - total_valid).to_string().red()
    );
    println!(
        "{}: {:.1}%",
        "Overall Found Rate".bold(),
        overall_rate.to_string().cyan()
    );

    println!();
    println!("{}", "✅ Canada Post queries completed!".bold().green());

    // Recommendations
    if overall_rate < 70.0 {
        println!();
        println!("{}", "⚠️  Recommendations:".bold().yellow());
        println!("   • Review street names that have low found rates");
        println!("   • Check for formatting issues in address data");
        println!("   • Verify municipality name mapping with Canada Post");
    }
}

/// Display a table of addresses for a street
fn display_address_table(validation_results: &[AddressValidationResult]) {
    if validation_results.is_empty() {
        println!("   No addresses found for this street.");
        return;
    }

    // Table header
    println!(
        "   {:<12} {:<8} {:<8} {:<20} {:<8} {:<45} {:<45} {:<50}",
        "Civic #".bold(),
        "Unit".bold(),
        "Suffix".bold(),
        "Data Sources".bold(),
        "Valid".bold(),
        "Sent to Canada Post".bold(),
        "Canada Post Response".bold(),
        "Validation Details".bold()
    );
    println!("   {}", "─".repeat(200));

    // Sort addresses by civic number for better readability
    let mut sorted_results = validation_results.to_vec();
    sorted_results.sort_by_key(|r| r.address.civic_number);

    // Table rows
    for result in sorted_results {
        let unit_display = result
            .address
            .unit_number
            .map(|u| u.to_string())
            .unwrap_or_else(|| "-".to_string());

        let suffix_display = result
            .address
            .civic_number_suffix
            .as_ref()
            .map(|s| s.as_str())
            .unwrap_or("-");

        let sources: Vec<String> = result
            .address
            .data_sources
            .iter()
            .map(|s| match s.as_str() {
                "DGEQ" => "DGEQ".to_string(),
                "Property Registry" => "PR".to_string(),
                "Adresses Quebec" => "AQ".to_string(),
                "OSM" => "OSM".to_string(),
                "StatCan ODA" => "ODA".to_string(),
                _ => s.clone(),
            })
            .collect();
        let sources_display = if sources.len() > 3 {
            format!("{}+{} more", sources[..2].join(","), sources.len() - 2)
        } else {
            sources.join(",")
        };

        let valid_display = if result.is_valid_in_canada_post {
            "✅".green()
        } else if result.canada_post_response.is_some() {
            "❌".red()
        } else {
            "⚪".white()
        };

        let canada_post_display = result
            .canada_post_response
            .as_deref()
            .unwrap_or("No response")
            .to_string();

        let validation_details_display = result
            .validation_details
            .as_deref()
            .unwrap_or("No validation")
            .to_string();

        let sent_address_display = &result.formatted_address_sent;

        println!(
            "   {:<12} {:<8} {:<8} {:<20} {:<8} {:<45} {:<45} {:<50}",
            result.address.civic_number.to_string().cyan(),
            unit_display.blue(),
            suffix_display.magenta(),
            sources_display.yellow(),
            valid_display,
            sent_address_display.bright_yellow(),
            canada_post_display.green(),
            validation_details_display.bright_blue()
        );
    }

    println!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::quebec_municipalities::queries::Municipality;

    #[test]
    fn test_display_municipality_info_with_stop_at_all_addresses() {
        let municipality = Municipality {
            id: 1,
            code_int: Some(66023),
            name: "Montréal".to_string(),
        };

        // This test mainly ensures the function doesn't panic
        // In a real test environment, you might want to capture output
        display_municipality_info(&municipality, true);
    }

    #[test]
    fn test_display_municipality_info_without_stop_at_all_addresses() {
        let municipality = Municipality {
            id: 2,
            code_int: Some(12345),
            name: "Test Municipality".to_string(),
        };

        // This test mainly ensures the function doesn't panic
        display_municipality_info(&municipality, false);
    }

    #[test]
    fn test_display_municipality_info_with_no_code() {
        let municipality = Municipality {
            id: 3,
            code_int: None,
            name: "No Code Municipality".to_string(),
        };

        // This test mainly ensures the function doesn't panic when code_int is None
        display_municipality_info(&municipality, false);
    }

    // Note: Integration tests for run_address_validator_cli should be placed in the
    // /tests directory since they require database connections. Unit tests here
    // should only test functions that don't require external dependencies.
}
