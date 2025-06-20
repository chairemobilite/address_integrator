use serde::{Deserialize, Serialize};

/// Represents an ignored street name record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedStreetIgnored {
    // Auto-generated fields
    pub id: Option<i32>,

    // Regular fields
    pub homogenized_street_name: String,
    pub municipality_code: Option<i32>,
    pub reason: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl CombinedStreetIgnored {
    /// Create a new ignored street name record
    pub fn new(
        homogenized_street_name: &str,
        municipality_code: Option<i32>,
        reason: Option<&str>,
    ) -> Self {
        Self {
            id: None,
            homogenized_street_name: homogenized_street_name.to_string(),
            municipality_code,
            reason: reason.map(|s| s.to_string()),
            created_at: None,
            updated_at: None,
        }
    }

    /// Create a global ignore (applies to all municipalities)
    pub fn global(homogenized_street_name: &str, reason: Option<&str>) -> Self {
        Self::new(homogenized_street_name, None, reason)
    }

    /// Create a municipality-specific ignore
    pub fn for_municipality(
        homogenized_street_name: &str,
        municipality_code: i32,
        reason: Option<&str>,
    ) -> Self {
        Self::new(homogenized_street_name, Some(municipality_code), reason)
    }
}

/// Database representation of an ignored street name record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbCombinedStreetIgnored {
    pub id: i32,
    pub homogenized_street_name: String,
    pub municipality_code: Option<i32>,
    pub reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combined_street_ignored() {
        // Test global ignore
        let global_ignore =
            CombinedStreetIgnored::global("RUE PRIVEE", Some("Common private road designation"));
        assert_eq!(global_ignore.homogenized_street_name, "RUE PRIVEE");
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
        assert_eq!(
            municipality_ignore.homogenized_street_name,
            "CHEMIN SAISONNIER"
        );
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
            homogenized_street_name: "RUE PRIVEE".to_string(),
            municipality_code: None,
            reason: Some("Common private road designation".to_string()),
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        assert_eq!(db_record.id, 1);
        assert_eq!(db_record.homogenized_street_name, "RUE PRIVEE");
        assert_eq!(db_record.municipality_code, None);
        assert_eq!(
            db_record.reason,
            Some("Common private road designation".to_string())
        );
    }
}
