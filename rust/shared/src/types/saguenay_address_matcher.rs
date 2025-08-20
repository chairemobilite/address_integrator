//! Types and parsers for the Saguenay address matching tool

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// CSV record from the Saguenay region file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaguenayAddressCsvRecord {
    #[serde(rename = "access-code")]
    pub access_code: String,
    pub address: String,
    pub municipality_name: String,
    pub postal_code: String,
    pub strate: String,
}

/// Parsed address components from the Saguenay CSV
#[derive(Debug, Clone)]
pub struct ParsedSaguenayAddress {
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
pub struct SaguenayAddressMatchResult {
    #[serde(rename = "access-code")]
    pub access_code: String,
    pub address: String,
    pub municipality_name: String,
    pub postal_code: String,
    pub strate: String,

    // Matched data from combined_addresses
    pub combined_address_id: Option<i32>,
    pub id_provinc: Option<String>,
    pub match_status: String, // "FOUND", "NOT_FOUND", "MULTIPLE", "ERROR"
    pub match_details: Option<String>, // Additional details about the match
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

impl ParsedSaguenayAddress {
    /// Parse a Saguenay address string into components
    pub fn parse(csv_record: &SaguenayAddressCsvRecord) -> Result<Self, String> {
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

            return Ok(ParsedSaguenayAddress {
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

            return Ok(ParsedSaguenayAddress {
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

            return Ok(ParsedSaguenayAddress {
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

            return Ok(ParsedSaguenayAddress {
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

            return Ok(ParsedSaguenayAddress {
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

            return Ok(ParsedSaguenayAddress {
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

    fn create_test_record(address: &str) -> SaguenayAddressCsvRecord {
        SaguenayAddressCsvRecord {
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
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(5));
        assert_eq!(parsed.civic_number, 123);
        assert_eq!(parsed.civic_number_suffix, Some("B".to_string()));
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_unit_civic_suffix() {
        // Pattern: "1-750A Street Name" -> unit=1, civic=750, suffix=A
        let record = create_test_record("1-750A Rue Georges-Vanier");
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(1));
        assert_eq!(parsed.civic_number, 750);
        assert_eq!(parsed.civic_number_suffix, Some("A".to_string()));
        assert_eq!(parsed.street_name, "Rue Georges-Vanier");
    }

    #[test]
    fn test_parse_unit_civic() {
        // Pattern: "8-1139 Street Name" -> unit=8, civic=1139
        let record = create_test_record("8-1139 Rue des Roitelets");
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(8));
        assert_eq!(parsed.civic_number, 1139);
        assert_eq!(parsed.civic_number_suffix, None);
        assert_eq!(parsed.street_name, "Rue des Roitelets");
    }

    #[test]
    fn test_parse_letter_civic() {
        // Pattern: "B-123 Street Name" -> civic=123, suffix=B
        let record = create_test_record("B-1169 Boulevard du Saguenay Est");
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, None);
        assert_eq!(parsed.civic_number, 1169);
        assert_eq!(parsed.civic_number_suffix, Some("B".to_string()));
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_civic_suffix() {
        // Pattern: "123A Street Name" -> civic=123, suffix=A
        let record = create_test_record("756A Boulevard du Saguenay Est");
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, None);
        assert_eq!(parsed.civic_number, 756);
        assert_eq!(parsed.civic_number_suffix, Some("A".to_string()));
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_simple_civic() {
        // Pattern: "123 Street Name" -> civic=123
        let record = create_test_record("736 Boulevard du Saguenay Est");
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, None);
        assert_eq!(parsed.civic_number, 736);
        assert_eq!(parsed.civic_number_suffix, None);
        assert_eq!(parsed.street_name, "Boulevard du Saguenay Est");
    }

    #[test]
    fn test_parse_complex_street_name() {
        // Test with more complex street names
        let record = create_test_record("2A-680 Rue Duberger (Chicoutimi)");
        let parsed = ParsedSaguenayAddress::parse(&record).unwrap();

        assert_eq!(parsed.unit_number, Some(2));
        assert_eq!(parsed.civic_number, 680);
        assert_eq!(parsed.civic_number_suffix, Some("A".to_string()));
        assert_eq!(parsed.street_name, "Rue Duberger (Chicoutimi)");
    }

    #[test]
    fn test_parse_invalid_address() {
        let record = create_test_record("Invalid Address Format");
        let result = ParsedSaguenayAddress::parse(&record);

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Could not parse address"));
    }
}
