use serde::{Deserialize, Serialize};

/// Represents an errored street name record that needs correction at the data source level
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedError {
    // Auto-generated fields
    pub id: Option<i32>,

    // Regular fields
    pub normalized: String,
    pub municipality_code: i32,
    pub borough_code: Option<String>,
    pub reason: Option<String>,

    // Street names from each data source
    pub property_registry_name: Option<String>,
    pub openstreetmap_name: Option<String>,
    pub aq_route_name: Option<String>,
    pub stat_can_oda_name: Option<String>,
    pub quebec_odonym_name: Option<String>,
    pub dgeq_odonym_no_sequence: Option<i32>,

    // Track which sources this street name appears in
    pub in_property_registry: bool,
    pub in_quebec_odonyms: bool,
    pub in_openstreetmap: bool,
    pub in_stat_can_oda: bool,
    pub in_dgeq: bool,
    pub in_adresses_quebec: bool,
}

impl CombinedError {
    /// Create a new errored street record
    pub fn new(
        normalized: &str,
        municipality_code: i32,
        borough_code: Option<&str>,
        reason: Option<&str>,
    ) -> Self {
        Self {
            id: None,
            normalized: normalized.to_string(),
            municipality_code,
            borough_code: borough_code.map(|s| s.to_string()),
            reason: reason.map(|s| s.to_string()),
            property_registry_name: None,
            openstreetmap_name: None,
            aq_route_name: None,
            stat_can_oda_name: None,
            quebec_odonym_name: None,
            dgeq_odonym_no_sequence: None,
            in_property_registry: false,
            in_quebec_odonyms: false,
            in_openstreetmap: false,
            in_stat_can_oda: false,
            in_dgeq: false,
            in_adresses_quebec: false,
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
        self.property_registry_name = property_registry.map(|s| s.to_string());
        self.openstreetmap_name = openstreetmap.map(|s| s.to_string());
        self.aq_route_name = aq_route.map(|s| s.to_string());
        self.stat_can_oda_name = stat_can_oda.map(|s| s.to_string());
        self.quebec_odonym_name = quebec_odonym.map(|s| s.to_string());
        self.dgeq_odonym_no_sequence = dgeq_odonym_no;
        self
    }
}

/// Database representation of an errored street name record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbCombinedError {
    pub id: i32,
    pub normalized: String,
    pub municipality_code: i32,
    pub borough_code: Option<String>,
    pub reason: Option<String>,
    pub property_registry_name: Option<String>,
    pub openstreetmap_name: Option<String>,
    pub aq_route_name: Option<String>,
    pub stat_can_oda_name: Option<String>,
    pub quebec_odonym_name: Option<String>,
    pub dgeq_odonym_no_sequence: Option<i32>,
    pub in_property_registry: bool,
    pub in_quebec_odonyms: bool,
    pub in_openstreetmap: bool,
    pub in_stat_can_oda: bool,
    pub in_dgeq: bool,
    pub in_adresses_quebec: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combined_error() {
        let error = CombinedError::new(
            "rue test",
            46078,
            None,
            Some("Missing street type information"),
        )
        .with_sources(true, false, true, false, false, false)
        .with_source_names(Some("RUE TEST"), Some("Rue Test"), None, None, None, None);

        assert_eq!(error.normalized, "rue test");
        assert_eq!(error.municipality_code, 46078);
        assert_eq!(
            error.reason,
            Some("Missing street type information".to_string())
        );
        assert_eq!(error.in_property_registry, true);
        assert_eq!(error.in_openstreetmap, true);
        assert_eq!(error.property_registry_name, Some("RUE TEST".to_string()));
        assert_eq!(error.openstreetmap_name, Some("Rue Test".to_string()));
    }
}
