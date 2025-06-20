//! Street name comparison and normalization utilities.

use anyhow::Result;
use regex::Regex;
use shared::config::{
    normalize_latin_text, standardize_orientation, unabbreviate_number_suffixes,
    unabbreviate_saint, REPLACE_ORIENTATIONS_MAP, STREET_DETERMINANTS_BY_NORMALIZED,
    STREET_GENERICS_PREFIXES_BY_NORMALIZED, STREET_GENERICS_SUFFIXES_BY_NORMALIZED,
    STREET_NUMBER_SUFFIXES, STREET_ORIENTATIONS_NORMALIZED,
};
use shared::types::combined_streets::ParsedStreetName;

/// Normalize street name for comparison by:
/// Input should be corrected/standardized!
/// - Removing accents and special characters
/// - Converting to lowercase
/// - Normalizing whitespace
pub fn normalize_street_name(name: &str) -> String {
    // First normalize Latin characters
    normalize_latin_text(name)
        .replace("' ", "'")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

/// Takes a full street name and returns its parsed components.
/// - Normalizing saint/sainte abbreviations (only when followed by a dash)
/// - Normalizing number suffixes (e.g., "ième" -> "e", "ère" -> "re") only when preceded by a number and followed by a space or end of string
/// - Normalizing orientations (e.g., "NORD" -> "Nord", "NORD-EST" -> "Nord-Est")
pub fn parse_street_name(original_name: &str, municipality_code: i32) -> Result<ParsedStreetName> {
    let mut orientation: Option<String> = None;
    let mut orientation_normalized: Option<String> = None;
    let mut generic: Option<String> = None;
    let mut generic_normalized: Option<String> = None;
    let mut determinant: Option<String> = None;
    let mut determinant_normalized: Option<String> = None;
    let mut specific: Option<String> = None;
    let mut specific_normalized: Option<String> = None;
    let mut number: Option<i32> = None;
    let mut number_suffix: Option<String> = None;

    let mut corrected_name = unabbreviate_saint(&original_name)
        .replace("' ", "'") // remove spaces after single quotes (apostrophes). Example: "Rue de l' Église" -> "Rue de l'Église"
        .split_whitespace() // remove multiple consecutive spaces
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string(); // remove double spaces and leading spaces
    corrected_name = unabbreviate_number_suffixes(&corrected_name);
    corrected_name = standardize_orientation(&corrected_name);

    let normalized_name = normalize_street_name(&corrected_name);

    let mut words: Vec<&str> = corrected_name.split_whitespace().collect();
    let mut normalized_words: Vec<&str> = normalized_name.split_whitespace().collect();

    // 1. Extract orientation from the end
    if let Some(last_word_normalized) = normalized_words.last() {
        if STREET_ORIENTATIONS_NORMALIZED.contains(&last_word_normalized) {
            orientation = Some(
                REPLACE_ORIENTATIONS_MAP
                    .get(last_word_normalized)
                    .unwrap()
                    .to_string(),
            );
            orientation_normalized = Some(last_word_normalized.to_string());
            normalized_words.pop();
            words.pop();
        }
    }

    // 2. Extract number if present
    // This helps identify both "100e Avenue" and "Avenue 100e" patterns
    // And it should also find number and suffix in 3e Rue du Lac des Sables
    let mut found_number = false;

    // Helper function to check if a word contains a number with suffix
    let check_word_for_number = |word: &str| -> Option<(i32, String)> {
        for suffix in STREET_NUMBER_SUFFIXES.iter() {
            let pattern = format!(r"^(\d+){}$", suffix);
            if let Ok(regex) = Regex::new(&pattern) {
                if let Some(captures) = regex.captures(word) {
                    if let Some(num_match) = captures.get(1) {
                        if let Ok(num) = num_match.as_str().parse::<i32>() {
                            return Some((num, suffix.to_string()));
                        }
                    }
                }
            }
        }
        None
    };

    // Check first word
    if let Some(first_word) = normalized_words.first() {
        if let Some((num, suffix)) = check_word_for_number(first_word) {
            number = Some(num);
            number_suffix = Some(suffix);
            found_number = true;
            normalized_words.remove(0);
            words.remove(0);
        }
    }

    // If no number found in first word and we have at least two words, check the last word
    if !found_number && normalized_words.len() >= 2 {
        if let Some(last_word) = normalized_words.last() {
            if let Some((num, suffix)) = check_word_for_number(last_word) {
                number = Some(num);
                number_suffix = Some(suffix);
                normalized_words.pop();
                words.pop();
            }
        }
    }

    // 3a. Extract generic type (if found as a prefix)
    if let Some(first_word_normalized) = normalized_words.first() {
        if STREET_GENERICS_PREFIXES_BY_NORMALIZED.contains_key(first_word_normalized) {
            generic = Some(
                STREET_GENERICS_PREFIXES_BY_NORMALIZED
                    .get(first_word_normalized)
                    .unwrap()
                    .to_string(),
            );
            generic_normalized = Some(first_word_normalized.to_string());
            normalized_words.remove(0);
            words.remove(0);
        }
    }

    // 3b. Extract generic type (if found as a suffix).
    // Check suffix only if a generic was not found at 2a.
    if generic.is_none() {
        if let Some(last_word_normalized) = normalized_words.last() {
            if STREET_GENERICS_SUFFIXES_BY_NORMALIZED.contains_key(last_word_normalized) {
                generic = Some(
                    STREET_GENERICS_SUFFIXES_BY_NORMALIZED
                        .get(last_word_normalized)
                        .unwrap()
                        .to_string(),
                );
                generic_normalized = Some(last_word_normalized.to_string());
                normalized_words.pop();
                words.pop();
            }
        }
    }

    // 4. Extract determinant from the beginning of the remaining words
    let mut remaining_text_normalized = normalized_words.join(" ");
    let mut remaining_text = words.join(" ");
    let determinant_keys: Vec<&&str> = STREET_DETERMINANTS_BY_NORMALIZED.keys().collect();
    for det in determinant_keys {
        let pattern = if det.ends_with('\'') {
            det.to_string()
        } else {
            format!("{} ", det)
        };
        if let Some(stripped) = remaining_text.strip_prefix(&pattern) {
            if !stripped.is_empty() {
                determinant = Some(
                    STREET_DETERMINANTS_BY_NORMALIZED
                        .get(det)
                        .unwrap()
                        .to_string(),
                );
                determinant_normalized = Some(normalize_street_name(&det.to_string()));
                remaining_text = stripped.to_string();
                remaining_text_normalized = remaining_text_normalized
                    .strip_prefix(&det.to_string())
                    .unwrap()
                    .to_string();
                break;
            }
        }
    }

    if !remaining_text.is_empty() {
        specific = Some(remaining_text.replace("' ", "'").trim().to_string());
        specific_normalized = Some(
            remaining_text_normalized
                .replace("' ", "'")
                .trim()
                .to_string(),
        );
    }

    Ok(ParsedStreetName {
        original: original_name.to_string(),
        municipality_code,
        corrected: corrected_name,
        normalized: normalized_name,
        generic: generic,
        generic_normalized: generic_normalized,
        specific: specific,
        specific_normalized: specific_normalized,
        determinant: determinant,
        determinant_normalized: determinant_normalized,
        orientation: orientation,
        orientation_normalized: orientation_normalized,
        number: number,
        number_suffix: number_suffix,
    })

    // 1. Extract generic type (can be prefix or suffix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn test_parse_street_name() {
        // Test cases with short and long suffix forms
        let test_cases = vec![
            // Short suffix forms
            (
                "100e Avenue",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "100e Avenue".to_string(),
                    original: "100e Avenue".to_string(),
                    normalized: "100e avenue".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(100),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "Avenue 100e",
                ParsedStreetName {
                    municipality_code: 1,
                    original: "Avenue 100e".to_string(),
                    corrected: "Avenue 100e".to_string(),
                    normalized: "avenue 100e".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(100),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "1re Avenue",
                ParsedStreetName {
                    municipality_code: 1,
                    original: "1re Avenue".to_string(),
                    corrected: "1re Avenue".to_string(),
                    normalized: "1re avenue".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            (
                "Avenue 1ère",
                ParsedStreetName {
                    municipality_code: 1,
                    original: "Avenue 1ère".to_string(),
                    corrected: "Avenue 1re".to_string(),
                    normalized: "avenue 1re".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            // Long suffix forms that should be normalized
            (
                "100ième Avenue",
                ParsedStreetName {
                    municipality_code: 1,
                    original: "100ième Avenue".to_string(),
                    corrected: "100e Avenue".to_string(),
                    normalized: "100e avenue".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(100),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "1ère Avenue",
                ParsedStreetName {
                    municipality_code: 1,
                    original: "1ère Avenue".to_string(),
                    corrected: "1re Avenue".to_string(),
                    normalized: "1re avenue".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            (
                "1re Avenue",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "1re Avenue".to_string(),
                    original: "1re Avenue".to_string(),
                    normalized: "1re avenue".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            (
                "3e Avenue de Kildare ouest",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "3e Avenue de Kildare Ouest".to_string(),
                    original: "3e Avenue de Kildare ouest".to_string(),
                    normalized: "3e avenue de kildare ouest".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: Some("Kildare".to_string()),
                    specific_normalized: Some("kildare".to_string()),
                    determinant: Some("de".to_string()),
                    determinant_normalized: Some("de".to_string()),
                    orientation: Some("Ouest".to_string()),
                    orientation_normalized: Some("ouest".to_string()),
                    number: Some(3),
                    number_suffix: Some("e".to_string()),
                },
            ),
            // Highway numbers should remain in the specific field
            (
                "Route 132",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "Route 132".to_string(),
                    original: "Route 132".to_string(),
                    normalized: "route 132".to_string(),
                    generic: Some("Route".to_string()),
                    generic_normalized: Some("route".to_string()),
                    specific: Some("132".to_string()),
                    specific_normalized: Some("132".to_string()),
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: None,
                    number_suffix: None,
                },
            ),
            (
                "Route 132e",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "Route 132e".to_string(),
                    original: "Route 132e".to_string(),
                    normalized: "route 132e".to_string(),
                    generic: Some("Route".to_string()),
                    generic_normalized: Some("route".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: None,
                    orientation_normalized: None,
                    number: Some(132),
                    number_suffix: Some("e".to_string()),
                },
            ),
            // Numbers with determinants should remain in specific
            (
                "Rang des 21",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "Rang des 21".to_string(),
                    original: "Rang des 21".to_string(),
                    normalized: "rang des 21".to_string(),
                    generic: Some("Rang".to_string()),
                    generic_normalized: Some("rang".to_string()),
                    specific: Some("21".to_string()),
                    specific_normalized: Some("21".to_string()),
                    determinant: Some("des".to_string()),
                    determinant_normalized: Some("des".to_string()),
                    orientation: None,
                    orientation_normalized: None,
                    number: None,
                    number_suffix: None,
                },
            ),
            (
                "Rang des Deux-Cents",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "Rang des Deux-Cents".to_string(),
                    original: "Rang des Deux-Cents".to_string(),
                    normalized: "rang des deux-cents".to_string(),
                    generic: Some("Rang".to_string()),
                    generic_normalized: Some("rang".to_string()),
                    specific: Some("Deux-Cents".to_string()),
                    specific_normalized: Some("deux-cents".to_string()),
                    determinant: Some("des".to_string()),
                    determinant_normalized: Some("des".to_string()),
                    orientation: None,
                    orientation_normalized: None,
                    number: None,
                    number_suffix: None,
                },
            ),
            // Additional test cases for numbered streets
            (
                "10e Rue Nord",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "10e Rue Nord".to_string(),
                    original: "10e Rue Nord".to_string(),
                    normalized: "10e rue nord".to_string(),
                    generic: Some("Rue".to_string()),
                    generic_normalized: Some("rue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: Some("Nord".to_string()),
                    orientation_normalized: Some("nord".to_string()),
                    number: Some(10),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "Rue 10e Nord",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "Rue 10e Nord".to_string(),
                    original: "Rue 10e Nord".to_string(),
                    normalized: "rue 10e nord".to_string(),
                    generic: Some("Rue".to_string()),
                    generic_normalized: Some("rue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: Some("Nord".to_string()),
                    orientation_normalized: Some("nord".to_string()),
                    number: Some(10),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "2e Avenue Est",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "2e Avenue Est".to_string(),
                    original: "2e Avenue Est".to_string(),
                    normalized: "2e avenue est".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: Some("Est".to_string()),
                    orientation_normalized: Some("est".to_string()),
                    number: Some(2),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "Avenue 2e Est",
                ParsedStreetName {
                    municipality_code: 1,
                    corrected: "Avenue 2e Est".to_string(),
                    original: "Avenue 2e Est".to_string(),
                    normalized: "avenue 2e est".to_string(),
                    generic: Some("Avenue".to_string()),
                    generic_normalized: Some("avenue".to_string()),
                    specific: None,
                    specific_normalized: None,
                    determinant: None,
                    determinant_normalized: None,
                    orientation: Some("Est".to_string()),
                    orientation_normalized: Some("est".to_string()),
                    number: Some(2),
                    number_suffix: Some("e".to_string()),
                },
            ),
        ];

        for (input, expected) in test_cases {
            let result = parse_street_name(input, expected.municipality_code).unwrap();
            assert_eq!(result, expected, "Failed for input: {}", input);
        }
    }

    #[test]
    fn test_normalize_street_name() {
        // Test accent removal and lowercase conversion
        assert_eq!(normalize_street_name("Rue du Château"), "rue du chateau");

        // Test whitespace normalization
        assert_eq!(normalize_street_name("rue   du   parc"), "rue du parc");
        assert_eq!(normalize_street_name(" rue du parc "), "rue du parc");

        // Test apostrophe handling
        assert_eq!(normalize_street_name("rue de l' église"), "rue de l'eglise");

        // Test saint/sainte abbreviation normalization with dash
        assert_eq!(
            normalize_street_name(unabbreviate_saint("rue st-jean").as_str()),
            "rue saint-jean"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_saint("rue ste-anne").as_str()),
            "rue sainte-anne"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_saint("rue st. paul").as_str()),
            "rue saint-paul"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_saint("rue ste. marie").as_str()),
            "rue sainte-marie"
        );

        // Test that saint/sainte without dash are NOT normalized
        assert_eq!(
            normalize_street_name(unabbreviate_saint("rue st jean").as_str()),
            "rue st jean"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_saint("rue ste anne").as_str()),
            "rue ste anne"
        );

        // Test combined cases
        assert_eq!(
            normalize_street_name(unabbreviate_saint("Rue Ste-Thérèse").as_str()),
            "rue sainte-therese"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_saint("Boulevard St-Laurent Nord").as_str()),
            "boulevard saint-laurent nord"
        );

        // Test number suffix normalization
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("100ième Avenue").as_str()),
            "100e avenue"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("1ère Rue").as_str()),
            "1re rue"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("2ième").as_str()),
            "2e"
        );

        // Test that number suffixes are NOT normalized when not preceded by a number
        assert_eq!(
            normalize_street_name(unabbreviate_saint("Thérèse").as_str()),
            "therese"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_saint("Rivière").as_str()),
            "riviere"
        );

        // Test that number suffixes are NOT normalized when not followed by a space or end of string
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("123ièmeAve").as_str()),
            "123iemeave"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("1èreAvenue").as_str()),
            "1ereavenue"
        );

        // Test number suffix normalization with normalize_street_name
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("1ème").as_str()),
            "1e"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("2ième").as_str()),
            "2e"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("1ère").as_str()),
            "1re"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("3ière").as_str()),
            "3re"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("1ier").as_str()),
            "1er"
        );

        // Test that standard suffixes are unchanged
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("1e").as_str()),
            "1e"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("2er").as_str()),
            "2er"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("3re").as_str()),
            "3re"
        );
        assert_eq!(
            normalize_street_name(unabbreviate_number_suffixes("4th").as_str()),
            "4th"
        );
    }
}
