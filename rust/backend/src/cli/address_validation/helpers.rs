//! Helper functions for the address validator CLI

use anyhow::Result;
use shared::types::address_validation::{
    AddressValidationResult, StreetValidationSummary, UniqueAddress,
};
use shared::types::combined_streets::CombinedStreet;

use super::canada_post_formatting::format_address_for_canada_post;
use crate::db::combined::address_queries;
use crate::utils::canada_post::CanadaPostClient;

/// Process a single street for address validation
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
        .validate_address_comprehensive(&formatted_address, address.postal_code.as_deref(), street)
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
