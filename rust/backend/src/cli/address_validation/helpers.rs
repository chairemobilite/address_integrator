//! Helper functions for the address validator CLI

use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm};
use shared::types::address_validation::{
    save_criteria_label, AddressValidationResult, UniqueAddress,
};
use shared::types::combined_streets::CombinedStreet;

use super::canada_post_formatting::format_address_for_canada_post;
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
