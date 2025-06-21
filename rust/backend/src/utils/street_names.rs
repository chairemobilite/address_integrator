//! Street name comparison and normalization utilities.

use anyhow::Result;
use regex::Regex;
use shared::config::{
    normalize_latin_text, standardize_orientation, unabbreviate_number_suffixes,
    unabbreviate_saint, REPLACE_ORIENTATIONS_MAP, STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL,
    STREET_GENERICS_PREFIXES_BY_NORMALIZED, STREET_GENERICS_SUFFIXES_BY_NORMALIZED,
    STREET_NUMBER_SUFFIXES,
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
        if REPLACE_ORIENTATIONS_MAP.contains_key(last_word_normalized) {
            orientation = Some(
                REPLACE_ORIENTATIONS_MAP
                    .get(last_word_normalized)
                    .unwrap()
                    .to_string(),
            );
            orientation_normalized = Some(normalize_street_name(orientation.as_deref().unwrap()));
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

    let determinant_keys: Vec<&&str> = STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL.keys().collect();
    for det in determinant_keys {
        let pattern = if det.ends_with('\'') {
            det.to_string()
        } else {
            format!("{} ", det)
        };
        if let Some(stripped) = remaining_text.strip_prefix(&pattern) {
            if !stripped.is_empty() {
                determinant = Some(det.to_string());
                determinant_normalized = Some(normalize_street_name(&det.to_string()));
                remaining_text = stripped.to_string();
                remaining_text_normalized = remaining_text_normalized
                    .strip_prefix(&determinant_normalized.as_deref().unwrap())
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
    use serde::{Deserialize, Serialize};
    use std::fs::File;
    use std::io::BufReader;

    #[derive(Debug, Serialize, Deserialize)]
    struct TestCase {
        original: String,
        municipality_code: i32,
        corrected: String,
        normalized: String,
        generic: Option<String>,
        generic_normalized: Option<String>,
        specific: Option<String>,
        specific_normalized: Option<String>,
        determinant: Option<String>,
        determinant_normalized: Option<String>,
        orientation: Option<String>,
        orientation_normalized: Option<String>,
        number: Option<i32>,
        number_suffix: Option<String>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct TestCases {
        test_cases: Vec<TestCase>,
    }

    #[test]
    fn test_parse_street_name() {
        // Read test cases from YAML file
        let file = File::open("src/utils/parsed_street_name_tests_cases.yml")
            .expect("Failed to open test cases YAML file");
        let reader = BufReader::new(file);
        let test_cases: TestCases =
            serde_yaml::from_reader(reader).expect("Failed to parse YAML test cases");

        for test_case in test_cases.test_cases {
            // Convert TestCase to ParsedStreetName
            let expected = ParsedStreetName {
                original: test_case.original.clone(),
                municipality_code: test_case.municipality_code,
                corrected: test_case.corrected,
                normalized: test_case.normalized,
                generic: test_case.generic,
                generic_normalized: test_case.generic_normalized,
                specific: test_case.specific,
                specific_normalized: test_case.specific_normalized,
                determinant: test_case.determinant,
                determinant_normalized: test_case.determinant_normalized,
                orientation: test_case.orientation,
                orientation_normalized: test_case.orientation_normalized,
                number: test_case.number,
                number_suffix: test_case.number_suffix,
            };

            // Parse the street name and compare with expected result
            let result =
                parse_street_name(&test_case.original, test_case.municipality_code).unwrap();
            assert_eq!(result, expected, "Failed for input: {}", test_case.original);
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
