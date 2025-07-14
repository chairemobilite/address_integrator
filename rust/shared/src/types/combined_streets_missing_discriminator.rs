use serde::{Deserialize, Serialize};

/// Represents a street name record that needs a discriminator to be added
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedStreetMissingDiscriminator {
    // Auto-generated fields
    pub id: Option<i32>,

    // Regular fields
    pub normalized: String,
    pub municipality_code: i32,
}

impl CombinedStreetMissingDiscriminator {
    /// Create a new missing discriminator street record
    pub fn new(normalized: &str, municipality_code: i32) -> Self {
        Self {
            id: None,
            normalized: normalized.to_string(),
            municipality_code,
        }
    }
}

/// Database representation of a missing discriminator street name record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbCombinedStreetMissingDiscriminator {
    pub id: i32,
    pub normalized: String,
    pub municipality_code: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combined_street_missing_discriminator() {
        let missing_discriminator =
            CombinedStreetMissingDiscriminator::new("rue saint-jean", 46078);

        assert_eq!(missing_discriminator.normalized, "rue saint-jean");
        assert_eq!(missing_discriminator.municipality_code, 46078);
        assert_eq!(missing_discriminator.id, None);
    }

    #[test]
    fn test_db_combined_street_missing_discriminator() {
        let db_record = DbCombinedStreetMissingDiscriminator {
            id: 1,
            normalized: "rue saint-jean".to_string(),
            municipality_code: 46078,
        };

        assert_eq!(db_record.id, 1);
        assert_eq!(db_record.normalized, "rue saint-jean");
        assert_eq!(db_record.municipality_code, 46078);
    }
}
