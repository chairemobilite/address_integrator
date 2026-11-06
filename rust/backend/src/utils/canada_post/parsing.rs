//! Parsing of the Canada Post responses: address components, street name, civic number and unit

use super::*;

/// Parse address components (municipality, province, postal code) from Canada Post description
/// Description format examples:
/// - "Bassin, QC, G4T 0J5"
/// - "L'Étang-du-Nord, QC"  
/// - "Montreal, QC, H2X 3Y7"
pub(super) fn parse_address_components(
    description: &str,
) -> (Option<String>, Option<String>, Option<String>) {
    let parts: Vec<&str> = description.split(',').map(|s| s.trim()).collect();

    let mut municipality = None;
    let mut province = None;
    let mut postal_code = None;

    match parts.len() {
        3 => {
            // Format: "Municipality, Province, PostalCode"
            municipality = Some(parts[0].to_string());
            province = Some(parts[1].to_string());
            postal_code = Some(parts[2].to_string());
        }
        2 => {
            // Format: "Municipality, Province" or "Municipality, PostalCode"
            municipality = Some(parts[0].to_string());
            // Check if second part looks like a postal code (contains digits and letters)
            let second_part = parts[1];
            if second_part.len() >= 6 && second_part.chars().any(|c| c.is_ascii_digit()) {
                postal_code = Some(second_part.to_string());
            } else {
                province = Some(second_part.to_string());
            }
        }
        1 => {
            // Single component - could be municipality, province, or postal code
            let single = parts[0];
            if single.len() <= 3 && single.chars().all(|c| c.is_ascii_alphabetic()) {
                // Likely a province code like "QC"
                province = Some(single.to_string());
            } else if single.len() >= 6 && single.chars().any(|c| c.is_ascii_digit()) {
                // Likely a postal code
                postal_code = Some(single.to_string());
            } else {
                // Likely a municipality name
                municipality = Some(single.to_string());
            }
        }
        _ => {
            // Unexpected format, try to parse what we can
            if !parts.is_empty() {
                municipality = Some(parts[0].to_string());
            }
        }
    }

    (municipality, province, postal_code)
}

/// Extract street name from Canada Post response by removing unit/civic number and suffix
/// Examples:
/// - "123A Rue Saint-Laurent" -> "Rue Saint-Laurent"
/// - "456-789 Boul. de la Montagne" -> "Boul. de la Montagne"
/// - "100 1re Avenue Nord" -> "1re Avenue Nord"
pub(super) fn extract_street_name_from_canada_post_response(
    street_address: &str,
) -> Option<String> {
    // Regex to match: optional unit (digits + optional dash), civic number, optional suffix, then capture the rest
    // Pattern: ^(\d+-)?\d+[A-Za-z]?\s+(.+)$
    let re = Regex::new(r"^(?:\d+-)?(?:\d+[A-Za-z]?)\s+(.+)$").ok()?;

    if let Some(captures) = re.captures(street_address.trim()) {
        if let Some(street_part) = captures.get(1) {
            return Some(street_part.as_str().trim().to_string());
        }
    }

    // If regex doesn't match, return None
    None
}

/// Extract and compare civic number and suffix from Canada Post response
/// Returns true only if both civic number, suffix, and unit presence match exactly
pub(super) fn extract_and_compare_civic_number_with_unit(
    canada_post_address: &str,
    input_civic_number: i32,
    input_civic_suffix: Option<&str>,
    input_unit_number: Option<i32>,
) -> bool {
    // Regex to extract unit number, civic number and suffix from Canada Post response
    // Pattern: optional unit (digits + dash), then civic number, then optional suffix
    // Examples: "123A", "456-789B", "100", "789-456"
    let re = match Regex::new(r"^(?:(\d+)-)?(\d+)([A-Za-z]?)\s") {
        Ok(regex) => regex,
        Err(_) => return false,
    };

    if let Some(captures) = re.captures(canada_post_address.trim()) {
        // Extract unit number (group 1)
        let canada_post_unit = captures.get(1).and_then(|m| m.as_str().parse::<i32>().ok());

        // Extract civic number (group 2)
        let canada_post_civic_str = captures.get(2).map(|m| m.as_str()).unwrap_or("");
        let canada_post_civic_number: i32 = match canada_post_civic_str.parse() {
            Ok(num) => num,
            Err(_) => return false,
        };

        // Extract suffix (group 3, empty string if none)
        let canada_post_suffix = captures.get(3).map(|m| m.as_str()).unwrap_or("");

        // Compare civic numbers
        if canada_post_civic_number != input_civic_number {
            return false;
        }

        // Compare unit numbers - both must be present or both must be absent
        if canada_post_unit != input_unit_number {
            return false;
        }

        // Compare suffixes - both must be present or both must be absent
        match (input_civic_suffix, canada_post_suffix.is_empty()) {
            (None, true) => true, // Both have no suffix
            (Some(input_suffix), false) => {
                // Both have suffixes, compare them (case-insensitive)
                input_suffix.trim().to_lowercase() == canada_post_suffix.trim().to_lowercase()
            }
            _ => false, // One has suffix, the other doesn't
        }
    } else {
        false // Couldn't parse Canada Post address
    }
}

/// Extract civic number and suffix from Canada Post response for caching
pub(super) fn extract_civic_components_for_cache(
    canada_post_response: &str,
) -> (Option<i32>, Option<String>) {
    static CIVIC_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^(\d+)([A-Za-z]?)\s+").expect("Civic component regex should be valid")
    });

    if let Some(captures) = CIVIC_REGEX.captures(canada_post_response) {
        let civic_number = captures.get(1).and_then(|m| m.as_str().parse::<i32>().ok());

        let civic_suffix = captures
            .get(2)
            .map(|m| m.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        (civic_number, civic_suffix)
    } else {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_address_components() {
        // Test full format: Municipality, Province, PostalCode
        let (municipality, province, postal_code) = parse_address_components("Bassin, QC, G4T 0J5");
        assert_eq!(municipality, Some("Bassin".to_string()));
        assert_eq!(province, Some("QC".to_string()));
        assert_eq!(postal_code, Some("G4T 0J5".to_string()));

        // Test Municipality, Province format
        let (municipality, province, postal_code) = parse_address_components("L'Étang-du-Nord, QC");
        assert_eq!(municipality, Some("L'Étang-du-Nord".to_string()));
        assert_eq!(province, Some("QC".to_string()));
        assert_eq!(postal_code, None);

        // Test single municipality name
        let (municipality, province, postal_code) = parse_address_components("Montreal");
        assert_eq!(municipality, Some("Montreal".to_string()));
        assert_eq!(province, None);
        assert_eq!(postal_code, None);

        // Test single province code
        let (municipality, province, postal_code) = parse_address_components("QC");
        assert_eq!(municipality, None);
        assert_eq!(province, Some("QC".to_string()));
        assert_eq!(postal_code, None);

        // Test single postal code
        let (municipality, province, postal_code) = parse_address_components("H2X 3Y7");
        assert_eq!(municipality, None);
        assert_eq!(province, None);
        assert_eq!(postal_code, Some("H2X 3Y7".to_string()));
    }

    #[test]
    fn test_extract_and_compare_civic_number_with_unit() {
        // Test exact match - no units, no suffixes
        assert!(extract_and_compare_civic_number_with_unit(
            "123 Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test exact match - both have same unit and no suffix
        assert!(extract_and_compare_civic_number_with_unit(
            "12-460 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test exact match - both have same unit and same suffix
        assert!(extract_and_compare_civic_number_with_unit(
            "12-460A Ch Avila-Arseneau",
            460,
            Some("A"),
            Some(12)
        ));

        // Test mismatch - input has unit, Canada Post doesn't (THE BUG WE'RE FIXING)
        assert!(!extract_and_compare_civic_number_with_unit(
            "460 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test mismatch - Canada Post has unit, input doesn't
        assert!(!extract_and_compare_civic_number_with_unit(
            "12-460 Ch Avila-Arseneau",
            460,
            None,
            None
        ));

        // Test mismatch - different unit numbers
        assert!(!extract_and_compare_civic_number_with_unit(
            "15-460 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test mismatch - same unit, different civic numbers
        assert!(!extract_and_compare_civic_number_with_unit(
            "12-456 Ch Avila-Arseneau",
            460,
            None,
            Some(12)
        ));

        // Test mismatch - same unit and civic, different suffixes
        assert!(!extract_and_compare_civic_number_with_unit(
            "12-460A Ch Avila-Arseneau",
            460,
            Some("B"),
            Some(12)
        ));

        // Test case sensitivity for suffixes
        assert!(extract_and_compare_civic_number_with_unit(
            "12-460A Ch Avila-Arseneau",
            460,
            Some("a"),
            Some(12)
        ));

        // Test malformed addresses
        assert!(!extract_and_compare_civic_number_with_unit(
            "Ch Avila-Arseneau", // No civic number
            460,
            None,
            Some(12)
        ));
        assert!(!extract_and_compare_civic_number_with_unit(
            "", // Empty string
            460,
            None,
            Some(12)
        ));
    }

    #[test]
    fn test_extract_and_compare_civic_number_legacy_cases() {
        // Test cases that were covered by the old function, now using the new function

        // Test exact match - both have no suffix, no units
        assert!(extract_and_compare_civic_number_with_unit(
            "123 Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test exact match - both have same suffix, no units
        assert!(extract_and_compare_civic_number_with_unit(
            "123A Rue Saint-Laurent",
            123,
            Some("A"),
            None
        ));
        assert!(extract_and_compare_civic_number_with_unit(
            "123B Rue Saint-Laurent",
            123,
            Some("b"), // Case insensitive
            None
        ));

        // Test mismatch - different civic numbers
        assert!(!extract_and_compare_civic_number_with_unit(
            "456 Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test mismatch - input has suffix, Canada Post doesn't
        assert!(!extract_and_compare_civic_number_with_unit(
            "8 Allée Conrad-Miousse",
            8,
            Some("B"),
            None
        ));

        // Test mismatch - Canada Post has suffix, input doesn't
        assert!(!extract_and_compare_civic_number_with_unit(
            "123A Rue Saint-Laurent",
            123,
            None,
            None
        ));

        // Test mismatch - different suffixes
        assert!(!extract_and_compare_civic_number_with_unit(
            "123A Rue Saint-Laurent",
            123,
            Some("B"),
            None
        ));

        // Test with unit numbers in CP response but no units expected (should fail)
        assert!(!extract_and_compare_civic_number_with_unit(
            "456-123 Boul. de la Montagne",
            123,
            None,
            None
        ));

        // Test with unit numbers in CP response but no suffix expected (should fail)
        assert!(!extract_and_compare_civic_number_with_unit(
            "456-123A Boul. de la Montagne",
            123,
            Some("A"),
            None
        ));

        // Test malformed addresses
        assert!(!extract_and_compare_civic_number_with_unit(
            "Rue Saint-Laurent", // No civic number
            123,
            None,
            None
        ));
        assert!(!extract_and_compare_civic_number_with_unit(
            "", // Empty string
            123, None, None
        ));
    }

    #[test]
    fn test_extract_street_name_from_canada_post_response() {
        // Test basic civic number and street name
        assert_eq!(
            extract_street_name_from_canada_post_response("123 Rue Saint-Laurent"),
            Some("Rue Saint-Laurent".to_string())
        );

        // Test civic number with suffix
        assert_eq!(
            extract_street_name_from_canada_post_response("123A Rue Saint-Laurent"),
            Some("Rue Saint-Laurent".to_string())
        );

        // Test unit number with civic number
        assert_eq!(
            extract_street_name_from_canada_post_response("456-789 Boul. de la Montagne"),
            Some("Boul. de la Montagne".to_string())
        );

        // Test numbered street
        assert_eq!(
            extract_street_name_from_canada_post_response("100 1re Avenue Nord"),
            Some("1re Avenue Nord".to_string())
        );

        // Test with extra whitespace
        assert_eq!(
            extract_street_name_from_canada_post_response("  123   Rue   Saint-Laurent  "),
            Some("Rue   Saint-Laurent".to_string())
        );

        // Test cases that should return None
        assert_eq!(
            extract_street_name_from_canada_post_response("Rue Saint-Laurent"), // No civic number
            None
        );

        assert_eq!(
            extract_street_name_from_canada_post_response("123"), // Only civic number
            None
        );
    }
}
