use crate::utils::format_postal_code_with_space;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Represents a unique address from any data source
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UniqueAddress {
    pub civic_number: i32,
    pub unit_number: Option<i32>,
    pub civic_number_suffix: Option<String>,
    pub normalized_street_name: String,
    pub municipality_code: i32,
    pub data_sources: HashSet<String>,
    // Postal information from DGEQ and/or RQA (Canada Post is optional)
    pub postal_code: Option<String>,
    pub postal_municipality_name: Option<String>,
    // Property Registry match type (when matched via advanced matching)
    pub pr_match_type: Option<String>,
    // Foreign key references to original data sources (1:1 relationships)
    pub dgeq_no_sequence: Option<i32>,
    pub stat_can_oda_id: Option<i32>,
    pub stat_can_oda_original_id: Option<String>,
    // Collections for many-to-many relationships (join tables)
    pub pr_address_ids: Vec<i32>,
    pub pr_id_provincs: Vec<String>,
    pub rqa_ids: Vec<String>,
    pub osm_internal_ids: Vec<i32>,
    pub osm_ids: Vec<String>,
    pub rqa_latitude: Option<f64>,
    pub rqa_longitude: Option<f64>,
    pub pr_latitude: Option<f64>,
    pub pr_longitude: Option<f64>,
    /// Haversine distance in metres between RQA and PR points, when both exist.
    pub pr_rqa_distance_m: Option<i32>,
    /// PR parcel geog was moved to the building entrance (required to save).
    pub pr_geog_changed_entrance_aligned: Option<bool>,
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
            dgeq_no_sequence: None,
            stat_can_oda_id: None,
            stat_can_oda_original_id: None,
            pr_address_ids: Vec::new(),
            pr_id_provincs: Vec::new(),
            rqa_ids: Vec::new(),
            osm_internal_ids: Vec::new(),
            osm_ids: Vec::new(),
            rqa_latitude: None,
            rqa_longitude: None,
            pr_latitude: None,
            pr_longitude: None,
            pr_rqa_distance_m: None,
            pr_geog_changed_entrance_aligned: None,
        }
    }

    /// Create a UniqueAddress with postal information (DGEQ and/or RQA)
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
            dgeq_no_sequence: None,
            stat_can_oda_id: None,
            stat_can_oda_original_id: None,
            pr_address_ids: Vec::new(),
            pr_id_provincs: Vec::new(),
            rqa_ids: Vec::new(),
            osm_internal_ids: Vec::new(),
            osm_ids: Vec::new(),
            rqa_latitude: None,
            rqa_longitude: None,
            pr_latitude: None,
            pr_longitude: None,
            pr_rqa_distance_m: None,
            pr_geog_changed_entrance_aligned: None,
        }
    }

    pub fn add_data_source(&mut self, source: &str) {
        self.data_sources.insert(source.to_string());
    }

    /// Set the Property Registry match type for advanced matching scenarios
    pub fn set_pr_match_type(&mut self, match_type: &str) {
        self.pr_match_type = Some(match_type.to_string());
    }

    /// Add foreign key references for data source linking
    pub fn add_dgeq_reference(&mut self, no_sequence: i32) {
        self.dgeq_no_sequence = Some(no_sequence);
    }

    pub fn add_rqa_id(&mut self, rqa_id: String) {
        if !self.rqa_ids.contains(&rqa_id) {
            self.rqa_ids.push(rqa_id);
        }
    }

    pub fn add_pr_address_reference(&mut self, address_id: i32) {
        if !self.pr_address_ids.contains(&address_id) {
            self.pr_address_ids.push(address_id);
        }
    }

    pub fn add_pr_id_provinc_reference(&mut self, id_provinc: String) {
        if !self.pr_id_provincs.contains(&id_provinc) {
            self.pr_id_provincs.push(id_provinc);
        }
    }

    pub fn add_osm_internal_reference(&mut self, internal_id: i32) {
        if !self.osm_internal_ids.contains(&internal_id) {
            self.osm_internal_ids.push(internal_id);
        }
    }

    pub fn add_osm_id_reference(&mut self, osm_id: String) {
        if !self.osm_ids.contains(&osm_id) {
            self.osm_ids.push(osm_id);
        }
    }

    pub fn add_stat_can_oda_reference(&mut self, id: i32, original_id: Option<String>) {
        self.stat_can_oda_id = Some(id);
        if let Some(orig_id) = original_id {
            self.stat_can_oda_original_id = Some(orig_id);
        }
    }

    /// True when a non-empty postal code is present from source data.
    pub fn has_source_postal_code(&self) -> bool {
        Self::normalized_postal(self.postal_code.as_deref()).is_some()
    }

    pub fn is_unitless(&self) -> bool {
        self.unit_number.is_none()
    }

    /// Civic + suffix only (unit and street ignored). Suffix is trimmed/uppercased.
    pub fn civic_match_key(&self) -> String {
        let suffix = self
            .civic_number_suffix
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_uppercase())
            .unwrap_or_default();
        format!("{}-{}", self.civic_number, suffix)
    }

    pub fn apply_pr_match(&mut self, pr: &UniqueAddress) {
        self.add_data_source("Property Registry");
        self.set_pr_match_type("exact_match");
        self.merge_foreign_keys(pr);
        self.merge_pr_geog(pr);
        self.pr_rqa_distance_m = distance_m(
            self.rqa_latitude,
            self.rqa_longitude,
            pr.pr_latitude,
            pr.pr_longitude,
        );
    }

    /// Prefer an entrance-aligned PR row when several share a civic+suffix.
    pub fn merge_pr_geog(&mut self, other: &UniqueAddress) {
        self.pr_geog_changed_entrance_aligned = match (
            self.pr_geog_changed_entrance_aligned,
            other.pr_geog_changed_entrance_aligned,
        ) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), _) | (_, Some(false)) => Some(false),
            _ => None,
        };
        if self.pr_latitude.is_none() {
            self.pr_latitude = other.pr_latitude;
            self.pr_longitude = other.pr_longitude;
        }
    }

    /// WKT point from PR coordinates (`POINT(lon lat)`), when both exist.
    pub fn pr_geog_wkt(&self) -> Option<String> {
        Some(format!(
            "POINT({} {})",
            self.pr_longitude?, self.pr_latitude?
        ))
    }

    pub fn has_exact_pr_match(&self) -> bool {
        self.data_sources.contains("Property Registry")
            && self.pr_match_type.as_deref() == Some("exact_match")
    }

    pub fn has_all_required_sources(&self) -> bool {
        REQUIRED_MATCH_SOURCES
            .iter()
            .all(|source| self.data_sources.contains(*source))
    }

    /// Save when the unitless RQA address has an exact PR match whose geog
    /// is entrance-aligned. Distance > 250 m still meets this, but needs a
    /// manual accept. Other sources are informational.
    pub fn meets_save_criteria(
        &self,
        _require_canada_post: bool,
        _is_valid_in_canada_post: bool,
    ) -> bool {
        self.is_unitless()
            && self.has_exact_pr_match()
            && self.data_sources.contains("RQA")
            && self.pr_geog_changed_entrance_aligned == Some(true)
    }

    pub fn is_within_auto_save_distance(&self) -> bool {
        matches!(
            self.pr_rqa_distance_m,
            Some(m) if m <= PR_RQA_AUTO_SAVE_MAX_DISTANCE_M
        )
    }

    pub fn can_auto_save(
        &self,
        require_canada_post: bool,
        is_valid_in_canada_post: bool,
    ) -> bool {
        self.meets_save_criteria(require_canada_post, is_valid_in_canada_post)
            && self.is_within_auto_save_distance()
    }

    pub fn needs_save_confirmation(
        &self,
        require_canada_post: bool,
        is_valid_in_canada_post: bool,
    ) -> bool {
        self.meets_save_criteria(require_canada_post, is_valid_in_canada_post)
            && !self.is_within_auto_save_distance()
    }

    /// Merge postal fields from another address.
    /// When `prefer_other` is true and both have a postal code, keep `other`
    /// if the normalized values differ (RQA over DGEQ).
    pub fn merge_postal_info(&mut self, other: &UniqueAddress, prefer_other: bool) {
        match (
            Self::normalized_postal(self.postal_code.as_deref()),
            Self::normalized_postal(other.postal_code.as_deref()),
        ) {
            (None, Some(_)) => {
                self.postal_code = other.postal_code.clone();
            }
            (Some(existing), Some(incoming)) if prefer_other && existing != incoming => {
                self.postal_code = other.postal_code.clone();
            }
            _ => {}
        }

        if self.postal_municipality_name.is_none() {
            self.postal_municipality_name = other.postal_municipality_name.clone();
        }
        if self.rqa_latitude.is_none() {
            self.rqa_latitude = other.rqa_latitude;
            self.rqa_longitude = other.rqa_longitude;
        }
    }

    fn normalized_postal(postal: Option<&str>) -> Option<String> {
        postal.and_then(|pc| {
            let trimmed = pc.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(format_postal_code_with_space(trimmed))
            }
        })
    }

    /// Merge foreign key data from another UniqueAddress
    pub fn merge_foreign_keys(&mut self, other: &UniqueAddress) {
        // Merge single foreign keys (only if this address doesn't have them)
        if self.dgeq_no_sequence.is_none() && other.dgeq_no_sequence.is_some() {
            self.dgeq_no_sequence = other.dgeq_no_sequence;
        }
        if self.stat_can_oda_id.is_none() && other.stat_can_oda_id.is_some() {
            self.stat_can_oda_id = other.stat_can_oda_id;
        }
        if self.stat_can_oda_original_id.is_none() && other.stat_can_oda_original_id.is_some() {
            self.stat_can_oda_original_id = other.stat_can_oda_original_id.clone();
        }

        // Merge many-to-many collections (append unique values)
        for id in &other.pr_address_ids {
            if !self.pr_address_ids.contains(id) {
                self.pr_address_ids.push(*id);
            }
        }
        for id in &other.pr_id_provincs {
            if !self.pr_id_provincs.contains(id) {
                self.pr_id_provincs.push(id.clone());
            }
        }
        for id in &other.rqa_ids {
            if !self.rqa_ids.contains(id) {
                self.rqa_ids.push(id.clone());
            }
        }
        for id in &other.osm_internal_ids {
            if !self.osm_internal_ids.contains(id) {
                self.osm_internal_ids.push(*id);
            }
        }
        for id in &other.osm_ids {
            if !self.osm_ids.contains(id) {
                self.osm_ids.push(id.clone());
            }
        }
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
    pub with_source_postal: usize,
    pub without_source_postal: usize,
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
            with_source_postal: 0,
            without_source_postal: 0,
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
        if result.address.has_source_postal_code() {
            self.with_source_postal += 1;
        } else {
            self.without_source_postal += 1;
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

    pub fn get_source_postal_rate(&self) -> f64 {
        if self.total_addresses == 0 {
            0.0
        } else {
            self.with_source_postal as f64 / self.total_addresses as f64
        }
    }
}

/// Haversine distance in metres. PR has no postal code; matching never uses it.
pub fn distance_m(
    lat1: Option<f64>,
    lon1: Option<f64>,
    lat2: Option<f64>,
    lon2: Option<f64>,
) -> Option<i32> {
    let (lat1, lon1, lat2, lon2) = (lat1?, lon1?, lat2?, lon2?);
    const EARTH_M: f64 = 6_371_000.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    Some((EARTH_M * 2.0 * a.sqrt().asin()).round() as i32)
}

/// Sources required to auto-save. DGEQ, OSM, ODA, and CP are informational only.
pub const REQUIRED_MATCH_SOURCES: [&str; 2] = ["RQA", "Property Registry"];

/// PR↔RQA matches farther than this must be accepted or rejected by the user.
pub const PR_RQA_AUTO_SAVE_MAX_DISTANCE_M: i32 = 250;

/// Label for the current save criteria (used in CLI prompts and tables).
pub fn save_criteria_label(_require_canada_post: bool) -> &'static str {
    "RQA + exact PR (entrance-aligned)"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address_with_sources(
        postal_code: Option<&str>,
        sources: &[&str],
    ) -> UniqueAddress {
        let mut address = UniqueAddress::new_with_postal(
            10,
            None,
            None,
            "chemin principal".to_string(),
            1023,
            postal_code.map(|pc| pc.to_string()),
            None,
        );
        for source in sources {
            address.add_data_source(source);
        }
        if sources.contains(&"Property Registry") {
            address.set_pr_match_type("exact_match");
            address.pr_geog_changed_entrance_aligned = Some(true);
            address.pr_rqa_distance_m = Some(0);
        }
        address
    }

    #[test]
    fn civic_match_key_normalizes_suffix() {
        let cases = [
            (10, None, "10-"),
            (10, Some(""), "10-"),
            (10, Some("  a "), "10-A"),
            (10, Some("A"), "10-A"),
        ];
        for (civic, suffix, expected) in cases {
            let address = UniqueAddress::new(
                civic,
                None,
                suffix.map(|s| s.to_string()),
                "chemin principal".to_string(),
                1023,
            );
            assert_eq!(address.civic_match_key(), expected);
        }
    }

    #[test]
    fn pr_geog_wkt_is_lon_lat() {
        let cases = [
            (Some(47.4), Some(-61.8), Some("POINT(-61.8 47.4)")),
            (Some(47.4), None, None),
            (None, Some(-61.8), None),
        ];
        for (lat, lon, expected) in cases {
            let mut address = UniqueAddress::new(10, None, None, "chemin principal".into(), 1023);
            address.pr_latitude = lat;
            address.pr_longitude = lon;
            assert_eq!(address.pr_geog_wkt().as_deref(), expected);
        }
    }

    #[test]
    fn distance_m_is_zero_for_the_same_point() {
        assert_eq!(
            distance_m(Some(47.4), Some(-61.8), Some(47.4), Some(-61.8)),
            Some(0)
        );
        assert_eq!(distance_m(Some(47.4), Some(-61.8), None, Some(-61.8)), None);
    }

    #[test]
    fn merge_postal_info_prefers_rqa_when_codes_differ() {
        let cases = [
            (None, Some("G4T 0A1"), true, Some("G4T 0A1")),
            (Some("G4T0A1"), Some("G4T 0A1"), true, Some("G4T0A1")),
            (Some("G4T 0A1"), Some("G4T 1B2"), true, Some("G4T 1B2")),
            (Some("G4T 0A1"), Some("G4T 1B2"), false, Some("G4T 0A1")),
            (Some("G4T 0A1"), None, true, Some("G4T 0A1")),
            (Some("  "), Some("G4T1B2"), true, Some("G4T1B2")),
        ];

        for (existing, incoming, prefer_other, expected) in cases {
            let mut address = address_with_sources(existing, &["DGEQ"]);
            let other = address_with_sources(incoming, &["RQA"]);
            address.merge_postal_info(&other, prefer_other);
            assert_eq!(
                address.postal_code.as_deref(),
                expected,
                "existing={existing:?} incoming={incoming:?} prefer_other={prefer_other}"
            );
        }
    }

    #[test]
    fn meets_save_criteria_requires_rqa_exact_pr_and_aligned() {
        let cases: [(&[&str], Option<i32>, Option<bool>, bool); 5] = [
            (&["RQA", "Property Registry"], None, Some(true), true),
            (&["RQA", "Property Registry"], None, Some(false), false),
            (&["RQA", "Property Registry"], None, None, false),
            (&["RQA", "Property Registry"], Some(2), Some(true), false),
            (&["RQA", "DGEQ"], None, Some(true), false),
        ];

        for (sources, unit, aligned, expected) in cases {
            let mut address = address_with_sources(None, sources);
            address.unit_number = unit;
            address.pr_geog_changed_entrance_aligned = aligned;
            assert_eq!(
                address.meets_save_criteria(false, false),
                expected,
                "sources={sources:?} unit={unit:?} aligned={aligned:?}"
            );
        }
    }

    #[test]
    fn far_pr_rqa_match_needs_confirmation() {
        let cases: [(Option<i32>, bool, bool); 4] = [
            (Some(0), true, false),
            (Some(250), true, false),
            (Some(251), false, true),
            (None, false, true),
        ];

        for (distance, auto_save, confirm) in cases {
            let mut address = address_with_sources(None, &["RQA", "Property Registry"]);
            address.pr_rqa_distance_m = distance;
            assert_eq!(
                address.can_auto_save(false, false),
                auto_save,
                "distance={distance:?}"
            );
            assert_eq!(
                address.needs_save_confirmation(false, false),
                confirm,
                "distance={distance:?}"
            );
        }
    }

    #[test]
    fn merge_pr_geog_prefers_aligned_true() {
        let mut address = UniqueAddress::new(10, None, None, "chemin principal".into(), 1023);
        let mut aligned = UniqueAddress::new(10, None, None, "chemin principal".into(), 1023);
        aligned.pr_geog_changed_entrance_aligned = Some(true);
        aligned.pr_latitude = Some(47.4);
        aligned.pr_longitude = Some(-61.8);

        address.pr_geog_changed_entrance_aligned = Some(false);
        address.merge_pr_geog(&aligned);
        assert_eq!(address.pr_geog_changed_entrance_aligned, Some(true));
        assert_eq!(address.pr_latitude, Some(47.4));
    }

    #[test]
    fn save_criteria_label_is_rqa_and_pr() {
        assert_eq!(
            save_criteria_label(true),
            "RQA + exact PR (entrance-aligned)"
        );
        assert_eq!(
            save_criteria_label(false),
            "RQA + exact PR (entrance-aligned)"
        );
    }
}
