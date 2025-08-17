use anyhow::Result;
use shared::config::{
    CANADA_POST_ORIENTATION_ABBREVIATIONS, CANADA_POST_STREET_GENERIC_ABBREVIATIONS,
};
use shared::types::address_validation::UniqueAddress;
use shared::types::combined_streets::CombinedStreet;

/// Build street name from parsed components, abbreviating only generic and orientation
/// This is more precise than regex replacement on the whole street name
/// Formats in title case and adds periods after abbreviated generics when different from original
fn build_abbreviated_street_name(street: &CombinedStreet) -> String {
    let mut parts = Vec::new();

    // Add generic (abbreviated if found in mapping, with period if abbreviated)
    if let Some(generic) = &street.generic {
        let abbreviated_generic = CANADA_POST_STREET_GENERIC_ABBREVIATIONS
            .get(generic.as_str())
            .map(|abbrev| {
                // Add period if the abbreviation is different from the original
                if abbrev != &generic {
                    format!("{}.", abbrev)
                } else {
                    abbrev.to_string()
                }
            })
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
        parts.join(" ")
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
    let civic_part = if address.unit_number.is_some() {
        // Unit case: "123-456A" (unit-civic+suffix)
        let civic_and_suffix = if let Some(suffix) = &address.civic_number_suffix {
            if !suffix.trim().is_empty() {
                format!("{}{}", address.civic_number, suffix.trim())
            } else {
                address.civic_number.to_string()
            }
        } else {
            address.civic_number.to_string()
        };
        format!("{}-{}", address.unit_number.unwrap(), civic_and_suffix)
    } else {
        // No unit case: "456A" (civic+suffix)
        if let Some(suffix) = &address.civic_number_suffix {
            if !suffix.trim().is_empty() {
                format!("{}{}", address.civic_number, suffix.trim())
            } else {
                address.civic_number.to_string()
            }
        } else {
            address.civic_number.to_string()
        }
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

    // Add postal code if available from DGEQ
    if let Some(postal_code) = &address.postal_code {
        if !postal_code.trim().is_empty() {
            final_address.push_str(&format!(", {}", postal_code.trim()));
        }
    }

    Ok(final_address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::types::address_validation::UniqueAddress;
    use shared::types::combined_streets::CombinedStreet;
    use std::collections::HashSet;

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
            aq_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_aq: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
        };

        let address = UniqueAddress {
            civic_number: 123,
            unit_number: None,
            civic_number_suffix: Some("A".to_string()),
            normalized_street_name: "boulevard saint-laurent ouest".to_string(),
            municipality_code: 1023,
            data_sources: HashSet::new(),
            postal_code: Some("H2X 3Y7".to_string()),
            postal_municipality_name: Some("Montreal".to_string()),
            pr_match_type: None,
        };

        // Note: This test would need a test database for full functionality
        // For now, it tests the structure without database connection
        let result = format_address_for_canada_post(&street, &address, "Test Municipality").await;

        // The function should not panic and should return a formatted string
        assert!(result.is_ok());
        let formatted = result.unwrap();
        assert!(formatted.contains("123A"));
        // Should contain abbreviated forms (French abbreviations for Quebec)
        assert!(formatted.contains("Boul.")); // Boulevard -> Boul. (French with period)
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
            aq_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_aq: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
        };

        let abbreviated = build_abbreviated_street_name(&street);

        // Should be: "Boul. Saint-Laurent O" (period added since "Boul" != "Boulevard")
        assert_eq!(abbreviated, "Boul. Saint-Laurent O");
        assert!(abbreviated.contains("Boul.")); // Generic abbreviated with period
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
            aq_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_aq: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
        };

        let abbreviated = build_abbreviated_street_name(&street);

        // Should be: "Rue de la Montagne" (no period since "Rue" == "Rue")
        assert_eq!(abbreviated, "Rue de la Montagne");
        assert!(abbreviated.contains("Rue")); // Generic not abbreviated
        assert!(abbreviated.contains("de la")); // Determinant unchanged
        assert!(abbreviated.contains("Montagne")); // Specific unchanged
    }

    #[test]
    fn test_build_abbreviated_street_name_with_period_vs_no_period() {
        // Test case where abbreviation gets a period (Boul != Boulevard)
        let street_with_period = CombinedStreet {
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
            aq_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_aq: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
        };

        let abbreviated_with_period = build_abbreviated_street_name(&street_with_period);
        assert_eq!(abbreviated_with_period, "Boul. René-Lévesque");
        assert!(abbreviated_with_period.contains("Boul.")); // Period added since abbreviation differs

        // Test case where no period is added (Place == Place)
        let street_no_period = CombinedStreet {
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
            aq_name: None,
            oda_name: None,
            qo_name: None,
            dgeq_odonym_no_sequence: None,
            is_in_pr: false,
            is_in_qo: false,
            is_in_osm: false,
            is_in_oda: false,
            is_in_dgeq: true,
            is_in_aq: false,
            note: None,
            is_ignored: false,
            ignored_reason: None,
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
        };

        let abbreviated_no_period = build_abbreviated_street_name(&street_no_period);
        assert_eq!(abbreviated_no_period, "Place Ville-Marie");
        assert!(abbreviated_no_period.contains("Place")); // No period since Place == Place
        assert!(!abbreviated_no_period.contains(".")); // Confirm no period
    }
}
