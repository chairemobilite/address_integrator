use anyhow::{anyhow, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use shared::config;
use shared::types::canada_post_cache::CanadaPostCacheEntry;
use shared::types::combined_streets::CombinedStreet;
use std::time::Instant;

mod parsing;
mod types;
mod validation;

use parsing::*;
pub use types::*;

/// Canada Post API client for address validation
pub struct CanadaPostClient {
    api_key: String,
    base_url: String,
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
}
