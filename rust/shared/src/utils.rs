/// Format postal code with space (e.g., "G4T8A8" -> "G4T 8A8")
pub fn format_postal_code_with_space(postal_code: &str) -> String {
    let clean_postal = postal_code.replace(" ", "").to_uppercase();
    if clean_postal.len() == 6 {
        format!("{} {}", &clean_postal[0..3], &clean_postal[3..6])
    } else {
        postal_code.to_string() // Return as-is if not standard 6-character format
    }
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
}
