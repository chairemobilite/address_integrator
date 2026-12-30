//! Canada Post API requests and responses, and the result of the validation of an address

use serde::{Deserialize, Serialize};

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
