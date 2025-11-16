//! Types and parsers for the survey address matching tool

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// CSV record from the survey address file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurveyAddressCsvRecord {
    #[serde(rename = "access-code")]
    pub access_code: String,
    pub address: String,
    pub municipality_name: String,
    pub postal_code: String,
    pub strate: String,
}

/// Parsed address components from the survey CSV
#[derive(Debug, Clone)]
pub struct ParsedSurveyAddress {
    pub original_address: String,
    pub unit_number: Option<i32>,
    pub civic_number: i32,
    pub civic_number_suffix: Option<String>,
    pub street_name: String,
    pub municipality_name: String,
    pub postal_code: String,
}

/// Output record with matched data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurveyAddressMatchResult {
    #[serde(rename = "access-code")]
    pub access_code: String,
    pub strate: String,
    pub combined_address_id: Option<i32>,
    pub combined_street_id: Option<i32>,
    pub id_provinc: Option<String>,
    pub municipality_code: Option<i32>,
    pub unit_number: Option<i32>,
    pub civic_number: Option<i32>,
    pub civic_number_suffix: Option<String>,
    pub corrected_name: Option<String>, // from combined_streets table
    pub postal_municipality_name: Option<String>,
    pub postal_code: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub geog_changed_entrance_aligned: Option<bool>,
    pub geog_approximate: Option<bool>,
    pub geog_approximate_max_error_distance_m: Option<i32>,
    pub municipality_name: Option<String>, // from quebec_municipalities table
    pub full_street_address_line1: Option<String>, // formatted address line 1
    pub original_address: String,          // from original CSV
    pub original_municipality_name: String, // from original CSV
    pub original_postal_code: String,      // from original CSV
}

// Regex patterns for address parsing
static UNIT_SUFFIX_CIVIC_PATTERN: Lazy<Regex> = Lazy::new(|| {
    // Matches patterns like "5B-123" or "2A-456"
    Regex::new(r"^(\d+)([A-Za-z])-(\d+)\s+(.+)$").unwrap()
});

static UNIT_CIVIC_PATTERN: Lazy<Regex> = Lazy::new(|| {
    // Matches patterns like "8-1139" or "12-456" (unit-civic without suffix)
    Regex::new(r"^(\d+)-(\d+)\s+(.+)$").unwrap()
});

static UNIT_CIVIC_SUFFIX_PATTERN: Lazy<Regex> = Lazy::new(|| {
    // Matches patterns like "1-750A" or "10-750A" (unit-civic with suffix)
    Regex::new(r"^(\d+)-(\d+)([A-Za-z])\s+(.+)$").unwrap()
});

static LETTER_CIVIC_PATTERN: Lazy<Regex> = Lazy::new(|| {
    // Matches patterns like "B-123" or "A-456"
    Regex::new(r"^([A-Za-z])-(\d+)\s+(.+)$").unwrap()
});

static CIVIC_SUFFIX_PATTERN: Lazy<Regex> = Lazy::new(|| {
    // Matches patterns like "123A" or "456B"
    Regex::new(r"^(\d+)([A-Za-z])\s+(.+)$").unwrap()
});

static SIMPLE_CIVIC_PATTERN: Lazy<Regex> = Lazy::new(|| {
    // Matches patterns like "123" or "456"
    Regex::new(r"^(\d+)\s+(.+)$").unwrap()
});

impl ParsedSurveyAddress {
    /// Parse a survey address string into components
    pub fn parse(csv_record: &SurveyAddressCsvRecord) -> Result<Self, String> {
        let address = &csv_record.address;

        // Try different patterns in order of specificity

        // Pattern 1: "5B-123 Street Name" -> unit=5, civic=123, suffix=B
        if let Some(caps) = UNIT_SUFFIX_CIVIC_PATTERN.captures(address) {
            let unit = caps[1]
                .parse::<i32>()
                .map_err(|e| format!("Invalid unit number: {}", e))?;
            let suffix = caps[2].to_string();
            let civic = caps[3]
                .parse::<i32>()
                .map_err(|e| format!("Invalid civic number: {}", e))?;
            let street_name = caps[4].to_string();

            return Ok(ParsedSurveyAddress {
                original_address: address.clone(),
                unit_number: Some(unit),
                civic_number: civic,
                civic_number_suffix: Some(suffix),
                street_name,
                municipality_name: csv_record.municipality_name.clone(),
                postal_code: csv_record.postal_code.clone(),
            });
        }

        // Pattern 2: "1-750A Street Name" -> unit=1, civic=750, suffix=A
        if let Some(caps) = UNIT_CIVIC_SUFFIX_PATTERN.captures(address) {
            let unit = caps[1]
                .parse::<i32>()
                .map_err(|e| format!("Invalid unit number: {}", e))?;
            let civic = caps[2]
                .parse::<i32>()
                .map_err(|e| format!("Invalid civic number: {}", e))?;
            let suffix = caps[3].to_string();
            let street_name = caps[4].to_string();

            return Ok(ParsedSurveyAddress {
                original_address: address.clone(),
                unit_number: Some(unit),
                civic_number: civic,
                civic_number_suffix: Some(suffix),
                street_name,
                municipality_name: csv_record.municipality_name.clone(),
                postal_code: csv_record.postal_code.clone(),
            });
        }

        // Pattern 3: "8-1139 Street Name" -> unit=8, civic=1139
        if let Some(caps) = UNIT_CIVIC_PATTERN.captures(address) {
            let unit = caps[1]
                .parse::<i32>()
                .map_err(|e| format!("Invalid unit number: {}", e))?;
            let civic = caps[2]
                .parse::<i32>()
                .map_err(|e| format!("Invalid civic number: {}", e))?;
            let street_name = caps[3].to_string();

            return Ok(ParsedSurveyAddress {
                original_address: address.clone(),
                unit_number: Some(unit),
                civic_number: civic,
                civic_number_suffix: None,
                street_name,
                municipality_name: csv_record.municipality_name.clone(),
                postal_code: csv_record.postal_code.clone(),
            });
        }

        // Pattern 4: "B-123 Street Name" -> civic=123, suffix=B
        if let Some(caps) = LETTER_CIVIC_PATTERN.captures(address) {
            let suffix = caps[1].to_string();
            let civic = caps[2]
                .parse::<i32>()
                .map_err(|e| format!("Invalid civic number: {}", e))?;
            let street_name = caps[3].to_string();

            return Ok(ParsedSurveyAddress {
                original_address: address.clone(),
                unit_number: None,
                civic_number: civic,
                civic_number_suffix: Some(suffix),
                street_name,
                municipality_name: csv_record.municipality_name.clone(),
                postal_code: csv_record.postal_code.clone(),
            });
        }

        // Pattern 5: "123A Street Name" -> civic=123, suffix=A
        if let Some(caps) = CIVIC_SUFFIX_PATTERN.captures(address) {
            let civic = caps[1]
                .parse::<i32>()
                .map_err(|e| format!("Invalid civic number: {}", e))?;
            let suffix = caps[2].to_string();
            let street_name = caps[3].to_string();

            return Ok(ParsedSurveyAddress {
                original_address: address.clone(),
                unit_number: None,
                civic_number: civic,
                civic_number_suffix: Some(suffix),
                street_name,
                municipality_name: csv_record.municipality_name.clone(),
                postal_code: csv_record.postal_code.clone(),
            });
        }

        // Pattern 6: "123 Street Name" -> civic=123
        if let Some(caps) = SIMPLE_CIVIC_PATTERN.captures(address) {
            let civic = caps[1]
                .parse::<i32>()
                .map_err(|e| format!("Invalid civic number: {}", e))?;
            let street_name = caps[2].to_string();

            return Ok(ParsedSurveyAddress {
                original_address: address.clone(),
                unit_number: None,
                civic_number: civic,
                civic_number_suffix: None,
                street_name,
                municipality_name: csv_record.municipality_name.clone(),
                postal_code: csv_record.postal_code.clone(),
            });
        }

        Err(format!("Could not parse address: {}", address))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_record(address: &str) -> SurveyAddressCsvRecord {
        SurveyAddressCsvRecord {
            access_code: "test-123".to_string(),
            address: address.to_string(),
            municipality_name: "Saguenay".to_string(),
            postal_code: "G7H 1L3".to_string(),
            strate: "1".to_string(),
        }
    }

    #[test]
    fn test_parse_unit_suffix_civic() {
        // Pattern: "5B-123 Street Name" -> unit=5, civic=123, suffix=B
        let record = create_test_record("5B-123 Boulevard du Saguenay Est");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(5));
        assert_eq!(parsed.civic_number, 123);
        assert_eq!(parsed.civic_number_suffix, Some("B".to_string()));
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_unit_civic_suffix() {
        // Pattern: "1-750A Street Name" -> unit=1, civic=750, suffix=A
        let record = create_test_record("1-750A Rue Georges-Vanier");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(1));
        assert_eq!(parsed.civic_number, 750);
        assert_eq!(parsed.civic_number_suffix, Some("A".to_string()));
        assert_eq!(parsed.street_name, "Rue Georges-Vanier");
    }

    #[test]
    fn test_parse_unit_civic() {
        // Pattern: "8-1139 Street Name" -> unit=8, civic=1139
        let record = create_test_record("8-1139 Rue des Roitelets");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(8));
        assert_eq!(parsed.civic_number, 1139);
        assert_eq!(parsed.civic_number_suffix, None);
        assert_eq!(parsed.street_name, "Rue des Roitelets");
    }

    #[test]
    fn test_parse_letter_civic() {
        // Pattern: "B-123 Street Name" -> civic=123, suffix=B
        let record = create_test_record("B-1169 Boulevard du Saguenay Est");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, None);
        assert_eq!(parsed.civic_number, 1169);
        assert_eq!(parsed.civic_number_suffix, Some("B".to_string()));
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_civic_suffix() {
        // Pattern: "123A Street Name" -> civic=123, suffix=A
        let record = create_test_record("756A Boulevard du Saguenay Est");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, None);
        assert_eq!(parsed.civic_number, 756);
        assert_eq!(parsed.civic_number_suffix, Some("A".to_string()));
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_simple_civic() {
        // Pattern: "123 Street Name" -> civic=123
        let record = create_test_record("736 Boulevard du Saguenay Est");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, None);
        assert_eq!(parsed.civic_number, 736);
        assert_eq!(parsed.civic_number_suffix, None);
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_complex_street_name() {
        // Test with more complex street names
        let record = create_test_record("2A-680 Rue Duberger (Chicoutimi)");
        let parsed = ParsedSurveyAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(2));
        assert_eq!(parsed.civic_number, 680);
        assert_eq!(parsed.civic_number_suffix, Some("A".to_string()));
        assert_eq!(parsed.street_name, "Rue Duberger (Chicoutimi)");
    }

    #[test]
    fn test_parse_invalid_address() {
        let record = create_test_record("Invalid Address Format");
        let result = ParsedSurveyAddress::parse(&record);

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Could not parse address"));
    }
}
