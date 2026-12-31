use serde::{Deserialize, Serialize};

use super::parsed_street::ParsedStreet;
/// Combined street record that works for both database insertion and retrieval
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "database", derive(sqlx::FromRow))]
pub struct CombinedStreet {
    // Auto-generated fields
    pub id: Option<i32>,
    pub uuid: Option<String>,

    // Regular fields
    pub municipality_code: Option<i32>,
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
    /// Language of the name, `fr` or `en`: the order of its parts when it is rebuilt; set from the normalized name
    /// when the street is saved without it
    pub language: Option<String>,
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
            language: None,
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

    /// Add the sources of `other`: the street is in each source either street is in, and takes the source
    /// names it lacks
    pub fn with_missing_sources_of(mut self, other: &CombinedStreet) -> Self {
        self.is_in_pr |= other.is_in_pr;
        self.is_in_qo |= other.is_in_qo;
        self.is_in_osm |= other.is_in_osm;
        self.is_in_oda |= other.is_in_oda;
        self.is_in_dgeq |= other.is_in_dgeq;
        self.is_in_rqa |= other.is_in_rqa;
        self.is_in_rqrr |= other.is_in_rqrr;
        self.pr_name = self.pr_name.or_else(|| other.pr_name.clone());
        self.osm_name = self.osm_name.or_else(|| other.osm_name.clone());
        self.rqa_name = self.rqa_name.or_else(|| other.rqa_name.clone());
        self.oda_name = self.oda_name.or_else(|| other.oda_name.clone());
        self.qo_name = self.qo_name.or_else(|| other.qo_name.clone());
        self.dgeq_odonym_no_sequence = self
            .dgeq_odonym_no_sequence
            .or(other.dgeq_odonym_no_sequence);
        self.rqrr_name = self.rqrr_name.or_else(|| other.rqrr_name.clone());
        self
    }

    /// Remove the sources in which the street has one of the names `is_removed`, or the DGEQ number `dgeq_odonym_no`,
    /// with their names. A source without a name is kept.
    pub fn without_sources_named(
        mut self,
        is_removed: impl Fn(&str) -> bool,
        dgeq_odonym_no: Option<i32>,
    ) -> Self {
        for (is_in, name) in [
            (&mut self.is_in_pr, &mut self.pr_name),
            (&mut self.is_in_osm, &mut self.osm_name),
            (&mut self.is_in_rqa, &mut self.rqa_name),
            (&mut self.is_in_oda, &mut self.oda_name),
            (&mut self.is_in_qo, &mut self.qo_name),
            (&mut self.is_in_rqrr, &mut self.rqrr_name),
        ] {
            if name.as_deref().is_some_and(&is_removed) {
                *is_in = false;
                *name = None;
            }
        }
        if dgeq_odonym_no.is_some() && self.dgeq_odonym_no_sequence == dgeq_odonym_no {
            self.is_in_dgeq = false;
            self.dgeq_odonym_no_sequence = None;
        }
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
}
