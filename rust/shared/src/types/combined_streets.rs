use serde::{Deserialize, Serialize};

use super::parsed_street::ParsedStreet;
/// Combined street record that works for database retrieval only (simplified)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CombinedStreetSimplified {
    pub id: Option<i32>,
    pub municipality_code: Option<i32>, // NULL means global ignore (applies to all municipalities)
    pub borough_code: Option<String>,
    pub normalized: String,
    pub old_normalized: Option<String>, // for associated validation actions
    pub action: Option<String>,         // for associated validation actions
}

/// Combined street record that works for both database insertion and retrieval
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "database", derive(sqlx::FromRow))]
pub struct CombinedStreet {
    // Auto-generated fields
    pub id: Option<i32>,
    pub uuid: Option<String>,

    // Regular fields
    pub municipality_code: Option<i32>, // NULL means global ignore (applies to all municipalities)
    pub borough_code: Option<String>,
    pub corrected: Option<String>, // remove abbreviations like "st/ste" -> "saint/e" and "ième" -> "e" (nullable for status-only records)
    pub normalized: String,
    pub generic: Option<String>,
    pub generic_normalized: Option<String>,
    pub specific: Option<String>,
    pub specific_normalized: Option<String>,
    pub determinant: Option<String>,
    pub determinant_normalized: Option<String>,
    pub orientation: Option<String>,
    pub orientation_normalized: Option<String>,
    pub discriminator: Option<String>,
    pub discriminator_normalized: Option<String>,
    pub postal_full_name: Option<String>,
    pub sign_name: Option<String>,
    pub postal_municipality_name: Option<String>,
    pub alt_names: Option<Vec<String>>,
    pub is_number: bool,
    pub number: Option<i32>,
    pub number_suffix: Option<String>,
    pub pr_name: Option<String>,
    pub osm_name: Option<String>,
    pub rqa_name: Option<String>,
    pub oda_name: Option<String>,
    pub qo_name: Option<String>,
    pub dgeq_odonym_no_sequence: Option<i32>,
    pub is_in_pr: bool,
    pub is_in_qo: bool,
    pub is_in_osm: bool,
    pub is_in_oda: bool,
    pub is_in_dgeq: bool,
    pub is_in_rqa: bool,
    /// RQRR odonym (`odonyme_recompose_normal_*`, with the discriminator), linking to the road segments
    pub rqrr_name: Option<String>,
    pub is_in_rqrr: bool,
    pub note: Option<String>,

    // Status fields (consolidated from separate tables)
    pub is_ignored: bool,
    pub ignored_reason: Option<String>,
    pub is_errored: bool,
    pub error_reason: Option<String>,
    pub is_missing_discriminator: bool,
}

impl CombinedStreet {
    /// Create a new combined street record
    pub fn new(parsed_street: &ParsedStreet) -> Self {
        Self {
            id: None,
            uuid: None,
            municipality_code: Some(parsed_street.municipality_code),
            borough_code: None,
            corrected: Some(parsed_street.corrected.clone()),
            normalized: parsed_street.normalized.clone(),
            generic: parsed_street.generic.clone(),
            generic_normalized: parsed_street.generic_normalized.clone(),
            specific: parsed_street.specific.clone(),
            specific_normalized: parsed_street.specific_normalized.clone(),
            determinant: parsed_street.determinant.clone(),
            determinant_normalized: parsed_street.determinant_normalized.clone(),
            orientation: parsed_street.orientation.clone(),
            orientation_normalized: parsed_street.orientation_normalized.clone(),
            discriminator: parsed_street.discriminator.clone(),
            discriminator_normalized: parsed_street.discriminator_normalized.clone(),
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: parsed_street.number.is_some(),
            number: parsed_street.number,
            number_suffix: parsed_street.number_suffix.clone(),
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: false,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
        }
    }

    /// Set source flags
    pub fn with_sources(
        mut self,
        property_registry: bool,
        quebec_odonyms: bool,
        openstreetmap: bool,
        stat_can_oda: bool,
        dgeq: bool,
        rqa: bool,
    ) -> Self {
        self.is_in_pr = property_registry;
        self.is_in_qo = quebec_odonyms;
        self.is_in_osm = openstreetmap;
        self.is_in_oda = stat_can_oda;
        self.is_in_dgeq = dgeq;
        self.is_in_rqa = rqa;
        self
    }

    /// Set source names
    pub fn with_source_names(
        mut self,
        property_registry: Option<&str>,
        openstreetmap: Option<&str>,
        rqa: Option<&str>,
        stat_can_oda: Option<&str>,
        quebec_odonym: Option<&str>,
        dgeq_odonym_no: Option<i32>,
    ) -> Self {
        self.pr_name = property_registry.map(|s| s.to_string());
        self.osm_name = openstreetmap.map(|s| s.to_string());
        self.rqa_name = rqa.map(|s| s.to_string());
        self.oda_name = stat_can_oda.map(|s| s.to_string());
        self.qo_name = quebec_odonym.map(|s| s.to_string());
        self.dgeq_odonym_no_sequence = dgeq_odonym_no;
        self
    }

    /// Set the RQRR odonym, and the RQRR flag when present
    pub fn with_rqrr_name(mut self, rqrr_name: Option<&str>) -> Self {
        self.is_in_rqrr = rqrr_name.is_some();
        self.rqrr_name = rqrr_name.map(|s| s.to_string());
        self
    }

    /// Set alternate names
    pub fn with_alt_names(mut self, alt_names: Vec<String>) -> Self {
        if !alt_names.is_empty() {
            self.alt_names = Some(alt_names);
        }
        self
    }

    /// Set numeric street properties
    pub fn with_numeric_properties(
        mut self,
        is_number: bool,
        number: Option<i32>,
        number_suffix: Option<&str>,
    ) -> Self {
        self.is_number = is_number;
        self.number = number;
        self.number_suffix = number_suffix.map(|s| s.to_string());
        self
    }

    /// Set note
    pub fn with_note(mut self, note: &str) -> Self {
        self.note = Some(note.to_string());
        self
    }

    /// Set status flags for ignored street
    pub fn with_ignored_status(mut self, is_ignored: bool, reason: Option<&str>) -> Self {
        self.is_ignored = is_ignored;
        self.ignored_reason = reason.map(|s| s.to_string());
        self
    }

    /// Set status flags for errored street
    pub fn with_errored_status(mut self, is_errored: bool, reason: Option<&str>) -> Self {
        self.is_errored = is_errored;
        self.error_reason = reason.map(|s| s.to_string());
        self
    }

    /// Set status flag for missing discriminator
    pub fn with_missing_discriminator(mut self, is_missing: bool) -> Self {
        self.is_missing_discriminator = is_missing;
        self
    }
}
