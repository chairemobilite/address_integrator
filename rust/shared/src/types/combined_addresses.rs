use super::address_validation::UniqueAddress;
use crate::utils::format_postal_code_with_space;
use serde::{Deserialize, Serialize};

/// Represents a record in the combined_addresses table
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedAddress {
    pub id: Option<i32>,
    pub uuid: Option<String>,
    pub combined_street_id: i32,
    pub unit_number: Option<i32>,
    pub civic_number: i32,
    pub civic_number_suffix: Option<String>,
    pub municipality_code: i32,
    pub postal_code: Option<String>,
    pub postal_municipality_name: Option<String>,

    // Data source presence flags
    pub is_in_pr: bool,
    pub is_in_dgeq: bool,
    pub is_in_osm: bool,
    pub is_in_aq: bool,
    pub is_in_oda: bool,
    pub is_in_cp: bool,

    // Foreign key references
    pub aq_idunite: Option<String>,
    pub dgeq_no_sequence: Option<i32>,
    pub stat_can_oda_id: Option<i32>,
    pub stat_can_oda_original_id: Option<String>,

    // Canada Post data
    pub canada_post_id: Option<String>,
    pub canada_post_full_address: Option<String>,

    // Geographic data
    pub geog: Option<String>, // PostGIS geography as WKT string

    // Collections for many-to-many relationships (not stored in main table, but used for join tables)
    pub pr_address_ids: Vec<i32>,
    pub pr_id_provincs: Vec<String>,
    pub aq_idadrs: Vec<String>,
    pub osm_internal_ids: Vec<i32>,
    pub osm_ids: Vec<String>,
}

impl CombinedAddress {
    /// Create a new CombinedAddress from validation results
    pub fn from_validation_result(
        combined_street_id: i32,
        unique_address: &UniqueAddress,
        canada_post_response: Option<String>,
    ) -> Self {
        Self {
            id: None,
            uuid: None,
            combined_street_id,
            unit_number: unique_address.unit_number,
            civic_number: unique_address.civic_number,
            civic_number_suffix: unique_address.civic_number_suffix.clone(),
            municipality_code: unique_address.municipality_code,
            postal_code: unique_address
                .postal_code
                .as_ref()
                .map(|pc| format_postal_code_with_space(pc)),
            postal_municipality_name: unique_address.postal_municipality_name.clone(),

            // Set data source flags based on the data_sources set
            is_in_pr: unique_address.data_sources.contains("Property Registry"),
            is_in_dgeq: unique_address.data_sources.contains("DGEQ"),
            is_in_osm: unique_address.data_sources.contains("OpenStreetMap"),
            is_in_aq: unique_address.data_sources.contains("Adresses Quebec"),
            is_in_oda: unique_address
                .data_sources
                .contains("Statistics Canada ODA"),
            is_in_cp: canada_post_response.is_some(),

            // Foreign key references from the original data sources
            aq_idunite: unique_address.aq_idunite.clone(),
            dgeq_no_sequence: unique_address.dgeq_no_sequence,
            stat_can_oda_id: unique_address.stat_can_oda_id,
            stat_can_oda_original_id: unique_address.stat_can_oda_original_id.clone(),

            // Canada Post data
            canada_post_id: None, // Would need to be extracted from Canada Post API if available
            canada_post_full_address: canada_post_response,

            // Geographic data - TODO: could be populated from source data
            geog: None,

            // Copy join table collections from the unique address
            pr_address_ids: unique_address.pr_address_ids.clone(),
            pr_id_provincs: unique_address.pr_id_provincs.clone(),
            aq_idadrs: unique_address.aq_idadrs.clone(),
            osm_internal_ids: unique_address.osm_internal_ids.clone(),
            osm_ids: unique_address.osm_ids.clone(),
        }
    }

    /// Check if this address meets the criteria for automatic saving
    /// (has at least PR, DGEQ, and Canada Post matches)
    pub fn meets_validation_criteria(&self) -> bool {
        self.is_in_pr && self.is_in_dgeq && self.is_in_cp
    }

    /// Get a unique key for this address (for checking duplicates)
    pub fn get_unique_key(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.civic_number,
            self.unit_number
                .map(|u| u.to_string())
                .unwrap_or_else(|| "".to_string()),
            self.civic_number_suffix.as_deref().unwrap_or(""),
            self.combined_street_id
        )
    }
}

/// Database record for querying existing combined addresses
#[derive(Debug, Clone)]
pub struct DbCombinedAddress {
    pub id: i32,
    pub uuid: String,
    pub combined_street_id: i32,
    pub unit_number: Option<i32>,
    pub civic_number: i32,
    pub civic_number_suffix: Option<String>,
    pub municipality_code: i32,
    pub postal_code: Option<String>,
    pub postal_municipality_name: Option<String>,
    pub is_in_pr: bool,
    pub is_in_dgeq: bool,
    pub is_in_osm: bool,
    pub is_in_aq: bool,
    pub is_in_oda: bool,
    pub is_in_cp: bool,
}

impl DbCombinedAddress {
    /// Convert to a unique key for filtering
    pub fn get_unique_key(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.civic_number,
            self.unit_number
                .map(|u| u.to_string())
                .unwrap_or_else(|| "".to_string()),
            self.civic_number_suffix.as_deref().unwrap_or(""),
            self.combined_street_id
        )
    }

    /// Check if this address meets the high-quality criteria
    pub fn is_high_quality(&self) -> bool {
        self.is_in_pr && self.is_in_dgeq && self.is_in_cp
    }
}
