//! Helper functions for the address validator CLI

use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm};
use futures;
use shared::types::address_validation::{
    save_criteria_label, AddressValidationResult, StreetValidationSummary, UniqueAddress,
};
use shared::types::combined_streets::CombinedStreet;
use std::collections::HashSet;

use super::display::{
    abbreviate_data_sources, display_address_table_with_filtered, format_data_sources_consistent,
};
use colored::*;

use super::canada_post_formatting::format_address_for_canada_post;
use crate::db::combined::address_queries;
use crate::db::combined::combined_addresses_queries;
use crate::utils::canada_post::CanadaPostClient;

fn count_addresses_to_save(
    validation_results: &[AddressValidationResult],
    require_canada_post: bool,
) -> usize {
    validation_results
        .iter()
        .filter(|result| {
            result
                .address
                .meets_save_criteria(require_canada_post, result.is_valid_in_canada_post)
        })
        .count()
}

/// Disabled while the first slice auto-saves all-source RQA matches.
#[allow(dead_code)]
async fn confirm_save_addresses(
    street: &CombinedStreet,
    validation_results: &[AddressValidationResult],
    confirm: bool,
    require_canada_post: bool,
) -> Result<bool> {
    let save_count = count_addresses_to_save(validation_results, require_canada_post);

    if save_count == 0 {
        println!("   ℹ️  No addresses from current validation meet save criteria. Continuing...");
        return Ok(false);
    }

    println!(
        "\n   📋 {} address(es) meet high-quality criteria ({}) and can be saved.",
        save_count,
        save_criteria_label(require_canada_post)
    );

    let confirmed = if confirm {
        let theme = ColorfulTheme::default();
        let user_confirmed = Confirm::with_theme(&theme)
            .with_prompt("Save these validated addresses to combined_addresses table?")
            .default(true)
            .interact()?;

        if !user_confirmed {
            println!("   ⏭️  Skipping save - continuing to next street...");
            return Ok(false);
        }
        true
    } else {
        // Auto-confirm when confirm=false
        println!("   🔄 Auto-saving (confirmation disabled)...");
        true
    };

    if !confirmed {
        return Ok(false);
    }

    // Proceed with saving using a transaction for the entire street
    println!("    🔄 Saving addresses in a single transaction...");
    match combined_addresses_queries::save_validated_addresses(
        street,
        validation_results,
        require_canada_post,
    )
    .await
    {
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

/// Disabled: previous Canada Post / confirm flow. First slice uses rqa_first.
#[allow(dead_code)]
pub async fn process_street_validation_with_filter(
    street: &CombinedStreet,
    canada_post_client: Option<&CanadaPostClient>,
    municipality_name: &str,
    existing_high_quality_addresses: Option<&HashSet<String>>,
    street_index: usize,
    total_streets: usize,
    confirm: bool,
) -> Result<(StreetValidationSummary, Vec<AddressValidationResult>)> {
    let require_canada_post = canada_post_client.is_some();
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

    let mut validation_results = Vec::new();
    let total_addresses = addresses.len();

    if let Some(canada_post_client) = canada_post_client {
        const CHUNK_SIZE: usize = 10;
        let total_chunks = (total_addresses + CHUNK_SIZE - 1) / CHUNK_SIZE;

        if total_addresses > 0 {
            println!(
                "    🔍 Validating {} addresses with Canada Post (in {} chunks of {})...",
                total_addresses, total_chunks, CHUNK_SIZE
            );
        }

        for (chunk_index, chunk) in addresses.chunks(CHUNK_SIZE).enumerate() {
            let mut chunk_futures = Vec::new();

            if total_chunks > 1 {
                print!(
                    "    📡 Processing chunk {}/{} ({} addresses)... ",
                    chunk_index + 1,
                    total_chunks,
                    chunk.len()
                );
                use std::io::{self, Write};
                io::stdout().flush().unwrap();
            }

            for address in chunk {
                chunk_futures.push(validate_single_address(
                    address,
                    street,
                    canada_post_client,
                    municipality_name,
                ));
            }

            let chunk_results = futures::future::try_join_all(chunk_futures).await?;

            for result in chunk_results {
                street_summary.add_result(&result);
                validation_results.push(result);
            }

            if total_chunks > 1 {
                println!("✅");
            }
        }

        if total_addresses > 0 {
            println!(
                "    ✅ Canada Post validation completed for {} addresses",
                total_addresses
            );
        }
    } else {
        if total_addresses > 0 {
            println!(
                "    📬 Using RQA/DGEQ postal codes for {} addresses (Canada Post disabled)",
                total_addresses
            );
        }

        for address in addresses {
            let result = AddressValidationResult::new(address, false, None, String::new());
            street_summary.add_result(&result);
            validation_results.push(result);
        }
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
            require_canada_post,
        );

        if !validation_results.is_empty() {
            confirm_save_addresses(
                street,
                &validation_results,
                confirm,
                require_canada_post,
            )
            .await?;
        } else if !filtered_addresses.is_empty() {
            // Only filtered addresses - all addresses already saved, skip automatically
            println!("   ✅ All addresses for this street already validated and saved. Continuing automatically...");
        } else {
            // No addresses at all - continue automatically
            println!("   No addresses found for this street. Continuing...");
        }
    } else {
        // Show street info even if no addresses found - continue automatically
        println!();
        println!(
            "[{}/{}] {} - No addresses found. Continuing...",
            street_index,
            total_streets,
            street.corrected.as_deref().unwrap_or("Unknown")
        );
    }

    Ok((street_summary, validation_results))
}

/// Disabled while the first address-validator slice is RQA-first.
#[allow(dead_code)]
pub async fn process_street_validation_resave_mode(
    street: &CombinedStreet,
    _municipality_name: &str,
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

    // In resave mode, we want to process ALL addresses (including existing ones) to fix missing PR foreign keys
    // But we'll still show filtered addresses separately for user information
    let _filtered_addresses = if let Some(existing_keys) = existing_high_quality_addresses {
        let combined_street_id = street.id.unwrap_or(0);
        let _original_count = addresses.len();
        let (filtered, remaining) = combined_addresses_queries::partition_existing_addresses(
            addresses,
            existing_keys,
            combined_street_id,
        );

        // In resave mode, combine both filtered and remaining addresses for processing
        addresses = filtered.clone();
        addresses.extend(remaining);

        let filtered_count = filtered.len();
        if filtered_count > 0 {
            println!(
                "    🔄 Re-processing {} existing address(es) to fix missing PR foreign keys",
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

    println!(
        "\n📍 {} ({}/{}) - {} addresses to re-process",
        street.corrected.as_deref().unwrap_or("Unknown"),
        street_index,
        total_streets,
        addresses.len()
    );

    // Process addresses without Canada Post validation but include all PR foreign keys
    let mut validation_results = Vec::new();

    // Count addresses with PR foreign keys BEFORE processing
    let addresses_with_pr_fks: Vec<_> = addresses
        .iter()
        .filter(|addr| !addr.pr_address_ids.is_empty() || !addr.pr_id_provincs.is_empty())
        .collect();

    println!(
        "    📊 Found {} addresses with PR foreign keys",
        addresses_with_pr_fks.len()
    );

    for address in &addresses {
        // Create a validation result with the address (which already has PR foreign keys from fetch_addresses_for_street)
        let result = AddressValidationResult::new(
            address.clone(),
            false, // Skip Canada Post validation in resave mode
            None,
            "resave-mode".to_string(), // Placeholder for formatted address
        );

        street_summary.add_result(&result);
        validation_results.push(result);
    }

    // Auto-save all addresses that have PR matches (skip user confirmation)
    let pr_matched_addresses: Vec<_> = validation_results
        .iter()
        .filter(|result| result.address.data_sources.contains("Property Registry"))
        .collect();

    if !pr_matched_addresses.is_empty() {
        println!(
            "    💾 Auto-saving {} PR-matched addresses (resave mode)",
            pr_matched_addresses.len()
        );

        // Save addresses that have PR matches - this will populate the join tables!
        let pr_results: Vec<AddressValidationResult> =
            pr_matched_addresses.into_iter().cloned().collect();
        match save_pr_matched_addresses_resave_mode(street, &pr_results).await {
            Ok(saved_count) => {
                println!(
                    "    ✅ Saved {} addresses to combined_addresses table",
                    saved_count
                );

                // Count and report foreign keys that were saved
                let total_pr_address_ids: usize = pr_results
                    .iter()
                    .map(|r| r.address.pr_address_ids.len())
                    .sum();
                let total_pr_id_provincs: usize = pr_results
                    .iter()
                    .map(|r| r.address.pr_id_provincs.len())
                    .sum();

                println!(
                    "    📋 Saved {} PR address IDs and {} PR id_provincs to join tables",
                    total_pr_address_ids, total_pr_id_provincs
                );
            }
            Err(e) => {
                println!("    ❌ Error saving addresses: {}", e);
            }
        }
    } else {
        println!("    ⚠️  No PR-matched addresses found for this street");
    }

    Ok((street_summary, validation_results))
}

/// Save addresses that have PR matches in resave mode (skip Canada Post requirement)
async fn save_pr_matched_addresses_resave_mode(
    street: &CombinedStreet,
    validation_results: &[AddressValidationResult],
) -> Result<usize> {
    use crate::db::combined::combined_addresses_queries;
    use crate::db::get_shared_pool;
    use shared::types::combined_addresses::CombinedAddress;

    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    let mut saved_count = 0;

    // Get the combined street ID
    let combined_street_id = match street.id {
        Some(id) => id,
        None => {
            println!("   ⚠️  Warning: Combined street has no ID, cannot save addresses");
            return Ok(0);
        }
    };

    for result in validation_results {
        // In resave mode, only require PR match (not DGEQ + CP)
        if result.address.data_sources.contains("Property Registry") {
            let combined_address = CombinedAddress::from_validation_result(
                combined_street_id,
                &result.address,
                None, // No Canada Post response in resave mode
            );

            match combined_addresses_queries::insert_combined_address_with_transaction(
                &combined_address,
                &mut transaction,
            )
            .await
            {
                Ok(address_id) => {
                    println!(
                        "      ✅ Saved PR address: {} {} (ID: {})",
                        result.address.civic_number,
                        result
                            .address
                            .unit_number
                            .map(|u| format!("Unit {}", u))
                            .unwrap_or_else(|| "".to_string()),
                        address_id
                    );
                    saved_count += 1;
                }
                Err(e) => {
                    println!(
                        "      ⚠️  Failed to save address {} {}: {}",
                        result.address.civic_number,
                        result
                            .address
                            .unit_number
                            .map(|u| format!("Unit {}", u))
                            .unwrap_or_else(|| "".to_string()),
                        e
                    );
                }
            }
        }
    }

    transaction.commit().await?;
    Ok(saved_count)
}

/// Disabled while the first address-validator slice is RQA-first.
#[allow(dead_code)]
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

    // Validate each unique address with Canada Post (in parallel for better performance)
    let mut validation_results = Vec::new();

    // Process addresses in chunks to avoid overwhelming Canada Post API
    const CHUNK_SIZE: usize = 10; // Adjust based on API rate limits

    for chunk in addresses.chunks(CHUNK_SIZE) {
        let mut chunk_futures = Vec::new();

        for address in chunk {
            let future =
                validate_single_address(address, street, canada_post_client, municipality_name);
            chunk_futures.push(future);
        }

        // Wait for all addresses in this chunk to complete
        let chunk_results = futures::future::try_join_all(chunk_futures).await?;

        for result in chunk_results {
            street_summary.add_result(&result);
            validation_results.push(result);
        }
    }

    // Ask user for confirmation before saving validated addresses
    if !validation_results.is_empty() {
        confirm_save_addresses(street, &validation_results, true, true).await?;
    } else {
        // No validation results - continue automatically (addresses might be filtered or none found)
        println!("   No new addresses to validate for this street. Continuing...");
    }

    Ok((street_summary, validation_results))
}

/// Count of incomplete Canada Post responses encountered during validation
static INCOMPLETE_CP_RESPONSES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// Get the count of incomplete Canada Post responses
pub fn get_incomplete_cp_response_count() -> usize {
    INCOMPLETE_CP_RESPONSES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Reset the incomplete response counter
pub fn reset_incomplete_cp_response_count() {
    INCOMPLETE_CP_RESPONSES.store(0, std::sync::atomic::Ordering::Relaxed);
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
            address.unit_number,
        )
        .await?;

    // Extract the combined response for display
    let canada_post_response = if validation_result.response.combined_response.is_empty() {
        None
    } else {
        Some(validation_result.response.combined_response.clone())
    };

    // Check if Canada Post response appears incomplete and track it
    if let Some(cp_response) = &canada_post_response {
        // Check if response has street address but is missing municipality/postal info (no commas or QC)
        if !cp_response.contains(",") || !cp_response.contains("QC") {
            INCOMPLETE_CP_RESPONSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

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
    require_canada_post: bool,
) {
    let rate = if require_canada_post {
        street_summary.get_validation_rate() * 100.0
    } else {
        street_summary.get_source_postal_rate() * 100.0
    };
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

    if require_canada_post {
        println!(
            "   Summary: {} total addresses | {} new to validate | {} already saved | {} found | {} not found | {}% found rate",
            total_for_street.to_string().cyan(),
            validation_results.len().to_string().bright_blue(),
            filtered_count.to_string().bright_cyan(),
            street_summary.valid_in_canada_post.to_string().green(),
            street_summary.invalid_in_canada_post.to_string().red(),
            rate_color
        );
    } else {
        println!(
            "   Summary: {} total addresses | {} new | {} already saved | {} with postal | {} without postal | {}% postal rate",
            total_for_street.to_string().cyan(),
            validation_results.len().to_string().bright_blue(),
            filtered_count.to_string().bright_cyan(),
            street_summary.with_source_postal.to_string().green(),
            street_summary.without_source_postal.to_string().red(),
            rate_color
        );
    }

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
        require_canada_post,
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
