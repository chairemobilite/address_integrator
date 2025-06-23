use serde::{Deserialize, Serialize};

/// Represents an ignored street name record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedStreetIgnored {
    // Auto-generated fields
    pub id: Option<i32>,

    // Regular fields
    pub normalized: String,
    pub municipality_code: Option<i32>,
    pub reason: Option<String>,
}

impl CombinedStreetIgnored {
    /// Create a new ignored street name record
    pub fn new(normalized: &str, municipality_code: Option<i32>, reason: Option<&str>) -> Self {
        Self {
            id: None,
            normalized: normalized.to_string(),
            municipality_code,
            reason: reason.map(|s| s.to_string()),
        }
    }

    /// Create a global ignore (applies to all municipalities)
    pub fn global(normalized: &str, reason: Option<&str>) -> Self {
        Self::new(normalized, None, reason)
    }

    /// Create a municipality-specific ignore
    pub fn for_municipality(
        normalized: &str,
        municipality_code: i32,
        reason: Option<&str>,
    ) -> Self {
        Self::new(normalized, Some(municipality_code), reason)
    }
}

/// Database representation of an ignored street name record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbCombinedStreetIgnored {
    pub id: i32,
    pub normalized: String,
    pub municipality_code: Option<i32>,
    pub reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combined_street_ignored() {
        // Test global ignore
        let global_ignore =
            CombinedStreetIgnored::global("RUE PRIVEE", Some("Common private road designation"));
        assert_eq!(global_ignore.normalized, "RUE PRIVEE");
        assert_eq!(global_ignore.municipality_code, None);
        assert_eq!(
            global_ignore.reason,
            Some("Common private road designation".to_string())
        );

        // Test municipality-specific ignore
        let municipality_ignore = CombinedStreetIgnored::for_municipality(
            "CHEMIN SAISONNIER",
            66023,
            Some("Seasonal road not maintained"),
        );
        assert_eq!(municipality_ignore.normalized, "CHEMIN SAISONNIER");
        assert_eq!(municipality_ignore.municipality_code, Some(66023));
        assert_eq!(
            municipality_ignore.reason,
            Some("Seasonal road not maintained".to_string())
        );
    }

    #[test]
    fn test_db_combined_street_ignored() {
        let db_record = DbCombinedStreetIgnored {
            id: 1,
            normalized: "RUE PRIVEE".to_string(),
            municipality_code: None,
            reason: Some("Common private road designation".to_string()),
        };

        assert_eq!(db_record.id, 1);
        assert_eq!(db_record.normalized, "RUE PRIVEE");
        assert_eq!(db_record.municipality_code, None);
        assert_eq!(
            db_record.reason,
            Some("Common private road designation".to_string())
        );
    }
}
