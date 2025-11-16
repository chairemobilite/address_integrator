/// Format postal code with space (e.g., "G4T8A8" -> "G4T 8A8")
pub fn format_postal_code_with_space(postal_code: &str) -> String {
    let clean_postal = postal_code.replace(" ", "").to_uppercase();
    if clean_postal.len() == 6 {
        format!("{} {}", &clean_postal[0..3], &clean_postal[3..6])
    } else {
        postal_code.to_string() // Return as-is if not standard 6-character format
    }
}

/// Format unabbreviated address line1 with unit, civic number, civic suffix, and corrected street name
/// Format: [unit]-[civicNumber][civicNumberSuffix] [correctedStreetName]
/// If there is no unit, the dash is omitted.
pub fn format_unabbreviated_address_unit_civic_suffix_with_street_name(
    unit_number: Option<i32>,
    civic_number: Option<i32>,
    civic_number_suffix: Option<&str>,
    corrected_street_name: Option<&str>,
) -> Option<String> {
    // Ensure we have at least civic number and street name
    let civic_num = civic_number?;
    let street_name = corrected_street_name?;

    let mut parts = Vec::new();

    // Add unit with dash if present
    if let Some(unit) = unit_number {
        parts.push(format!("{}-", unit));
    }

    // Add civic number
    let mut civic_part = civic_num.to_string();

    // Add civic suffix if present
    if let Some(suffix) = civic_number_suffix {
        if !suffix.trim().is_empty() {
            civic_part.push_str(suffix);
        }
    }

    parts.push(civic_part);
    parts.push(" ".to_string());
    parts.push(street_name.to_string());

    Some(parts.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_postal_code_with_space() {
        // Test unformatted postal code
        assert_eq!(format_postal_code_with_space("H2X3Y7"), "H2X 3Y7");

        // Test already formatted postal code
        assert_eq!(format_postal_code_with_space("H2X 3Y7"), "H2X 3Y7");

        // Test lowercase postal code
        assert_eq!(format_postal_code_with_space("h2x3y7"), "H2X 3Y7");

        // Test with extra spaces
        assert_eq!(format_postal_code_with_space("H2X  3Y7"), "H2X 3Y7");

        // Test invalid length (should return as-is)
        assert_eq!(format_postal_code_with_space("H2X"), "H2X");
        assert_eq!(format_postal_code_with_space("H2X3Y7A"), "H2X3Y7A");
    }

    #[test]
    fn test_format_unabbreviated_address_unit_civic_suffix_with_street_name() {
        // Test with unit, civic number, suffix, and street name
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                Some(5),
                Some(1548),
                Some("A"),
                Some("Rue Baudelaire")
            ),
            Some("5-1548A Rue Baudelaire".to_string())
        );

        // Test without unit (no dash)
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                None,
                Some(1548),
                Some("A"),
                Some("Rue Baudelaire")
            ),
            Some("1548A Rue Baudelaire".to_string())
        );

        // Test without civic suffix
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                Some(3),
                Some(123),
                None,
                Some("Avenue des Pins")
            ),
            Some("3-123 Avenue des Pins".to_string())
        );

        // Test without unit and without suffix
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                None,
                Some(456),
                None,
                Some("Boulevard Saint-Laurent")
            ),
            Some("456 Boulevard Saint-Laurent".to_string())
        );

        // Test with empty suffix (should be ignored)
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                None,
                Some(789),
                Some(""),
                Some("Chemin de la Côte-des-Neiges")
            ),
            Some("789 Chemin de la Côte-des-Neiges".to_string())
        );

        // Test missing civic number (should return None)
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                Some(1),
                None,
                Some("A"),
                Some("Rue Test")
            ),
            None
        );

        // Test missing street name (should return None)
        assert_eq!(
            format_unabbreviated_address_unit_civic_suffix_with_street_name(
                Some(1),
                Some(123),
                Some("A"),
                None
            ),
            None
        );
    }
}
