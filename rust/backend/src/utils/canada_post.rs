use anyhow::{anyhow, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use shared::config;
use shared::types::canada_post_cache::CanadaPostCacheEntry;
use shared::types::combined_streets::CombinedStreet;
use std::time::Instant;

/// Enhanced Canada Post response with parsed components
#[derive(Debug, Clone)]
pub struct CanadaPostAddressResponse {
    pub street_address: Option<String>,   // From text field
    pub full_description: Option<String>, // From description field
    pub municipality: Option<String>,     // Parsed from description
    pub province: Option<String>,         // Parsed from description
    pub postal_code: Option<String>,      // Parsed from description
    pub combined_response: String,        // The full response we show to user
}

/// Result of Canada Post validation with detailed comparison
#[derive(Debug, Clone)]
pub struct CanadaPostValidationResult {
    pub response: CanadaPostAddressResponse,
    pub is_valid: bool,
    pub street_name_match: bool,
    pub civic_number_match: bool,
    pub postal_code_match: bool,
    pub extracted_street_name: Option<String>,
    pub normalized_canada_post_street: Option<String>,
    pub normalized_input_street: Option<String>,
    pub formatted_canada_post_postal: Option<String>,
    pub formatted_input_postal: Option<String>,
    pub validation_details: String,
}

/// Canada Post API client for address validation
pub struct CanadaPostClient {
    api_key: String,
    base_url: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FindAddressParams {
    #[serde(rename = "Key")]
    pub key: String,
    #[serde(rename = "SearchTerm")]
    pub search_term: String,
    #[serde(rename = "SearchFor")]
    pub search_for: String,
    #[serde(rename = "Country")]
    pub country: String,
    #[serde(rename = "LanguagePreference")]
    pub language_preference: String,
    #[serde(rename = "Language")]
    pub language: String,
    #[serde(rename = "MaxResults")]
    pub max_results: u32,
    #[serde(rename = "LastId")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FindAddressResponse {
    #[serde(rename = "Items")]
    pub items: Option<Vec<AddressItem>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AddressItem {
    #[serde(rename = "Id")]
    pub id: Option<String>,
    #[serde(rename = "Text")]
    pub text: Option<String>,
    #[serde(rename = "Description")]
    pub description: Option<String>,
    #[serde(rename = "Highlight")]
    pub highlight: Option<String>,
    #[serde(rename = "Next")]
    pub next: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RetrieveAddressResponse {
    #[serde(rename = "Items")]
    pub items: Option<Vec<RetrievedAddress>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RetrievedAddress {
    #[serde(rename = "Id")]
    pub id: Option<String>,
    #[serde(rename = "DomesticId")]
    pub domestic_id: Option<String>,
    #[serde(rename = "Language")]
    pub language: Option<String>,
    #[serde(rename = "LanguageAlternatives")]
    pub language_alternatives: Option<String>,
    #[serde(rename = "Department")]
    pub department: Option<String>,
    #[serde(rename = "Company")]
    pub company: Option<String>,
    #[serde(rename = "SubBuilding")]
    pub sub_building: Option<String>,
    #[serde(rename = "BuildingNumber")]
    pub building_number: Option<String>,
    #[serde(rename = "BuildingName")]
    pub building_name: Option<String>,
    #[serde(rename = "SecondaryStreet")]
    pub secondary_street: Option<String>,
    #[serde(rename = "Street")]
    pub street: Option<String>,
    #[serde(rename = "Block")]
    pub block: Option<String>,
    #[serde(rename = "Neighbourhood")]
    pub neighbourhood: Option<String>,
    #[serde(rename = "District")]
    pub district: Option<String>,
    #[serde(rename = "City")]
    pub city: Option<String>,
    #[serde(rename = "Line1")]
    pub line1: Option<String>,
    #[serde(rename = "Line2")]
    pub line2: Option<String>,
    #[serde(rename = "Line3")]
    pub line3: Option<String>,
    #[serde(rename = "Line4")]
    pub line4: Option<String>,
    #[serde(rename = "Line5")]
    pub line5: Option<String>,
    #[serde(rename = "AdminAreaCode")]
    pub admin_area_code: Option<String>,
    #[serde(rename = "AdminAreaName")]
    pub admin_area_name: Option<String>,
    #[serde(rename = "ProvinceCode")]
    pub province_code: Option<String>,
    #[serde(rename = "ProvinceName")]
    pub province_name: Option<String>,
    #[serde(rename = "CountryName")]
    pub country_name: Option<String>,
    #[serde(rename = "CountryIso2")]
    pub country_iso2: Option<String>,
    #[serde(rename = "CountryIso3")]
    pub country_iso3: Option<String>,
    #[serde(rename = "CountryIsoNumber")]
    pub country_iso_number: Option<String>,
    #[serde(rename = "PostalCode")]
    pub postal_code: Option<String>,
    #[serde(rename = "CountryPostalCodeFormat")]
    pub country_postal_code_format: Option<String>,
    #[serde(rename = "DataLevel")]
    pub data_level: Option<String>,
}

impl CanadaPostClient {
    /// Create a new Canada Post API client
    pub fn new() -> Result<Self> {
        let api_key = config::get_env_value("CANADA_POST_API_KEY", "");

        if api_key.is_empty() {
            return Err(anyhow!("CANADA_POST_API_KEY environment variable not set"));
        }

        Ok(Self {
            api_key,
            base_url: "https://ws1.postescanada-canadapost.ca/AddressComplete/Interactive"
                .to_string(),
        })
    }

    /// Find addresses using the Canada Post API
    pub async fn find_address(
        &self,
        search_term: &str,
        last_id: Option<&str>,
        language: Option<&str>,
    ) -> Result<FindAddressResponse> {
        let params = FindAddressParams {
            key: self.api_key.clone(),
            search_term: search_term.to_string(),
            search_for: "Everything".to_string(),
            country: "CAN".to_string(),
            language_preference: language.unwrap_or("fr").to_string(),
            language: language.unwrap_or("fr").to_string(),
            max_results: 10000,
            last_id: last_id.map(|s| s.to_string()),
        };

        let url = format!("{}/Find/v2.10/json3ex.ws", self.base_url);
        let client = reqwest::Client::new();

        let response = client.get(&url).query(&params).send().await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "Canada Post API request failed: {}",
                response.status()
            ));
        }

        let find_response: FindAddressResponse = response.json().await?;
        Ok(find_response)
    }

    /// Find address in Canada Post database using formatted address string with enhanced response
    /// Returns detailed Canada Post response with parsed components
    pub async fn validate_address_enhanced(
        &self,
        formatted_address: &str,
    ) -> Result<CanadaPostAddressResponse> {
        let response = self.find_address(formatted_address, None, None).await?;

        if let Some(items) = &response.items {
            if !items.is_empty() {
                let item = &items[0];

                // Check for error conditions first
                if let Some(description) = &item.description {
                    if description.contains("Account out of credit") {
                        return Ok(CanadaPostAddressResponse {
                            street_address: None,
                            full_description: Some(description.clone()),
                            municipality: None,
                            province: None,
                            postal_code: None,
                            combined_response: "❌ Canada Post: Account out of credit".to_string(),
                        });
                    }
                    if description.contains("error") || description.contains("Error") {
                        return Ok(CanadaPostAddressResponse {
                            street_address: None,
                            full_description: Some(description.clone()),
                            municipality: None,
                            province: None,
                            postal_code: None,
                            combined_response: format!("❌ Canada Post: {}", description),
                        });
                    }
                }

                // Parse the response components
                let street_address = item.text.clone();
                let full_description = item.description.clone();

                // Parse municipality, province, and postal code from description
                let (municipality, province, postal_code) = if let Some(desc) = &full_description {
                    parse_address_components(desc)
                } else {
                    (None, None, None)
                };

                // Build combined response
                let mut response_parts = Vec::new();

                if let Some(text) = &street_address {
                    if !text.trim().is_empty() {
                        response_parts.push(text.trim().to_string());
                    }
                }

                if let Some(desc) = &full_description {
                    if !desc.trim().is_empty() {
                        response_parts.push(format!(", {}", desc.trim()));
                    }
                }

                let combined_response = if !response_parts.is_empty() {
                    response_parts.join("")
                } else {
                    item.id.clone().unwrap_or_else(|| "No response".to_string())
                };

                // Log warning if Canada Post response appears incomplete
                if let Some(text) = &street_address {
                    if !text.trim().is_empty()
                        && (full_description.is_none()
                            || full_description
                                .as_ref()
                                .is_none_or(|d| d.trim().is_empty() || !d.contains("QC")))
                    {
                        eprintln!(
                            "⚠️  Canada Post Warning: Incomplete response detected. Street address: '{}', Description: '{:?}'. This may be a temporary Canada Post API issue - the description field is missing municipality/postal information.",
                            text.trim(),
                            full_description
                        );
                    }
                }

                return Ok(CanadaPostAddressResponse {
                    street_address,
                    full_description,
                    municipality,
                    province,
                    postal_code,
                    combined_response,
                });
            }
        }

        // No results found
        Ok(CanadaPostAddressResponse {
            street_address: None,
            full_description: None,
            municipality: None,
            province: None,
            postal_code: None,
            combined_response: "No response".to_string(),
        })
    }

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
                        is_valid_match: false, // Will be updated after validation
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

                    // Save to cache (don't wait for result to avoid slowing down validation)
                    tokio::spawn(async move {
                        if let Err(e) =
                            crate::db::combined::canada_post_cache_queries::insert_cache_entry(
                                &cache_entry,
                            )
                            .await
                        {
                            eprintln!("Warning: Failed to cache Canada Post response: {}", e);
                        }
                    });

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

        // TODO: Update cache with final validation result if this was a fresh API call
        // This would require storing the cache entry ID and updating it
        // For now, we'll let the initial cache entry remain with is_valid_match = false
        // and rely on cache expiration to refresh the data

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

    /// Find address in Canada Post database using formatted address string
    /// Returns (is_valid, canada_post_response)
    /// Note: is_valid is currently always false since proper validation analysis is not implemented yet
    pub async fn validate_address_string(
        &self,
        formatted_address: &str,
    ) -> Result<(bool, Option<String>)> {
        let response = self.find_address(formatted_address, None, None).await?;

        // For now, we don't set is_valid to true since we need more sophisticated analysis
        // to determine if an address is actually valid (exact matches, semantic analysis, etc.)
        let is_valid = false;
        let canada_post_response = if let Some(items) = &response.items {
            if !items.is_empty() {
                // Take the first result and check for error conditions
                let item = &items[0];

                // Check for specific error messages in description
                if let Some(description) = &item.description {
                    if description.contains("Account out of credit") {
                        return Ok((
                            false,
                            Some("❌ Canada Post: Account out of credit".to_string()),
                        ));
                    }
                    if description.contains("error") || description.contains("Error") {
                        return Ok((false, Some(format!("❌ Canada Post: {}", description))));
                    }
                }

                // Extract comprehensive address information from Canada Post response
                // Combine text (street address) and description (full details including municipality/postal)
                let mut response_parts = Vec::new();

                // Add the main address from text field
                if let Some(text) = &item.text {
                    if !text.trim().is_empty() {
                        response_parts.push(text.trim().to_string());
                    }
                }

                // Add additional details from description field (often contains municipality and postal code)
                if let Some(description) = &item.description {
                    if !description.trim().is_empty() && !description.contains("error") {
                        // Parse municipality and postal code from description if available
                        if description.contains(",") {
                            // Description often format: "Municipality, Province, PostalCode" or similar
                            response_parts.push(format!(", {}", description.trim()));
                        } else {
                            response_parts.push(format!(", {}", description.trim()));
                        }
                    }
                }

                // Combine the parts or fallback to ID if nothing else
                let result = if !response_parts.is_empty() {
                    Some(response_parts.join(""))
                } else {
                    item.id.clone()
                };

                // Log warning if Canada Post response appears incomplete
                if let Some(text) = &item.text {
                    if !text.trim().is_empty()
                        && (item.description.is_none()
                            || item
                                .description
                                .as_ref()
                                .is_none_or(|d| d.trim().is_empty() || !d.contains("QC")))
                    {
                        eprintln!(
                            "⚠️  Canada Post Warning: Incomplete response detected. Street address: '{}', Description: '{:?}'. This may be a temporary Canada Post API issue - the description field is missing municipality/postal information.",
                            text.trim(),
                            item.description
                        );
                    }
                }

                result
            } else {
                None
            }
        } else {
            None
        };

        Ok((is_valid, canada_post_response))
    }

    /// Check if an address exists in Canada Post
    /// Returns true if the address is found and matches our criteria
    pub async fn validate_address(
        &self,
        civic_number: i32,
        unit_number: Option<i32>,
        civic_number_suffix: Option<&str>,
        street_name: &str,
        municipality_name: &str,
    ) -> Result<bool> {
        // Format the address for Canada Post search
        let mut address_parts = vec![];

        // Add unit if present
        if let Some(unit) = unit_number {
            address_parts.push(format!("{}-", unit));
        }

        // Add civic number and suffix
        let civic_part = if let Some(suffix) = civic_number_suffix {
            format!("{}{}", civic_number, suffix)
        } else {
            civic_number.to_string()
        };
        address_parts.push(civic_part);

        // Add street name and municipality
        address_parts.push(street_name.to_string());

        let search_term = format!("{}, {}, QC", address_parts.join(" "), municipality_name);

        // Search for the address
        let find_response = self.find_address(&search_term, None, Some("fr")).await?;

        if let Some(items) = find_response.items {
            // Look for exact matches or retrievable addresses
            for item in items {
                if let Some(next) = &item.next {
                    if next == "Retrieve" {
                        // This is a direct match - address exists
                        return Ok(true);
                    } else if next == "Find" && item.id.is_some() {
                        // Need to drill down further
                        let sub_response = self
                            .find_address(&search_term, item.id.as_deref(), Some("fr"))
                            .await?;
                        if let Some(sub_items) = sub_response.items {
                            for sub_item in sub_items {
                                if let Some(sub_next) = &sub_item.next {
                                    if sub_next == "Retrieve" {
                                        return Ok(true);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(false)
    }
}

/// Parse address components (municipality, province, postal code) from Canada Post description
/// Description format examples:
/// - "Bassin, QC, G4T 0J5"
/// - "L'Étang-du-Nord, QC"  
/// - "Montreal, QC, H2X 3Y7"
fn parse_address_components(description: &str) -> (Option<String>, Option<String>, Option<String>) {
    let parts: Vec<&str> = description.split(',').map(|s| s.trim()).collect();

    let mut municipality = None;
    let mut province = None;
    let mut postal_code = None;

    match parts.len() {
        3 => {
            // Format: "Municipality, Province, PostalCode"
            municipality = Some(parts[0].to_string());
            province = Some(parts[1].to_string());
            postal_code = Some(parts[2].to_string());
        }
        2 => {
            // Format: "Municipality, Province" or "Municipality, PostalCode"
            municipality = Some(parts[0].to_string());
            // Check if second part looks like a postal code (contains digits and letters)
            let second_part = parts[1];
            if second_part.len() >= 6 && second_part.chars().any(|c| c.is_ascii_digit()) {
                postal_code = Some(second_part.to_string());
            } else {
                province = Some(second_part.to_string());
            }
        }
        1 => {
            // Single component - could be municipality, province, or postal code
            let single = parts[0];
            if single.len() <= 3 && single.chars().all(|c| c.is_ascii_alphabetic()) {
                // Likely a province code like "QC"
                province = Some(single.to_string());
            } else if single.len() >= 6 && single.chars().any(|c| c.is_ascii_digit()) {
                // Likely a postal code
                postal_code = Some(single.to_string());
            } else {
                // Likely a municipality name
                municipality = Some(single.to_string());
            }
        }
        _ => {
            // Unexpected format, try to parse what we can
            if !parts.is_empty() {
                municipality = Some(parts[0].to_string());
            }
        }
    }

    (municipality, province, postal_code)
}

/// Extract street name from Canada Post response by removing unit/civic number and suffix
/// Examples:
/// - "123A Rue Saint-Laurent" -> "Rue Saint-Laurent"
/// - "456-789 Boul. de la Montagne" -> "Boul. de la Montagne"
/// - "100 1re Avenue Nord" -> "1re Avenue Nord"
fn extract_street_name_from_canada_post_response(street_address: &str) -> Option<String> {
    // Regex to match: optional unit (digits + optional dash), civic number, optional suffix, then capture the rest
    // Pattern: ^(\d+-)?\d+[A-Za-z]?\s+(.+)$
    let re = Regex::new(r"^(?:\d+-)?(?:\d+[A-Za-z]?)\s+(.+)$").ok()?;

    if let Some(captures) = re.captures(street_address.trim()) {
        if let Some(street_part) = captures.get(1) {
            return Some(street_part.as_str().trim().to_string());
        }
    }

    // If regex doesn't match, return None
    None
}

/// Extract and compare civic number and suffix from Canada Post response
/// Returns true only if both civic number, suffix, and unit presence match exactly
fn extract_and_compare_civic_number_with_unit(
    canada_post_address: &str,
    input_civic_number: i32,
    input_civic_suffix: Option<&str>,
    input_unit_number: Option<i32>,
) -> bool {
    // Regex to extract unit number, civic number and suffix from Canada Post response
    // Pattern: optional unit (digits + dash), then civic number, then optional suffix
    // Examples: "123A", "456-789B", "100", "789-456"
    let re = match Regex::new(r"^(?:(\d+)-)?(\d+)([A-Za-z]?)\s") {
        Ok(regex) => regex,
        Err(_) => return false,
    };

    if let Some(captures) = re.captures(canada_post_address.trim()) {
        // Extract unit number (group 1)
        let canada_post_unit = captures.get(1).and_then(|m| m.as_str().parse::<i32>().ok());

        // Extract civic number (group 2)
        let canada_post_civic_str = captures.get(2).map(|m| m.as_str()).unwrap_or("");
        let canada_post_civic_number: i32 = match canada_post_civic_str.parse() {
            Ok(num) => num,
            Err(_) => return false,
        };

        // Extract suffix (group 3, empty string if none)
        let canada_post_suffix = captures.get(3).map(|m| m.as_str()).unwrap_or("");

        // Compare civic numbers
        if canada_post_civic_number != input_civic_number {
            return false;
        }

        // Compare unit numbers - both must be present or both must be absent
        if canada_post_unit != input_unit_number {
            return false;
        }

        // Compare suffixes - both must be present or both must be absent
        match (input_civic_suffix, canada_post_suffix.is_empty()) {
            (None, true) => true, // Both have no suffix
            (Some(input_suffix), false) => {
                // Both have suffixes, compare them (case-insensitive)
                input_suffix.trim().to_lowercase() == canada_post_suffix.trim().to_lowercase()
            }
            _ => false, // One has suffix, the other doesn't
        }
    } else {
        false // Couldn't parse Canada Post address
    }
}

/// Extract civic number and suffix from Canada Post response for caching
fn extract_civic_components_for_cache(canada_post_response: &str) -> (Option<i32>, Option<String>) {
    static CIVIC_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^(\d+)([A-Za-z]?)\s+").expect("Civic component regex should be valid")
    });

    if let Some(captures) = CIVIC_REGEX.captures(canada_post_response) {
        let civic_number = captures.get(1).and_then(|m| m.as_str().parse::<i32>().ok());

        let civic_suffix = captures
            .get(2)
            .map(|m| m.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        (civic_number, civic_suffix)
    } else {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_address_components() {
        // Test full format: Municipality, Province, PostalCode
        let (municipality, province, postal_code) = parse_address_components("Bassin, QC, G4T 0J5");
        assert_eq!(municipality, Some("Bassin".to_string()));
        assert_eq!(province, Some("QC".to_string()));
        assert_eq!(postal_code, Some("G4T 0J5".to_string()));

        // Test Municipality, Province format
        let (municipality, province, postal_code) = parse_address_components("L'Étang-du-Nord, QC");
        assert_eq!(municipality, Some("L'Étang-du-Nord".to_string()));
        assert_eq!(province, Some("QC".to_string()));
        assert_eq!(postal_code, None);

        // Test single municipality name
        let (municipality, province, postal_code) = parse_address_components("Montreal");
        assert_eq!(municipality, Some("Montreal".to_string()));
        assert_eq!(province, None);
        assert_eq!(postal_code, None);

        // Test single province code
        let (municipality, province, postal_code) = parse_address_components("QC");
        assert_eq!(municipality, None);
        assert_eq!(province, Some("QC".to_string()));
        assert_eq!(postal_code, None);

        // Test single postal code
        let (municipality, province, postal_code) = parse_address_components("H2X 3Y7");
        assert_eq!(municipality, None);
        assert_eq!(province, None);
        assert_eq!(postal_code, Some("H2X 3Y7".to_string()));
    }

    #[test]
    fn test_extract_and_compare_civic_number_with_unit() {
        // Test exact match - no units, no suffixes
        assert!(extract_and_compare_civic_number_with_unit(
            "123 Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test exact match - both have same unit and no suffix
        assert!(extract_and_compare_civic_number_with_unit(
            "12-460 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test exact match - both have same unit and same suffix
        assert!(extract_and_compare_civic_number_with_unit(
            "12-460A Ch Avila-Arseneau",
            460,
            Some("A"),
            Some(12)
        ));

        // Test mismatch - input has unit, Canada Post doesn't (THE BUG WE'RE FIXING)
        assert!(!extract_and_compare_civic_number_with_unit(
            "460 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test mismatch - Canada Post has unit, input doesn't
        assert!(!extract_and_compare_civic_number_with_unit(
            "12-460 Ch Avila-Arseneau",
            460,
            None,
            None
        ));

        // Test mismatch - different unit numbers
        assert!(!extract_and_compare_civic_number_with_unit(
            "15-460 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test mismatch - same unit, different civic numbers
        assert!(!extract_and_compare_civic_number_with_unit(
            "12-456 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test mismatch - same unit and civic, different suffixes
        assert!(!extract_and_compare_civic_number_with_unit(
            "12-460A Ch Avila-Arseneau",
            460,
            Some("B"),
            Some(12)
        ));

        // Test case sensitivity for suffixes
        assert!(extract_and_compare_civic_number_with_unit(
            "12-460A Ch Avila-Arseneau",
            460,
            Some("a"),
            Some(12)
        ));

        // Test malformed addresses
        assert!(!extract_and_compare_civic_number_with_unit(
            "Ch Avila-Arseneau", // No civic number
            460,
            None,
            Some(12)
        ));
        assert!(!extract_and_compare_civic_number_with_unit(
            "", // Empty string
            460,
            None,
            Some(12)
        ));
    }

    #[test]
    fn test_extract_and_compare_civic_number_legacy_cases() {
        // Test cases that were covered by the old function, now using the new function

        // Test exact match - both have no suffix, no units
        assert!(extract_and_compare_civic_number_with_unit(
            "123 Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test exact match - both have same suffix, no units
        assert!(extract_and_compare_civic_number_with_unit(
            "123A Rue Saint-Laurent",
            123,
            Some("A"),
            None
        ));
        assert!(extract_and_compare_civic_number_with_unit(
            "123B Rue Saint-Laurent",
            123,
            Some("b"), // Case insensitive
            None
        ));

        // Test mismatch - different civic numbers
        assert!(!extract_and_compare_civic_number_with_unit(
            "456 Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test mismatch - input has suffix, Canada Post doesn't
        assert!(!extract_and_compare_civic_number_with_unit(
            "8 Allée Conrad-Miousse",
            8,
            Some("B"),
            None
        ));

        // Test mismatch - Canada Post has suffix, input doesn't
        assert!(!extract_and_compare_civic_number_with_unit(
            "123A Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test mismatch - different suffixes
        assert!(!extract_and_compare_civic_number_with_unit(
            "123A Rue Saint-Laurent",
            123,
            Some("B"),
            None
        ));

        // Test with unit numbers in CP response but no units expected (should fail)
        assert!(!extract_and_compare_civic_number_with_unit(
            "456-123 Boul. de la Montagne",
            123,
            None,
            None
        ));

        // Test with unit numbers in CP response but no suffix expected (should fail)
        assert!(!extract_and_compare_civic_number_with_unit(
            "456-123A Boul. de la Montagne",
            123,
            Some("A"),
            None
        ));

        // Test malformed addresses
        assert!(!extract_and_compare_civic_number_with_unit(
            "Rue Saint-Laurent", // No civic number
            123,
            None,
            None
        ));
        assert!(!extract_and_compare_civic_number_with_unit(
            "", // Empty string
            123, None, None
        ));
    }

    #[test]
    fn test_extract_street_name_from_canada_post_response() {
        // Test basic civic number and street name
        assert_eq!(
            extract_street_name_from_canada_post_response("123 Rue Saint-Laurent"),
            Some("Rue Saint-Laurent".to_string())
        );

        // Test civic number with suffix
        assert_eq!(
            extract_street_name_from_canada_post_response("123A Rue Saint-Laurent"),
            Some("Rue Saint-Laurent".to_string())
        );

        // Test unit number with civic number
        assert_eq!(
            extract_street_name_from_canada_post_response("456-789 Boul. de la Montagne"),
            Some("Boul. de la Montagne".to_string())
        );

        // Test numbered street
        assert_eq!(
            extract_street_name_from_canada_post_response("100 1re Avenue Nord"),
            Some("1re Avenue Nord".to_string())
        );

        // Test with extra whitespace
        assert_eq!(
            extract_street_name_from_canada_post_response("  123   Rue   Saint-Laurent  "),
            Some("Rue   Saint-Laurent".to_string())
        );

        // Test cases that should return None
        assert_eq!(
            extract_street_name_from_canada_post_response("Rue Saint-Laurent"), // No civic number
            None
        );

        assert_eq!(
            extract_street_name_from_canada_post_response("123"), // Only civic number
            None
        );
    }
}
