use serde::{Deserialize, Serialize};

/// Combined street record that works for both database insertion and retrieval
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CombinedStreet {
    // Auto-generated fields
    pub id: Option<i32>,
    pub uuid: Option<String>,

    // Regular fields
    pub municipality_code: i32,
    pub borough_code: Option<String>,
    pub corrected_street_name: String, // remove abbreviations like "st/ste" -> "saint/e" and "ième" -> "e"
    pub normalized_street_name: String,
    pub generic: Option<String>,
    pub generic_normalized: Option<String>,
    pub specific: Option<String>,
    pub specific_normalized: Option<String>,
    pub determinant: Option<String>,
    pub determinant_normalized: Option<String>,
    pub orientation: Option<String>,
    pub orientation_normalized: Option<String>,
    pub postal_full_name: Option<String>,
    pub sign_name: Option<String>,
    pub postal_municipality_name: Option<String>,
    pub alt_names: Option<Vec<String>>,
    pub is_number: bool,
    pub number: Option<i32>,
    pub number_suffix: Option<String>,
    pub property_registry_street_name: Option<String>,
    pub openstreetmap_street_name: Option<String>,
    pub aq_route_street_name: Option<String>,
    pub stat_can_oda_street_name: Option<String>,
    pub quebec_odonym_name: Option<String>,
    pub dgeq_odonym_no_sequence: Option<i32>,
    pub in_property_registry: bool,
    pub in_quebec_odonyms: bool,
    pub in_openstreetmap: bool,
    pub in_stat_can_oda: bool,
    pub in_dgeq: bool,
    pub in_adresses_quebec: bool,
    pub note: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct ParsedStreetName {
    pub municipality_code: i32,
    pub original: String,
    pub corrected: String, // remove abbreviations like "st/ste" -> "saint/e" and "ième" -> "e"
    pub normalized: String,
    pub generic: Option<String>,
    pub generic_normalized: Option<String>,
    pub specific: Option<String>,
    pub specific_normalized: Option<String>,
    pub determinant: Option<String>,
    pub determinant_normalized: Option<String>,
    pub orientation: Option<String>,
    pub orientation_normalized: Option<String>,
    pub number: Option<i32>,
    pub number_suffix: Option<String>,
}

impl CombinedStreet {
    /// Create a new combined street record
    pub fn new(parsed_street_name: &ParsedStreetName) -> Self {
        Self {
            id: None,
            uuid: None,
            municipality_code: parsed_street_name.municipality_code,
            borough_code: None,
            corrected_street_name: parsed_street_name.corrected.clone(),
            normalized_street_name: parsed_street_name.normalized.clone(),
            generic: parsed_street_name.generic.clone(),
            generic_normalized: parsed_street_name.generic_normalized.clone(),
            specific: parsed_street_name.specific.clone(),
            specific_normalized: parsed_street_name.specific_normalized.clone(),
            determinant: parsed_street_name.determinant.clone(),
            determinant_normalized: parsed_street_name.determinant_normalized.clone(),
            orientation: parsed_street_name.orientation.clone(),
            orientation_normalized: parsed_street_name.orientation_normalized.clone(),
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: parsed_street_name.number.is_some(),
            number: parsed_street_name.number,
            number_suffix: parsed_street_name.number_suffix.clone(),
            property_registry_street_name: None,
            openstreetmap_street_name: None,
            aq_route_street_name: None,
            stat_can_oda_street_name: None,
            quebec_odonym_name: None,
            dgeq_odonym_no_sequence: None,
            in_property_registry: false,
            in_quebec_odonyms: false,
            in_openstreetmap: false,
            in_stat_can_oda: false,
            in_dgeq: false,
            in_adresses_quebec: false,
            note: None,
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
        adresses_quebec: bool,
    ) -> Self {
        self.in_property_registry = property_registry;
        self.in_quebec_odonyms = quebec_odonyms;
        self.in_openstreetmap = openstreetmap;
        self.in_stat_can_oda = stat_can_oda;
        self.in_dgeq = dgeq;
        self.in_adresses_quebec = adresses_quebec;
        self
    }

    /// Set source names
    pub fn with_source_names(
        mut self,
        property_registry: Option<&str>,
        openstreetmap: Option<&str>,
        aq_route: Option<&str>,
        stat_can_oda: Option<&str>,
        quebec_odonym: Option<&str>,
        dgeq_odonym_no: Option<i32>,
    ) -> Self {
        self.property_registry_street_name = property_registry.map(|s| s.to_string());
        self.openstreetmap_street_name = openstreetmap.map(|s| s.to_string());
        self.aq_route_street_name = aq_route.map(|s| s.to_string());
        self.stat_can_oda_street_name = stat_can_oda.map(|s| s.to_string());
        self.quebec_odonym_name = quebec_odonym.map(|s| s.to_string());
        self.dgeq_odonym_no_sequence = dgeq_odonym_no;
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
}
