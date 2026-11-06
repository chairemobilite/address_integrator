//! Validation of an address against the Canada Post response: street name, civic number and
//! postal code

use super::*;

impl CanadaPostClient {
    /// Comprehensive address validation with 100% matching logic
    /// Extracts street name from Canada Post response, normalizes it, and compares postal codes and civic numbers
    pub async fn validate_address_comprehensive(
        &self,
        formatted_address: &str,
        input_postal_code: Option<&str>,
        combined_street: &CombinedStreet,
        input_civic_number: i32,
        input_civic_suffix: Option<&str>,
        input_unit_number: Option<i32>,
    ) -> Result<CanadaPostValidationResult> {
        // First, check cache for existing response
        let cached_response = crate::db::combined::canada_post_cache_queries::get_cached_response(
            formatted_address,
            input_civic_number,
            input_civic_suffix,
        )
        .await?;

        // Cache entry of a fresh API call, saved once the validation result is known
        let mut new_cache_entry = None;
        let (response, _api_call_time_ms) = if let Some(cached) = cached_response {
            // Use cached response
            let combined_response = if cached.api_success {
                cached
                    .cp_response_text
                    .clone()
                    .unwrap_or_else(|| "No response".to_string())
            } else {
                cached
                    .api_error_message
                    .clone()
                    .unwrap_or_else(|| "API Error".to_string())
            };

            let cached_response = CanadaPostAddressResponse {
                street_address: cached.cp_response_text,
                full_description: cached.cp_response_description,
                municipality: cached.cp_municipality,
                province: cached.cp_province,
                postal_code: cached.cp_postal_code,
                combined_response,
            };
            (cached_response, cached.api_response_time_ms)
        } else {
            // Make API call and cache the result
            let start = Instant::now();
            let api_response = self.validate_address_enhanced(formatted_address).await;
            let api_call_duration = start.elapsed();
            let api_call_time_ms = Some(api_call_duration.as_millis() as i32);

            match api_response {
                Ok(response) => {
                    // Extract civic number and suffix from the response for caching
                    let (cp_civic_number, cp_civic_suffix) =
                        if let Some(street_address) = &response.street_address {
                            extract_civic_components_for_cache(street_address)
                        } else {
                            (None, None)
                        };

                    // Create cache entry for successful response
                    let cache_entry = CanadaPostCacheEntry {
                        cp_response_text: response.street_address.clone(),
                        cp_response_description: response.full_description.clone(),
                        is_valid_match: false, // Set below, after the validation
                        cp_civic_number,
                        cp_civic_suffix,
                        cp_postal_code: response.postal_code.clone(),
                        cp_municipality: response.municipality.clone(),
                        cp_province: response.province.clone(),
                        api_success: true,
                        ..CanadaPostCacheEntry::for_input(
                            formatted_address.to_string(),
                            input_postal_code.map(|s| s.to_string()),
                            input_civic_number,
                            input_civic_suffix.map(|s| s.to_string()),
                            api_call_time_ms,
                        )
                    };

                    new_cache_entry = Some(cache_entry);
                    (response, api_call_time_ms)
                }
                Err(e) => {
                    // Create cache entry for failed response
                    let cache_entry = CanadaPostCacheEntry::from_failed_response(
                        formatted_address.to_string(),
                        input_postal_code.map(|s| s.to_string()),
                        input_civic_number,
                        input_civic_suffix.map(|s| s.to_string()),
                        e.to_string(),
                        api_call_time_ms,
                    );

                    // Save error to cache
                    tokio::spawn(async move {
                        if let Err(e) =
                            crate::db::combined::canada_post_cache_queries::insert_cache_entry(
                                &cache_entry,
                            )
                            .await
                        {
                            eprintln!("Warning: Failed to cache Canada Post error: {}", e);
                        }
                    });

                    return Err(e);
                }
            }
        };

        let mut street_name_match = false;
        let mut civic_number_match = false;
        let mut postal_code_match = false;
        let mut extracted_street_name = None;
        let mut normalized_canada_post_street = None;
        let mut normalized_input_street = None;
        let mut formatted_canada_post_postal = None;
        let mut formatted_input_postal = None;

        // If Canada Post returned a street address, extract and normalize street name
        if let Some(street_address) = &response.street_address {
            // Extract street name using regex (remove unit/civic number and suffix)
            if let Some(extracted) = extract_street_name_from_canada_post_response(street_address) {
                extracted_street_name = Some(extracted.clone());

                // Build abbreviated version of our input street (same as what we send to CP)
                use crate::cli::address_validation::canada_post_formatting::{
                    build_abbreviated_street_name_for_comparison,
                    build_unabbreviated_street_name_for_comparison,
                };
                let abbreviated_input =
                    build_abbreviated_street_name_for_comparison(combined_street);

                // Also build unabbreviated version for flexible matching
                let unabbreviated_input = if let Some(corrected) = &combined_street.corrected {
                    corrected.clone()
                } else {
                    // Fallback: build unabbreviated version from components
                    build_unabbreviated_street_name_for_comparison(combined_street)
                };

                // Normalize all versions using the street name normalizer function
                use crate::utils::street_names::normalize_street_name;
                let normalized_extracted = normalize_street_name(&extracted, false);
                let normalized_abbreviated_input = normalize_street_name(&abbreviated_input, false);
                let normalized_unabbreviated_input =
                    normalize_street_name(&unabbreviated_input, false);

                normalized_canada_post_street = Some(normalized_extracted.clone());
                normalized_input_street = Some(normalized_abbreviated_input.clone());

                // Flexible comparison: try both abbreviated and unabbreviated versions
                street_name_match = normalized_extracted == normalized_abbreviated_input
                    || normalized_extracted == normalized_unabbreviated_input;

                // Extract civic number and suffix from Canada Post response
                civic_number_match = extract_and_compare_civic_number_with_unit(
                    street_address,
                    input_civic_number,
                    input_civic_suffix,
                    input_unit_number,
                );
            }
        }

        // Compare postal codes if available
        if let (Some(canada_post_postal), Some(input_postal)) =
            (&response.postal_code, input_postal_code)
        {
            // Format Canada Post postal code (add space between 3-character parts)
            let formatted_cp_postal =
                shared::utils::format_postal_code_with_space(canada_post_postal);
            formatted_canada_post_postal = Some(formatted_cp_postal.clone());

            // Format input postal code
            let formatted_input_postal_str =
                shared::utils::format_postal_code_with_space(input_postal);
            formatted_input_postal = Some(formatted_input_postal_str.clone());

            // Compare formatted postal codes
            postal_code_match = formatted_cp_postal == formatted_input_postal_str;
        }

        // Determine overall validity (100% match required)
        let is_valid = street_name_match && civic_number_match && postal_code_match;

        // Build validation details
        let validation_details = format!(
            "Street: {} | Civic: {} | Postal: {} | Overall: {}",
            if street_name_match { "✅" } else { "❌" },
            if civic_number_match { "✅" } else { "❌" },
            if postal_code_match { "✅" } else { "❌" },
            if is_valid {
                "✅ VALID"
            } else {
                "❌ NOT VALID"
            }
        );

        if let Some(mut cache_entry) = new_cache_entry {
            cache_entry.is_valid_match = is_valid;
            // Save to cache (don't wait for result to avoid slowing down validation)
            tokio::spawn(async move {
                if let Err(e) =
                    crate::db::combined::canada_post_cache_queries::insert_cache_entry(&cache_entry)
                        .await
                {
                    eprintln!("Warning: Failed to cache Canada Post response: {}", e);
                }
            });
        }

        Ok(CanadaPostValidationResult {
            response,
            is_valid,
            street_name_match,
            civic_number_match,
            postal_code_match,
            extracted_street_name,
            normalized_canada_post_street,
            normalized_input_street,
            formatted_canada_post_postal,
            formatted_input_postal,
            validation_details,
        })
    }
}
