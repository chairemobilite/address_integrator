use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Represents a unique address from any data source
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UniqueAddress {
    pub civic_number: i32,
    pub unit_number: Option<i32>,
    pub civic_number_suffix: Option<String>,
    pub normalized_street_name: String,
    pub municipality_code: i32,
    pub data_sources: HashSet<String>,
    // Postal information from DGEQ (when available)
    pub postal_code: Option<String>,
    pub postal_municipality_name: Option<String>,
    // Property Registry match type (when matched via advanced matching)
    pub pr_match_type: Option<String>,
}

impl std::hash::Hash for UniqueAddress {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.civic_number.hash(state);
        self.unit_number.hash(state);
        self.civic_number_suffix.hash(state);
        self.normalized_street_name.hash(state);
        self.municipality_code.hash(state);
        // Don't hash data_sources as it's not part of the unique identifier
    }
}

impl UniqueAddress {
    pub fn new(
        civic_number: i32,
        unit_number: Option<i32>,
        civic_number_suffix: Option<String>,
        normalized_street_name: String,
        municipality_code: i32,
    ) -> Self {
        Self {
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            municipality_code,
            data_sources: HashSet::new(),
            postal_code: None,
            postal_municipality_name: None,
            pr_match_type: None,
        }
    }

    /// Create a new UniqueAddress with postal information (for DGEQ addresses)
    pub fn new_with_postal(
        civic_number: i32,
        unit_number: Option<i32>,
        civic_number_suffix: Option<String>,
        normalized_street_name: String,
        municipality_code: i32,
        postal_code: Option<String>,
        postal_municipality_name: Option<String>,
    ) -> Self {
        Self {
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            municipality_code,
            data_sources: HashSet::new(),
            postal_code,
            postal_municipality_name,
            pr_match_type: None,
        }
    }

    pub fn add_data_source(&mut self, source: &str) {
        self.data_sources.insert(source.to_string());
    }

    /// Set the Property Registry match type for advanced matching scenarios
    pub fn set_pr_match_type(&mut self, match_type: &str) {
        self.pr_match_type = Some(match_type.to_string());
    }

    /// Get a unique key for this address combination
    pub fn get_unique_key(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.civic_number,
            self.unit_number
                .map(|u| u.to_string())
                .unwrap_or_else(|| "".to_string()),
            self.civic_number_suffix.as_deref().unwrap_or(""),
            self.normalized_street_name
        )
    }

    /// Format address for Canada Post validation
    pub fn format_for_canada_post(&self, street_name: &str, municipality_name: &str) -> String {
        let mut address_parts = vec![];

        // Add unit if present
        if let Some(unit) = self.unit_number {
            address_parts.push(format!("{}-", unit));
        }

        // Add civic number and suffix
        let civic_part = if let Some(suffix) = &self.civic_number_suffix {
            if !suffix.trim().is_empty() {
                format!("{}{}", self.civic_number, suffix.trim())
            } else {
                self.civic_number.to_string()
            }
        } else {
            self.civic_number.to_string()
        };
        address_parts.push(civic_part);

        // Add street name and municipality
        address_parts.push(street_name.to_string());

        format!("{}, {}, QC", address_parts.join(" "), municipality_name)
    }
}

/// Results from address validation against Canada Post
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressValidationResult {
    pub address: UniqueAddress,
    pub is_valid_in_canada_post: bool,
    pub canada_post_response: Option<String>,
    pub formatted_address_sent: String, // The formatted address sent to Canada Post
    pub validation_details: Option<String>, // Detailed validation breakdown
    pub validation_timestamp: chrono::DateTime<chrono::Utc>,
}

impl AddressValidationResult {
    pub fn new(
        address: UniqueAddress,
        is_valid: bool,
        response: Option<String>,
        formatted_address_sent: String,
    ) -> Self {
        Self {
            address,
            is_valid_in_canada_post: is_valid,
            canada_post_response: response,
            formatted_address_sent,
            validation_details: None,
            validation_timestamp: chrono::Utc::now(),
        }
    }

    pub fn new_with_details(
        address: UniqueAddress,
        is_valid: bool,
        response: Option<String>,
        formatted_address_sent: String,
        validation_details: Option<String>,
    ) -> Self {
        Self {
            address,
            is_valid_in_canada_post: is_valid,
            canada_post_response: response,
            formatted_address_sent,
            validation_details,
            validation_timestamp: chrono::Utc::now(),
        }
    }
}

/// Summary of validation results for a street
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreetValidationSummary {
    pub street_name: String,
    pub normalized_street_name: String,
    pub municipality_code: i32,
    pub total_addresses: usize,
    pub valid_in_canada_post: usize,
    pub invalid_in_canada_post: usize,
    pub data_sources: HashSet<String>,
    pub civic_numbers: HashSet<i32>,
}

impl StreetValidationSummary {
    pub fn new(
        street_name: String,
        normalized_street_name: String,
        municipality_code: i32,
    ) -> Self {
        Self {
            street_name,
            normalized_street_name,
            municipality_code,
            total_addresses: 0,
            valid_in_canada_post: 0,
            invalid_in_canada_post: 0,
            data_sources: HashSet::new(),
            civic_numbers: HashSet::new(),
        }
    }

    pub fn add_result(&mut self, result: &AddressValidationResult) {
        self.total_addresses += 1;
        // Count as "found" if Canada Post returned a response (not actual validation)
        if result.canada_post_response.is_some() {
            self.valid_in_canada_post += 1;
        } else {
            self.invalid_in_canada_post += 1;
        }
        self.data_sources
            .extend(result.address.data_sources.clone());
        self.civic_numbers.insert(result.address.civic_number);
    }

    pub fn get_validation_rate(&self) -> f64 {
        if self.total_addresses == 0 {
            0.0
        } else {
            self.valid_in_canada_post as f64 / self.total_addresses as f64
        }
    }
}
