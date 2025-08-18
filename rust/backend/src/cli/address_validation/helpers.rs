//! Helper functions for the address validator CLI

use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm};
use shared::types::address_validation::{
    AddressValidationResult, StreetValidationSummary, UniqueAddress,
};
use shared::types::combined_streets::CombinedStreet;
use std::collections::HashSet;
use std::io;

use super::display::{
    abbreviate_data_sources, display_address_table_with_filtered, format_data_sources_consistent,
};
use colored::*;

use super::canada_post_formatting::format_address_for_canada_post;
use crate::db::combined::address_queries;
use crate::db::combined::combined_addresses_queries;
use crate::utils::canada_post::CanadaPostClient;

/// Check how many addresses would be saved as high-quality (PR + DGEQ + CP)
fn count_addresses_to_save(validation_results: &[AddressValidationResult]) -> usize {
    validation_results
        .iter()
        .filter(|result| {
            result.address.data_sources.contains("Property Registry")
                && result.address.data_sources.contains("DGEQ")
                && result.is_valid_in_canada_post
        })
        .count()
}

/// Ask user for confirmation to save high-quality addresses
async fn confirm_save_addresses(
    street: &CombinedStreet,
    validation_results: &[AddressValidationResult],
) -> Result<bool> {
    let save_count = count_addresses_to_save(validation_results);

    if save_count == 0 {
        // Wait for user to press Enter to continue
        println!("\n   Press Enter to continue to next street...");
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        return Ok(false);
    }

    println!(
        "\n   📋 {} address(es) meet high-quality criteria (PR + DGEQ + CP) and can be saved.",
        save_count
    );

    let theme = ColorfulTheme::default();
    let confirmed = Confirm::with_theme(&theme)
        .with_prompt("Save these validated addresses to combined_addresses table?")
        .default(true)
        .interact()?;

    if !confirmed {
        println!("   ⏭️  Skipping save - continuing to next street...");
        return Ok(false);
    }

    // Proceed with saving using a transaction for the entire street
    println!("    🔄 Saving addresses in a single transaction...");
    match combined_addresses_queries::save_validated_addresses(street, validation_results).await {
        Ok(saved_count) => {
            if saved_count > 0 {
                println!(
                    "    ✅ Successfully saved {} high-quality validated address(es) to combined_addresses (transaction committed)",
                    saved_count
                );
            }
            Ok(true)
        }
        Err(e) => {
            println!(
                "    ⚠️  Error: Failed to save addresses (transaction rolled back): {}",
                e
            );
            Ok(false)
        }
    }
}

/// Process a single street for address validation with optional filtering
pub async fn process_street_validation_with_filter(
    street: &CombinedStreet,
    canada_post_client: &CanadaPostClient,
    municipality_name: &str,
    existing_high_quality_addresses: Option<&HashSet<String>>,
    street_index: usize,
    total_streets: usize,
) -> Result<(StreetValidationSummary, Vec<AddressValidationResult>)> {
    // Fetch all addresses for this street from all data sources
    let mut addresses = address_queries::fetch_addresses_for_street(
        street.municipality_code.unwrap_or(0),
        &street.normalized,
    )
    .await?;

    // Filter out existing high-quality addresses if filtering is enabled
    let filtered_addresses = if let Some(existing_keys) = existing_high_quality_addresses {
        let combined_street_id = street.id.unwrap_or(0);
        let _original_count = addresses.len();
        let (filtered, remaining) = combined_addresses_queries::partition_existing_addresses(
            addresses,
            existing_keys,
            combined_street_id,
        );
        addresses = remaining;
        let filtered_count = filtered.len();

        if filtered_count > 0 {
            println!(
                "    📂 Filtered out {} existing high-quality address(es), {} remaining to validate",
                filtered_count,
                addresses.len()
            );
        }
        filtered
    } else {
        Vec::new()
    };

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
        let result =
            validate_single_address(&address, street, canada_post_client, municipality_name)
                .await?;

        street_summary.add_result(&result);
        validation_results.push(result);
    }

    // Display validation results table for this street
    if !validation_results.is_empty() || !filtered_addresses.is_empty() {
        // Display custom table with filtered addresses
        display_street_header_and_table(
            &street_summary,
            &validation_results,
            &filtered_addresses,
            street_index,
            total_streets,
        );

        // Ask user for confirmation before saving validated addresses (only if there are new addresses)
        if !validation_results.is_empty() {
            confirm_save_addresses(street, &validation_results).await?;
        } else {
            // Only filtered addresses, just wait for Enter
            println!("\n   Press Enter to continue to next street...");
            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
        }
    } else {
        // Show street info even if no addresses found
        println!();
        println!(
            "🏠 [{}/{}] {} - No addresses found",
            street_index,
            total_streets,
            street.corrected.as_deref().unwrap_or("Unknown")
        );

        // Wait for user to press Enter to continue
        println!("\n   Press Enter to continue to next street...");
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
    }

    Ok((street_summary, validation_results))
}

/// Process a single street for address validation (original function without filtering)
pub async fn process_street_validation(
    street: &CombinedStreet,
    canada_post_client: &CanadaPostClient,
    municipality_name: &str,
) -> Result<(StreetValidationSummary, Vec<AddressValidationResult>)> {
    // Fetch all addresses for this street from all data sources
    let addresses = address_queries::fetch_addresses_for_street(
        street.municipality_code.unwrap_or(0),
        &street.normalized,
    )
    .await?;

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
        let result =
            validate_single_address(&address, street, canada_post_client, municipality_name)
                .await?;

        street_summary.add_result(&result);
        validation_results.push(result);
    }

    // Ask user for confirmation before saving validated addresses
    if !validation_results.is_empty() {
        confirm_save_addresses(street, &validation_results).await?;
    } else {
        // Wait for user to press Enter to continue
        println!("\n   Press Enter to continue to next street...");
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
    }

    Ok((street_summary, validation_results))
}

/// Validate a single address with Canada Post
pub async fn validate_single_address(
    address: &UniqueAddress,
    street: &CombinedStreet,
    canada_post_client: &CanadaPostClient,
    municipality_name: &str,
) -> Result<AddressValidationResult> {
    // Format address for Canada Post
    let formatted_address =
        format_address_for_canada_post(street, address, municipality_name).await?;

    // Use comprehensive validation with 100% matching logic
    let validation_result = canada_post_client
        .validate_address_comprehensive(
            &formatted_address,
            address.postal_code.as_deref(),
            street,
            address.civic_number,
            address.civic_number_suffix.as_deref(),
        )
        .await?;

    // Extract the combined response for display
    let canada_post_response = if validation_result.response.combined_response.is_empty() {
        None
    } else {
        Some(validation_result.response.combined_response.clone())
    };

    let is_valid = validation_result.is_valid;

    Ok(AddressValidationResult::new_with_details(
        address.clone(),
        is_valid,
        canada_post_response,
        formatted_address,
        Some(validation_result.validation_details),
    ))
}

/// Count addresses that were found in Canada Post (regardless of validation status)
pub fn count_canada_post_responses(results: &[AddressValidationResult]) -> usize {
    results
        .iter()
        .filter(|r| r.canada_post_response.is_some())
        .count()
}

/// Display street header and table with filtered addresses
fn display_street_header_and_table(
    street_summary: &StreetValidationSummary,
    validation_results: &[AddressValidationResult],
    filtered_addresses: &[UniqueAddress],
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

    let filtered_count = filtered_addresses.len();
    let total_for_street = validation_results.len() + filtered_count;

    println!(
        "   Summary: {} total addresses | {} new to validate | {} already saved | {} found | {} not found | {}% found rate",
        total_for_street.to_string().cyan(),
        validation_results.len().to_string().bright_blue(),
        filtered_count.to_string().bright_cyan(),
        street_summary.valid_in_canada_post.to_string().green(),
        street_summary.invalid_in_canada_post.to_string().red(),
        rate_color
    );

    // Show data sources
    let sources = abbreviate_data_sources(street_summary.data_sources.clone());
    println!(
        "   Data Sources: {}",
        format_data_sources_consistent(&sources)
    );
    println!();

    // Display detailed address table with filtered addresses
    display_address_table_with_filtered(
        validation_results,
        &street_summary.street_name,
        filtered_addresses,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_count_canada_post_responses() {
        // This would need mock data to test properly
        // For now, just ensure the function compiles
        let empty_results: Vec<AddressValidationResult> = vec![];
        let count = count_canada_post_responses(&empty_results);
        assert_eq!(count, 0);
    }
}
