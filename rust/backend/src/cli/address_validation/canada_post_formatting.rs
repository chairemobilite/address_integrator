use anyhow::Result;
use shared::config::{
    CANADA_POST_ORIENTATION_ABBREVIATIONS, CANADA_POST_STREET_GENERIC_ABBREVIATIONS,
};
use shared::types::address_validation::UniqueAddress;
use shared::types::combined_streets::CombinedStreet;
use shared::utils::format_postal_code_with_space;

/// Build abbreviated street name for comparison (public version)
/// This creates the same abbreviated format that we send to Canada Post for comparison
pub fn build_abbreviated_street_name_for_comparison(street: &CombinedStreet) -> String {
    build_abbreviated_street_name(street)
}

/// Build unabbreviated street name for flexible comparison with Canada Post responses
/// This creates the full version without abbreviations for cases where CP returns full names
pub fn build_unabbreviated_street_name_for_comparison(street: &CombinedStreet) -> String {
    build_unabbreviated_street_name(street)
}

/// Build street name from parsed components, abbreviating only generic and orientation
/// This is more precise than regex replacement on the whole street name
/// Formats without periods for Canada Post compatibility
fn build_abbreviated_street_name(street: &CombinedStreet) -> String {
    let mut parts = Vec::new();

    // Handle numbered streets (e.g., "3e Rang", "1re Avenue")
    if street.is_number {
        if let (Some(number), Some(suffix)) = (&street.number, &street.number_suffix) {
            parts.push(format!("{}{}", number, suffix));
        } else if let Some(number) = &street.number {
            parts.push(number.to_string());
        }
    }

    // Add generic (abbreviated if found in mapping, no periods for Canada Post)
    if let Some(generic) = &street.generic {
        let abbreviated_generic = CANADA_POST_STREET_GENERIC_ABBREVIATIONS
            .get(generic.as_str())
            .map(|abbrev| abbrev.to_string())
            .unwrap_or_else(|| generic.clone());
        parts.push(abbreviated_generic);
    }

    // Add determinant (no abbreviation, preserve original case)
    if let Some(determinant) = &street.determinant {
        parts.push(determinant.clone());
    }

    // Add specific (no abbreviation, preserve original case)
    if let Some(specific) = &street.specific {
        parts.push(specific.clone());
    }

    // Add orientation (abbreviated if found in mapping)
    if let Some(orientation) = &street.orientation {
        let abbreviated_orientation = CANADA_POST_ORIENTATION_ABBREVIATIONS
            .get(orientation.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| orientation.clone());
        parts.push(abbreviated_orientation);
    }

    // Add discriminator if present (no abbreviation)
    if let Some(discriminator) = &street.discriminator {
        parts.push(format!("({})", discriminator));
    }

    // If we couldn't build from components, fall back to corrected name
    if parts.is_empty() {
        street.corrected.as_deref().unwrap_or("Unknown").to_string()
    } else {
        // Smart join: don't add space after parts ending with apostrophe
        let mut result = String::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                // Check if the previous part ends with an apostrophe
                if let Some(prev_part) = parts.get(i - 1) {
                    if !prev_part.ends_with('\'') {
                        result.push(' ');
                    }
                }
            }
            result.push_str(part);
        }
        result
    }
}

/// Build street name from parsed components WITHOUT abbreviations
/// This creates the full version for flexible comparison with Canada Post responses
fn build_unabbreviated_street_name(street: &CombinedStreet) -> String {
    let mut parts = Vec::new();

    // Handle numbered streets (e.g., "3e Rang", "1re Avenue")
    if street.is_number {
        if let (Some(number), Some(suffix)) = (&street.number, &street.number_suffix) {
            parts.push(format!("{}{}", number, suffix));
        } else if let Some(number) = &street.number {
            parts.push(number.to_string());
        }
    }

    // Add generic WITHOUT abbreviation (use original case)
    if let Some(generic) = &street.generic {
        parts.push(generic.clone());
    }

    // Add determinant (no abbreviation, preserve original case)
    if let Some(determinant) = &street.determinant {
        parts.push(determinant.clone());
    }

    // Add specific (no abbreviation, preserve original case)
    if let Some(specific) = &street.specific {
        parts.push(specific.clone());
    }

    // Add orientation WITHOUT abbreviation (use original case)
    if let Some(orientation) = &street.orientation {
        parts.push(orientation.clone());
    }

    // Add discriminator if present (no abbreviation)
    if let Some(discriminator) = &street.discriminator {
        parts.push(format!("({})", discriminator));
    }

    // If we couldn't build from components, fall back to corrected name
    if parts.is_empty() {
        street.corrected.as_deref().unwrap_or("Unknown").to_string()
    } else {
        // Smart join: don't add space after parts ending with apostrophe
        let mut result = String::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                // Check if the previous part ends with an apostrophe
                if let Some(prev_part) = parts.get(i - 1) {
                    if !prev_part.ends_with('\'') {
                        result.push(' ');
                    }
                }
            }
            result.push_str(part);
        }
        result
    }
}

/// Format an address for Canada Post validation
/// Uses DGEQ postal municipality name when available, falls back to regular municipality name
/// Format: [UNIT-]CIVIC_NUMBER[CIVIC_NUMBER_SUFFIX] corrected_street_name, postal_municipality_name, QC[, POSTAL_CODE]
pub async fn format_address_for_canada_post(
    street: &CombinedStreet,
    address: &UniqueAddress,
    fallback_municipality_name: &str,
) -> Result<String> {
    // Use postal information directly from the address (more efficient than separate DB call)
    // This uses the postal info already included in the DGEQ addresses view

    // Check for civic number suffix starting with a number (should warn)
    if let Some(suffix) = &address.civic_number_suffix {
        if !suffix.is_empty() && suffix.chars().next().unwrap().is_numeric() {
            eprintln!(
                "⚠️  Warning: Civic number suffix '{}' starts with a number for address {} {} - this may be incorrect",
                suffix,
                address.civic_number,
                street.corrected.as_deref().unwrap_or("Unknown")
            );
        }
    }

    // Build address components
    let mut address_parts = Vec::new();

    // Add unit number if present (with dash)
    if let Some(unit) = address.unit_number {
        address_parts.push(format!("{}-", unit));
    }

    // Add civic number
    address_parts.push(address.civic_number.to_string());

    // Add civic number suffix if present
    if let Some(suffix) = &address.civic_number_suffix {
        if !suffix.trim().is_empty() {
            address_parts.push(suffix.trim().to_string());
        }
    }

    // Combine civic components (without spaces between number and suffix)
    let civic_and_suffix = match address.civic_number_suffix.as_deref().map(str::trim) {
        Some(suffix) if !suffix.is_empty() => format!("{}{}", address.civic_number, suffix),
        _ => address.civic_number.to_string(),
    };
    let civic_part = match address.unit_number {
        // Unit case: "123-456A" (unit-civic+suffix)
        Some(unit) => format!("{}-{}", unit, civic_and_suffix),
        // No unit case: "456A" (civic+suffix)
        None => civic_and_suffix,
    };

    // Build street name from components and abbreviate only generic and orientation
    let abbreviated_street_name = build_abbreviated_street_name(street);

    // Determine municipality name to use - prefer postal municipality name from DGEQ
    let municipality_name = address
        .postal_municipality_name
        .as_deref()
        .unwrap_or(fallback_municipality_name);

    // Build final address with abbreviated street name
    let mut final_address = format!(
        "{} {}, {}, QC",
        civic_part, abbreviated_street_name, municipality_name
    );

    // Add postal code if available from DGEQ (formatted with space)
    if let Some(postal_code) = &address.postal_code {
        if !postal_code.trim().is_empty() {
            let formatted_postal = format_postal_code_with_space(postal_code.trim());
            final_address.push_str(&format!(", {}", formatted_postal));
        }
    }

    Ok(final_address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::types::address_validation::UniqueAddress;
    use shared::types::combined_streets::CombinedStreet;

    #[tokio::test]
    async fn test_format_address_basic() {
        let street = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("Boulevard Saint-Laurent Ouest".to_string()),
            normalized: "boulevard saint-laurent ouest".to_string(),
            generic: Some("Boulevard".to_string()),
            generic_normalized: Some("boulevard".to_string()),
            specific: Some("Saint-Laurent".to_string()),
            specific_normalized: Some("saint-laurent".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: Some("Ouest".to_string()),
            orientation_normalized: Some("ouest".to_string()),
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: false,
            number: None,
            number_suffix: None,
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let address = UniqueAddress::new_with_postal(
            123,
            None,
            Some("A".to_string()),
            "boulevard saint-laurent ouest".to_string(),
            1023,
            Some("H2X 3Y7".to_string()),
            Some("Montreal".to_string()),
        );

        // Note: This test would need a test database for full functionality
        // For now, it tests the structure without database connection
        let result = format_address_for_canada_post(&street, &address, "Test Municipality").await;

        // The function should not panic and should return a formatted string
        assert!(result.is_ok());
        let formatted = result.unwrap();
        assert!(formatted.contains("123A"));
        // Should contain abbreviated forms (French abbreviations for Quebec)
        assert!(formatted.contains("Boul")); // Boulevard -> Boul (French without period for CP)
        assert!(formatted.contains("O")); // Ouest -> O
        assert!(formatted.contains("QC"));
    }

    #[test]
    fn test_build_abbreviated_street_name() {
        let street = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("Boulevard Saint-Laurent Ouest".to_string()),
            normalized: "boulevard saint-laurent ouest".to_string(),
            generic: Some("Boulevard".to_string()),
            generic_normalized: Some("boulevard".to_string()),
            specific: Some("Saint-Laurent".to_string()),
            specific_normalized: Some("saint-laurent".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: Some("Ouest".to_string()),
            orientation_normalized: Some("ouest".to_string()),
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: false,
            number: None,
            number_suffix: None,
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let abbreviated = build_abbreviated_street_name(&street);

        // Should be: "Boul Saint-Laurent O" (no period for Canada Post compatibility)
        assert_eq!(abbreviated, "Boul Saint-Laurent O");
        assert!(abbreviated.contains("Boul")); // Generic abbreviated without period
        assert!(abbreviated.contains("Saint-Laurent")); // Specific unchanged
        assert!(abbreviated.contains("O")); // Orientation abbreviated
    }

    #[test]
    fn test_build_abbreviated_street_name_with_determinant() {
        let street = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("Rue de la Montagne".to_string()),
            normalized: "rue de la montagne".to_string(),
            generic: Some("Rue".to_string()),
            generic_normalized: Some("rue".to_string()),
            specific: Some("Montagne".to_string()),
            specific_normalized: Some("montagne".to_string()),
            determinant: Some("de la".to_string()),
            determinant_normalized: Some("de la".to_string()),
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: false,
            number: None,
            number_suffix: None,
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let abbreviated = build_abbreviated_street_name(&street);

        // Should be: "Rue de la Montagne" (no period since "Rue" == "Rue")
        assert_eq!(abbreviated, "Rue de la Montagne");
        assert!(abbreviated.contains("Rue")); // Generic not abbreviated
        assert!(abbreviated.contains("de la")); // Determinant unchanged
        assert!(abbreviated.contains("Montagne")); // Specific unchanged
    }

    #[test]
    fn test_build_abbreviated_street_name_with_apostrophe() {
        let street_with_apostrophe = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("Chemin de l'Istorlet".to_string()),
            normalized: "chemin de l'istorlet".to_string(),
            generic: Some("Chemin".to_string()),
            generic_normalized: Some("chemin".to_string()),
            specific: Some("Istorlet".to_string()),
            specific_normalized: Some("istorlet".to_string()),
            determinant: Some("de l'".to_string()),
            determinant_normalized: Some("de l'".to_string()),
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: false,
            number: None,
            number_suffix: None,
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let abbreviated = build_abbreviated_street_name(&street_with_apostrophe);

        // Should be: "Ch de l'Istorlet" (no space after apostrophe)
        assert_eq!(abbreviated, "Ch de l'Istorlet");
        assert!(abbreviated.contains("de l'Istorlet")); // No space after apostrophe
        assert!(!abbreviated.contains("de l' Istorlet")); // Should NOT have space after apostrophe
    }

    #[test]
    fn test_build_abbreviated_street_name_numbered_streets() {
        // Test numbered street like "3e Rang"
        let numbered_street = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("3e Rang".to_string()),
            normalized: "3e rang".to_string(),
            generic: Some("Rang".to_string()),
            generic_normalized: Some("rang".to_string()),
            specific: None, // Specific is empty because number was extracted
            specific_normalized: None,
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: true, // This indicates it's a numbered street
            number: Some(3), // The extracted number
            number_suffix: Some("e".to_string()), // The extracted suffix
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let abbreviated = build_abbreviated_street_name(&numbered_street);

        // Should be: "3e Rang" (number + suffix + generic)
        assert_eq!(abbreviated, "3e Rang");
        assert!(abbreviated.contains("3e")); // Number with suffix preserved
        assert!(abbreviated.contains("Rang")); // Generic preserved

        // Test another numbered street like "1re Avenue"
        let numbered_avenue = CombinedStreet {
            id: Some(2),
            uuid: Some("test-uuid-2".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("1re Avenue".to_string()),
            normalized: "1re avenue".to_string(),
            generic: Some("Avenue".to_string()),
            generic_normalized: Some("avenue".to_string()),
            specific: None,
            specific_normalized: None,
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: true,
            number: Some(1),
            number_suffix: Some("re".to_string()),
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let abbreviated_avenue = build_abbreviated_street_name(&numbered_avenue);

        // Should be: "1re Av" (number + suffix + abbreviated generic)
        assert_eq!(abbreviated_avenue, "1re Av");
        assert!(abbreviated_avenue.contains("1re")); // Number with suffix preserved
        assert!(abbreviated_avenue.contains("Av")); // Generic abbreviated
    }

    #[test]
    fn test_build_unabbreviated_street_name() {
        // Test numbered street like "3e Chemin" (unabbreviated)
        let numbered_chemin = CombinedStreet {
            id: Some(3),
            uuid: Some("test-uuid-3".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("3e Chemin du Lac-Bouchard".to_string()),
            normalized: "3e chemin du lac-bouchard".to_string(),
            generic: Some("Chemin".to_string()),
            generic_normalized: Some("chemin".to_string()),
            specific: Some("Lac-Bouchard".to_string()),
            specific_normalized: Some("lac-bouchard".to_string()),
            determinant: Some("du".to_string()),
            determinant_normalized: Some("du".to_string()),
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: true,
            number: Some(3),
            number_suffix: Some("e".to_string()),
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let unabbreviated = build_unabbreviated_street_name(&numbered_chemin);

        // Should be: "3e Chemin du Lac-Bouchard" (number + suffix + full generic + determinant + specific)
        assert_eq!(unabbreviated, "3e Chemin du Lac-Bouchard");
        assert!(unabbreviated.contains("3e")); // Number with suffix preserved
        assert!(unabbreviated.contains("Chemin")); // Generic NOT abbreviated
        assert!(unabbreviated.contains("du")); // Determinant preserved
        assert!(unabbreviated.contains("Lac-Bouchard")); // Specific preserved

        // Compare with abbreviated version
        let abbreviated = build_abbreviated_street_name(&numbered_chemin);
        assert_eq!(abbreviated, "3e Ch du Lac-Bouchard"); // Should be abbreviated
        assert_ne!(abbreviated, unabbreviated); // Should be different
    }

    #[test]
    fn test_build_abbreviated_street_name_consistency() {
        // Test case with Boulevard abbreviation (no period for Canada Post)
        let street_with_abbreviation = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("Boulevard René-Lévesque".to_string()),
            normalized: "boulevard rene-levesque".to_string(),
            generic: Some("Boulevard".to_string()),
            generic_normalized: Some("boulevard".to_string()),
            specific: Some("René-Lévesque".to_string()),
            specific_normalized: Some("rene-levesque".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: false,
            number: None,
            number_suffix: None,
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let abbreviated_without_period = build_abbreviated_street_name(&street_with_abbreviation);
        assert_eq!(abbreviated_without_period, "Boul René-Lévesque");
        assert!(abbreviated_without_period.contains("Boul")); // No period for Canada Post compatibility

        // Test case where generic is not abbreviated (Place == Place)
        let street_no_abbreviation = CombinedStreet {
            id: Some(1),
            uuid: Some("test-uuid".to_string()),
            municipality_code: Some(1023),
            borough_code: None,
            corrected: Some("Place Ville-Marie".to_string()),
            normalized: "place ville-marie".to_string(),
            generic: Some("Place".to_string()),
            generic_normalized: Some("place".to_string()),
            specific: Some("Ville-Marie".to_string()),
            specific_normalized: Some("ville-marie".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            postal_full_name: None,
            sign_name: None,
            postal_municipality_name: None,
            alt_names: None,
            is_number: false,
            number: None,
            number_suffix: None,
            pr_name: None,
            osm_name: None,
            rqa_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };

        let non_abbreviated = build_abbreviated_street_name(&street_no_abbreviation);
        assert_eq!(non_abbreviated, "Place Ville-Marie");
        assert!(non_abbreviated.contains("Place")); // Generic unchanged since Place == Place
        assert!(!non_abbreviated.contains(".")); // Confirm no periods
    }

    #[tokio::test]
    async fn test_format_address_civic_part() {
        let street = CombinedStreet {
            normalized: "rue principale".to_string(),
            generic: Some("Rue".to_string()),
            specific: Some("Principale".to_string()),
            ..Default::default()
        };
        // (unit, suffix, expected start of the formatted address)
        let cases = [
            (None, None, "123 Rue"),
            (None, Some("A"), "123A Rue"),
            (None, Some(" "), "123 Rue"),
            (Some(5), None, "5-123 Rue"),
            (Some(5), Some(" b "), "5-123b Rue"),
        ];
        for (unit, suffix, expected) in cases {
            let address = UniqueAddress::new_with_postal(
                123,
                unit,
                suffix.map(str::to_string),
                "rue principale".to_string(),
                1023,
                Some("H2X 3Y7".to_string()),
                Some("Montreal".to_string()),
            );
            let formatted = format_address_for_canada_post(&street, &address, "Test")
                .await
                .unwrap();
            assert!(
                formatted.starts_with(expected),
                "{unit:?} {suffix:?}: {formatted}"
            );
        }
    }
}
