use serde::{Deserialize, Serialize};

/// Action types for street validation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum CombinedStreetValidationType {
    /// Keep the street name as is (no changes)
    Keep,
    /// Replace with a similar name found in other sources
    Replace,
    /// Add as an alternate name to another street
    AddAlternate,
    /// Ignore this street name for all municipalities
    IgnoreAll,
    /// Ignore this street name only for the current municipality
    IgnoreMunicipality,
    /// Ignore this street name (street touches boundary but not in municipality)
    IgnoreBoundary,
    /// Add to the investigate/validate later list
    ValidateLater,
    /// Edit the street name
    Edit,
    /// Mark as proposed or under construction (recheck in the future)
    Future,
}

impl std::str::FromStr for CombinedStreetValidationType {
    type Err = String;

    /// Convert from string to enum
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "keep" => Ok(Self::Keep),
            "replace" => Ok(Self::Replace),
            "add_alternate" => Ok(Self::AddAlternate),
            "ignore_all" => Ok(Self::IgnoreAll),
            "ignore_municipality" => Ok(Self::IgnoreMunicipality),
            "ignore_boundary" => Ok(Self::IgnoreBoundary),
            "validate_later" => Ok(Self::ValidateLater),
            "edit" => Ok(Self::Edit),
            "future" => Ok(Self::Future),
            _ => Err(format!("Unknown street validation type: {s}")),
        }
    }
}

impl CombinedStreetValidationType {
    /// Convert enum to string
    pub fn to_str(&self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Replace => "replace",
            Self::AddAlternate => "add_alternate",
            Self::IgnoreAll => "ignore_all",
            Self::IgnoreMunicipality => "ignore_municipality",
            Self::IgnoreBoundary => "ignore_boundary",
            Self::ValidateLater => "validate_later",
            Self::Edit => "edit",
            Self::Future => "future",
        }
    }
}

/// Street validation record that works for database retrieval only (simplified)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CombinedStreetValidationSimplified {
    pub id: Option<i32>,
    pub combined_street_id: Option<i32>,
    pub municipality_code: i32,
    pub action: String,
    pub old_normalized: Option<String>,
    pub new_normalized: Option<String>,
}

/// Street validation record for both database insertion and retrieval
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CombinedStreetValidation {
    // Auto-generated fields
    pub id: Option<i32>,

    // Regular fields
    pub combined_street_id: Option<i32>,
    pub action: String,
    pub action_details: Option<String>,
    pub specific_similarity_percentage: Option<i16>,
    pub global_similarity_percentage: Option<i16>,
    pub municipality_code: i32,
    pub related_to_pr: bool,
    pub related_to_qo: bool,
    pub related_to_osm: bool,
    pub related_to_oda: bool,
    pub related_to_dgeq: bool,
    pub related_to_rqa: bool,
    pub related_to_rqrr: bool,
    pub old_normalized: Option<String>,
    pub new_normalized: Option<String>,
}

impl CombinedStreetValidation {
    /// Create a new street validation record
    pub fn new(
        action_type: CombinedStreetValidationType,
        municipality_code: i32,
        old_normalized: Option<&str>,
        new_normalized: Option<&str>,
    ) -> Self {
        Self {
            id: None,
            combined_street_id: None,
            action: action_type.to_str().to_string(),
            action_details: None,
            specific_similarity_percentage: None,
            global_similarity_percentage: None,
            municipality_code,
            related_to_pr: false,
            related_to_qo: false,
            related_to_osm: false,
            related_to_oda: false,
            related_to_dgeq: false,
            related_to_rqa: false,
            related_to_rqrr: false,
            old_normalized: old_normalized.map(|s| s.to_string()),
            new_normalized: new_normalized.map(|s| s.to_string()),
        }
    }

    /// Set the related sources flags
    pub fn with_related_sources(
        mut self,
        property_registry: bool,
        quebec_odonyms: bool,
        openstreetmap: bool,
        stat_can_oda: bool,
        dgeq: bool,
        rqa: bool,
    ) -> Self {
        self.related_to_pr = property_registry;
        self.related_to_qo = quebec_odonyms;
        self.related_to_osm = openstreetmap;
        self.related_to_oda = stat_can_oda;
        self.related_to_dgeq = dgeq;
        self.related_to_rqa = rqa;
        self
    }

    /// Set the RQRR related source flag
    pub fn with_related_rqrr(mut self, rqrr: bool) -> Self {
        self.related_to_rqrr = rqrr;
        self
    }

    /// Set the similarity percentages
    pub fn with_similarity(
        mut self,
        core_similarity: Option<i16>,
        global_similarity: Option<i16>,
    ) -> Self {
        self.specific_similarity_percentage = core_similarity;
        self.global_similarity_percentage = global_similarity;
        self
    }

    /// Set the action details
    pub fn with_action_details(mut self, details: &str) -> Self {
        self.action_details = Some(details.to_string());
        self
    }

    /// Set the combined street ID
    pub fn with_combined_id(mut self, id: i32) -> Self {
        self.combined_street_id = Some(id);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combined_street_validation_type_conversion() {
        assert_eq!(
            "keep".parse::<CombinedStreetValidationType>().ok(),
            Some(CombinedStreetValidationType::Keep)
        );
        assert_eq!(
            "replace".parse::<CombinedStreetValidationType>().ok(),
            Some(CombinedStreetValidationType::Replace)
        );
        assert_eq!(
            "add_alternate".parse::<CombinedStreetValidationType>().ok(),
            Some(CombinedStreetValidationType::AddAlternate)
        );
        assert_eq!(
            "ignore_all".parse::<CombinedStreetValidationType>().ok(),
            Some(CombinedStreetValidationType::IgnoreAll)
        );
        assert_eq!(
            "ignore_municipality"
                .parse::<CombinedStreetValidationType>()
                .ok(),
            Some(CombinedStreetValidationType::IgnoreMunicipality)
        );
        assert_eq!(
            "validate_later"
                .parse::<CombinedStreetValidationType>()
                .ok(),
            Some(CombinedStreetValidationType::ValidateLater)
        );
        assert_eq!(
            "edit".parse::<CombinedStreetValidationType>().ok(),
            Some(CombinedStreetValidationType::Edit)
        );
        assert_eq!("unknown".parse::<CombinedStreetValidationType>().ok(), None);

        assert_eq!(CombinedStreetValidationType::Keep.to_str(), "keep");
        assert_eq!(CombinedStreetValidationType::Replace.to_str(), "replace");
        assert_eq!(
            CombinedStreetValidationType::AddAlternate.to_str(),
            "add_alternate"
        );
        assert_eq!(
            CombinedStreetValidationType::IgnoreAll.to_str(),
            "ignore_all"
        );
        assert_eq!(
            CombinedStreetValidationType::IgnoreMunicipality.to_str(),
            "ignore_municipality"
        );
        assert_eq!(
            CombinedStreetValidationType::IgnoreBoundary.to_str(),
            "ignore_boundary"
        );
        assert_eq!(
            CombinedStreetValidationType::ValidateLater.to_str(),
            "validate_later"
        );
        assert_eq!(CombinedStreetValidationType::Edit.to_str(), "edit");
    }

    #[test]
    fn test_combined_street_validation_builder() {
        let record = CombinedStreetValidation::new(
            CombinedStreetValidationType::Replace,
            66023,
            Some("old street name"),
            Some("new street name"),
        )
        .with_related_sources(true, false, true, false, true, false)
        .with_similarity(Some(86), Some(72))
        .with_action_details("Replaced due to official name")
        .with_combined_id(123);

        assert_eq!(record.action, "replace");
        assert_eq!(record.municipality_code, 66023);
        assert_eq!(record.old_normalized, Some("old street name".to_string()));
        assert_eq!(record.new_normalized, Some("new street name".to_string()));
        assert_eq!(record.combined_street_id, Some(123));
        assert_eq!(
            record.action_details,
            Some("Replaced due to official name".to_string())
        );
        assert_eq!(record.specific_similarity_percentage, Some(86));
        assert_eq!(record.global_similarity_percentage, Some(72));

        assert!(record.related_to_pr);
        assert!(!record.related_to_qo);
        assert!(record.related_to_osm);
        assert!(!record.related_to_oda);
        assert!(record.related_to_dgeq);
        assert!(!record.related_to_rqa);
    }
}
