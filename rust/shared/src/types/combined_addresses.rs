use super::address_validation::{distance_m, UniqueAddress};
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
    pub is_in_rqa: bool,
    pub is_in_oda: bool,
    pub is_in_cp: bool,

    // Foreign key references
    pub dgeq_no_sequence: Option<i32>,
    pub stat_can_oda_original_id: Option<String>,

    // Canada Post data
    pub canada_post_id: Option<String>,
    pub canada_post_full_address: Option<String>,

    // Geographic data
    pub geog: Option<String>, // PostGIS geography as WKT string
    /// The point is on the building entrance
    pub geog_entrance_aligned: Option<bool>,

    // Collections for many-to-many relationships (not stored in main table, but used for join tables)
    pub rqa_id: Option<String>,
    pub pr_id_provincs: Vec<String>,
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
            is_in_rqa: unique_address.data_sources.contains("RQA"),
            is_in_oda: unique_address
                .data_sources
                .contains("Statistics Canada ODA"),
            is_in_cp: canada_post_response.is_some(),

            // Foreign key references from the original data sources
            dgeq_no_sequence: unique_address.dgeq_no_sequence,
            stat_can_oda_original_id: unique_address.stat_can_oda_original_id.clone(),

            // Canada Post data
            canada_post_id: None, // Would need to be extracted from Canada Post API if available
            canada_post_full_address: canada_post_response,

            geog: unique_address.pr_geog_wkt(),
            geog_entrance_aligned: unique_address.pr_geog_changed_entrance_aligned,
            rqa_id: unique_address.rqa_ids.first().cloned(),

            pr_id_provincs: unique_address.pr_id_provincs.clone(),
            osm_ids: unique_address.osm_ids.clone(),
        }
    }

    /// Save when present in RQA and PR. Other source flags are informational.
    pub fn meets_validation_criteria(&self, _require_canada_post: bool) -> bool {
        self.is_in_pr && self.is_in_rqa
    }

    /// Get a unique key for this address (for checking duplicates)
    pub fn get_unique_key(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.civic_number,
            self.unit_number.map(|u| u.to_string()).unwrap_or_default(),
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
    pub is_in_rqa: bool,
    pub is_in_oda: bool,
    pub is_in_cp: bool,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

impl DbCombinedAddress {
    /// Convert to a unique key for filtering
    pub fn get_unique_key(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.civic_number,
            self.unit_number.map(|u| u.to_string()).unwrap_or_default(),
            self.civic_number_suffix.as_deref().unwrap_or(""),
            self.combined_street_id
        )
    }

    /// Already-saved first-slice address: present in RQA and PR.
    pub fn is_high_quality(&self) -> bool {
        self.is_in_pr && self.is_in_rqa
    }
}

/// Refresh persisted geog when it is missing or no longer the PR point.
pub fn needs_geog_update(
    existing_lat: Option<f64>,
    existing_lon: Option<f64>,
    pr_lat: Option<f64>,
    pr_lon: Option<f64>,
) -> bool {
    if pr_lat.is_none() || pr_lon.is_none() {
        return false;
    }
    !matches!(
        distance_m(existing_lat, existing_lon, pr_lat, pr_lon),
        Some(0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combined(
        is_in_pr: bool,
        is_in_dgeq: bool,
        is_in_rqa: bool,
        is_in_osm: bool,
        is_in_oda: bool,
        is_in_cp: bool,
    ) -> CombinedAddress {
        CombinedAddress {
            id: None,
            uuid: None,
            combined_street_id: 1,
            unit_number: None,
            civic_number: 10,
            civic_number_suffix: None,
            municipality_code: 1023,
            postal_code: None,
            postal_municipality_name: None,
            is_in_pr,
            is_in_dgeq,
            is_in_osm,
            is_in_rqa,
            is_in_oda,
            is_in_cp,
            dgeq_no_sequence: None,
            stat_can_oda_original_id: None,
            canada_post_id: None,
            canada_post_full_address: None,
            geog: None,
            geog_entrance_aligned: None,
            rqa_id: None,
            pr_id_provincs: vec![],
            osm_ids: vec![],
        }
    }

    #[test]
    fn meets_validation_criteria_requires_pr_and_rqa() {
        assert!(combined(true, false, true, false, false, false).meets_validation_criteria(false));
        assert!(!combined(true, true, false, true, false, false).meets_validation_criteria(false));
        assert!(!combined(false, true, true, true, false, false).meets_validation_criteria(false));
    }

    fn db_combined(
        is_in_pr: bool,
        is_in_dgeq: bool,
        is_in_rqa: bool,
        is_in_osm: bool,
        is_in_oda: bool,
    ) -> DbCombinedAddress {
        DbCombinedAddress {
            id: 1,
            uuid: "test".to_string(),
            combined_street_id: 1,
            unit_number: None,
            civic_number: 10,
            civic_number_suffix: None,
            municipality_code: 1023,
            postal_code: None,
            postal_municipality_name: None,
            is_in_pr,
            is_in_dgeq,
            is_in_osm,
            is_in_rqa,
            is_in_oda,
            is_in_cp: false,
            latitude: None,
            longitude: None,
        }
    }

    #[test]
    fn needs_geog_update_when_empty_or_pr_moved() {
        let cases = [
            (None, None, Some(47.4), Some(-61.8), true),
            (Some(47.4), Some(-61.8), Some(47.4), Some(-61.8), false),
            (Some(47.4), Some(-61.8), Some(47.5), Some(-61.8), true),
            (Some(47.4), Some(-61.8), None, Some(-61.8), false),
            (None, None, None, None, false),
        ];
        for (elat, elon, plat, plon, expected) in cases {
            assert_eq!(
                needs_geog_update(elat, elon, plat, plon),
                expected,
                "existing=({elat:?},{elon:?}) pr=({plat:?},{plon:?})"
            );
        }
    }

    #[test]
    fn from_validation_result_uses_pr_coordinates_for_geog() {
        let mut address = UniqueAddress::new(10, None, None, "chemin principal".into(), 1023);
        address.pr_latitude = Some(47.4);
        address.pr_longitude = Some(-61.8);
        address.add_rqa_id("RQA-1".into());
        let combined = CombinedAddress::from_validation_result(1, &address, None);
        assert_eq!(combined.geog.as_deref(), Some("POINT(-61.8 47.4)"));
        assert_eq!(combined.rqa_id.as_deref(), Some("RQA-1"));
    }

    #[test]
    fn is_high_quality_requires_pr_and_rqa() {
        assert!(db_combined(true, false, true, false, false).is_high_quality());
        assert!(!db_combined(true, true, false, true, false).is_high_quality());
        assert!(!db_combined(false, true, true, true, false).is_high_quality());
    }

    #[test]
    fn from_validation_result_keeps_the_entrance_alignment() {
        // PR unit alignment, expected combined address alignment
        for aligned in [Some(true), Some(false), None] {
            let mut address = UniqueAddress::new(12, None, None, "rue test".to_string(), 98799);
            address.pr_geog_changed_entrance_aligned = aligned;
            let combined = CombinedAddress::from_validation_result(1, &address, None);
            assert_eq!(combined.geog_entrance_aligned, aligned, "{aligned:?}");
        }
    }
}
