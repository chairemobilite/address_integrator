//! Street name comparison and normalization utilities.

use anyhow::Result;
use once_cell::sync::Lazy;
use regex::Regex;
use shared::config::{
    normalize_latin_text, standardize_orientation, unabbreviate_number_suffixes,
    unabbreviate_saint, REPLACE_ORIENTATIONS_MAP, STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL,
    STREET_GENERICS_PREFIXES_BY_NORMALIZED, STREET_GENERICS_SUFFIXES_BY_NORMALIZED,
    STREET_NUMBER_SUFFIXES,
};
use shared::types::parsed_street::ParsedStreet;
use std::collections::HashMap;

// Pre-compile regexes for number suffixes to avoid recompiling on every parse
static NUMBER_SUFFIX_REGEXES: Lazy<HashMap<&'static str, Regex>> = Lazy::new(|| {
    let mut map = HashMap::new();
    for suffix in STREET_NUMBER_SUFFIXES.iter() {
        let pattern = format!(r"^(\d+){}$", suffix);
        if let Ok(regex) = Regex::new(&pattern) {
            map.insert(*suffix, regex);
        }
    }
    map
});

// Pre-compile regex for discriminator extraction
static DISCRIMINATOR_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(.+?)\s*\(([^)]+)\)\s*$").expect("Failed to compile discriminator regex")
});

/// Corrects a street name by:
/// - Unabbreviate saint/sainte abbreviations
/// - Removing spaces after single quotes (apostrophes)
/// - Removing multiple consecutive spaces
/// - Removing double spaces and leading spaces
/// - Unabbreviate number suffixes
/// - Standardize orientations
pub fn correct_street_name(name: &str) -> String {
    let mut modified_name = name.to_string();

    modified_name = unabbreviate_saint(&modified_name)
        .replace("' ", "'") // remove spaces after single quotes (apostrophes). Example: "Rue de l' Église" -> "Rue de l'Église"
        .split_whitespace() // remove multiple consecutive spaces
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string(); // remove double spaces and leading spaces

    modified_name = unabbreviate_number_suffixes(&modified_name);
    modified_name = standardize_orientation(&modified_name);

    modified_name
}

/// Normalize street name for comparison by:
/// Input should be corrected/standardized!
/// - Removing accents and special characters
/// - Converting to lowercase
/// - Normalizing whitespace
pub fn normalize_street_name(name: &str, is_corrected: bool) -> String {
    let mut modified_name = name.to_string();

    if !is_corrected {
        // First normalize Latin characters
        modified_name = correct_street_name(&modified_name);
    }

    normalize_latin_text(&modified_name)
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
pub fn parse_street(original_name: &str, municipality_code: i32) -> Result<ParsedStreet> {
    let mut orientation: Option<String> = None;
    let mut orientation_normalized: Option<String> = None;
    let mut generic: Option<String> = None;
    let mut generic_normalized: Option<String> = None;
    let mut determinant: Option<String> = None;
    let mut determinant_normalized: Option<String> = None;
    let mut specific: Option<String> = None;
    let mut specific_normalized: Option<String> = None;
    let mut discriminator: Option<String> = None;
    let mut discriminator_normalized: Option<String> = None;
    let mut number: Option<i32> = None;
    let mut number_suffix: Option<String> = None;

    // Street name correction and normalization
    let corrected_name = correct_street_name(original_name);
    // Always normalize the full name (including discriminator with parentheses)
    let normalized = normalize_street_name(&corrected_name, true);

    // Extract discriminator first (before further processing)
    if let Some(captures) = DISCRIMINATOR_REGEX.captures(&corrected_name) {
        let discriminator_part = captures.get(2).unwrap().as_str().trim();
        discriminator = Some(discriminator_part.to_string());
        discriminator_normalized = Some(normalize_street_name(discriminator_part, false));
    }

    // For parsing components, extract main part without discriminator
    let working_corrected_name = if discriminator.is_some() {
        if let Some(captures) = DISCRIMINATOR_REGEX.captures(&corrected_name) {
            captures.get(1).unwrap().as_str().trim().to_string()
        } else {
            corrected_name.clone()
        }
    } else {
        corrected_name.clone()
    };

    // Word splitting - use the main part without discriminator for component parsing
    let mut words: Vec<String> = working_corrected_name
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    let working_normalized = normalize_street_name(&working_corrected_name, true);
    let mut normalized_words: Vec<String> = working_normalized
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();

    // 1. Extract orientation from the end
    if let Some(last_word_normalized) = normalized_words.last() {
        if REPLACE_ORIENTATIONS_MAP.contains_key(last_word_normalized.as_str()) {
            orientation = Some(
                REPLACE_ORIENTATIONS_MAP
                    .get(last_word_normalized.as_str())
                    .unwrap()
                    .to_string(),
            );
            orientation_normalized = Some(normalize_street_name(
                orientation.as_deref().unwrap(),
                false,
            ));
            normalized_words.pop();
            words.pop();
        }
    }

    // 2. Extract number if present
    let mut found_number = false;

    // Helper function to check if a word contains a number with suffix - now using pre-compiled regexes
    let check_word_for_number = |word: &str| -> Option<(i32, String)> {
        for (suffix, regex) in NUMBER_SUFFIX_REGEXES.iter() {
            if let Some(captures) = regex.captures(word) {
                if let Some(num_match) = captures.get(1) {
                    if let Ok(num) = num_match.as_str().parse::<i32>() {
                        return Some((num, suffix.to_string()));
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

    // 3. Extract generic type
    // 3a. Extract generic type (if found as a prefix)
    if let Some(first_word_normalized) = normalized_words.first() {
        if STREET_GENERICS_PREFIXES_BY_NORMALIZED.contains_key(first_word_normalized.as_str()) {
            generic = Some(
                STREET_GENERICS_PREFIXES_BY_NORMALIZED
                    .get(first_word_normalized.as_str())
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
            if STREET_GENERICS_SUFFIXES_BY_NORMALIZED.contains_key(last_word_normalized.as_str()) {
                generic = Some(
                    STREET_GENERICS_SUFFIXES_BY_NORMALIZED
                        .get(last_word_normalized.as_str())
                        .unwrap()
                        .to_string(),
                );
                generic_normalized = Some(last_word_normalized.to_string());
                normalized_words.pop();
                words.pop();
            }
        }
    }

    // 4. Extract determinant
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
                determinant_normalized = Some(normalize_street_name(&det.to_string(), false));
                remaining_text = stripped.to_string();

                // Create the normalized pattern to strip (with space if determinant doesn't end with apostrophe)
                let normalized_pattern = if det.ends_with('\'') {
                    determinant_normalized.as_deref().unwrap().to_string()
                } else {
                    format!("{} ", determinant_normalized.as_deref().unwrap())
                };

                remaining_text_normalized = remaining_text_normalized
                    .strip_prefix(&normalized_pattern)
                    .unwrap()
                    .to_string();
                break;
            }
        }
    }

    // 5. Extract specific
    if !remaining_text.is_empty() {
        specific = Some(remaining_text);
        specific_normalized = Some(remaining_text_normalized);
    }

    Ok(ParsedStreet {
        municipality_code,
        original: original_name.to_string(),
        corrected: corrected_name,
        normalized: normalized,
        generic,
        generic_normalized,
        specific,
        specific_normalized,
        determinant,
        determinant_normalized,
        orientation,
        orientation_normalized,
        discriminator,
        discriminator_normalized,
        number,
        number_suffix,
    })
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
        discriminator: Option<String>,
        discriminator_normalized: Option<String>,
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
            // Convert TestCase to ParsedStreet
            let expected = ParsedStreet {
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
                discriminator: test_case.discriminator,
                discriminator_normalized: test_case.discriminator_normalized,
                number: test_case.number,
                number_suffix: test_case.number_suffix,
            };

            // Parse the street name and compare with expected result
            let result = parse_street(&test_case.original, test_case.municipality_code).unwrap();
            assert_eq!(result, expected, "Failed for input: {}", test_case.original);
        }
    }

    #[test]
    fn test_normalize_street_name() {
        // Test accent removal and lowercase conversion
        assert_eq!(
            normalize_street_name("Rue du Château", false),
            "rue du chateau"
        );

        // Test whitespace normalization
        assert_eq!(
            normalize_street_name("rue   du   parc", false),
            "rue du parc"
        );
        assert_eq!(normalize_street_name(" rue du parc ", false), "rue du parc");

        // Test apostrophe handling
        assert_eq!(
            normalize_street_name("rue de l' église", false),
            "rue de l'eglise"
        );

        // Test saint/sainte abbreviation normalization with dash
        assert_eq!(
            normalize_street_name("rue st-jean", false),
            "rue saint-jean"
        );
        assert_eq!(
            normalize_street_name("rue ste-anne", false),
            "rue sainte-anne"
        );
        assert_eq!(
            normalize_street_name("rue st. paul", false),
            "rue saint-paul"
        );
        assert_eq!(
            normalize_street_name("rue ste. marie", false),
            "rue sainte-marie"
        );

        // Test that saint/sainte without dash are NOT normalized
        assert_eq!(normalize_street_name("rue st jean", false), "rue st jean");
        assert_eq!(normalize_street_name("rue ste anne", false), "rue ste anne");

        // Test combined cases
        assert_eq!(
            normalize_street_name("Rue Ste-Thérèse", false),
            "rue sainte-therese"
        );
        assert_eq!(
            normalize_street_name("Boulevard St-Laurent Nord", false),
            "boulevard saint-laurent nord"
        );

        // Test number suffix normalization
        assert_eq!(
            normalize_street_name("100ième Avenue", false),
            "100e avenue"
        );
        assert_eq!(normalize_street_name("1ère Rue", false), "1re rue");
        assert_eq!(normalize_street_name("2ième", false), "2e");

        // Test that number suffixes are NOT normalized when not preceded by a number
        assert_eq!(normalize_street_name("Thérèse", false), "therese");
        assert_eq!(normalize_street_name("Rivière", false), "riviere");

        // Test that number suffixes are NOT normalized when not followed by a space or end of string
        assert_eq!(normalize_street_name("123ièmeAve", false), "123iemeave");
        assert_eq!(normalize_street_name("1èreAvenue", false), "1ereavenue");

        // Test number suffix normalization with normalize_street_name
        assert_eq!(normalize_street_name("1ème", false), "1e");
        assert_eq!(normalize_street_name("2ième", false), "2e");
        assert_eq!(normalize_street_name("1ère", false), "1re");
        assert_eq!(normalize_street_name("3ière", false), "3re");
        assert_eq!(normalize_street_name("1ier", false), "1er");

        // Test that standard suffixes are unchanged
        assert_eq!(normalize_street_name("1e", false), "1e");
        assert_eq!(normalize_street_name("2er", false), "2er");
        assert_eq!(normalize_street_name("3re", false), "3re");
        assert_eq!(normalize_street_name("4th", false), "4th");
    }
}
