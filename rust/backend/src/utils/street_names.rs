//! Street name comparison and normalization utilities.

use anyhow::Result;
use once_cell::sync::Lazy;
use regex::Regex;
use shared::config::{
    normalize_latin_text, standardize_orientation, unabbreviate_number_suffixes,
    unabbreviate_saint, REPLACE_ORIENTATIONS_MAP, STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL,
    STREET_GENERICS_BY_LANGUAGE, STREET_GENERICS_PREFIXES_BY_NORMALIZED,
    STREET_GENERICS_SUFFIXES_BY_NORMALIZED, STREET_NUMBER_SUFFIXES,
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

// Pre-compile regex for discriminator extraction: text in parentheses, at the end or before the
// orientation (ex: RQA "Boulevard Dagenais (Fabreville) Ouest")
static DISCRIMINATOR_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\s*\(([^)]+)\)\s*").expect("Failed to compile discriminator regex")
});

/// Detects the language context (French vs English) based on street components
#[derive(Debug, PartialEq)]
enum LanguageContext {
    French,
    English,
    #[allow(dead_code)]
    Ambiguous,
}

fn detect_language_context(
    words: &[String],
    normalized_words: &[String],
    has_number_suffix: bool,
    number_suffix: Option<&str>,
) -> LanguageContext {
    // 1. Check number suffix language first (most reliable indicator)
    if has_number_suffix {
        if let Some(suffix) = number_suffix {
            match suffix {
                "re" | "e" | "er" => return LanguageContext::French,
                "st" | "nd" | "rd" | "th" => return LanguageContext::English,
                _ => {}
            }
        }
    }

    // 2. Check for language-specific generics using constants
    let french_generics = STREET_GENERICS_BY_LANGUAGE.get("fr").unwrap();
    let english_generics = STREET_GENERICS_BY_LANGUAGE.get("en").unwrap();

    for word in normalized_words {
        // Check if the generic is in the prefix or suffix maps
        let is_generic = STREET_GENERICS_PREFIXES_BY_NORMALIZED.contains_key(word.as_str())
            || STREET_GENERICS_SUFFIXES_BY_NORMALIZED.contains_key(word.as_str());

        if is_generic {
            // Get the properly capitalized form
            let capitalized_generic = STREET_GENERICS_PREFIXES_BY_NORMALIZED
                .get(word.as_str())
                .or_else(|| STREET_GENERICS_SUFFIXES_BY_NORMALIZED.get(word.as_str()))
                .unwrap();

            // Check if this generic is unique to one language
            let in_french = french_generics.contains(capitalized_generic);
            let in_english = english_generics.contains(capitalized_generic);

            match (in_french, in_english) {
                (true, false) => return LanguageContext::French, // French-only generic
                (false, true) => return LanguageContext::English, // English-only generic
                (true, true) => {
                    // Generic exists in both languages (like "Avenue", "Boulevard")
                    // Determine language based on word order patterns:
                    // French: Generic + Specific [+ Orientation] (e.g., "Avenue Jean-Paul Sud")
                    // English: Specific + Generic [+ Orientation] (e.g., "Jean-Paul Avenue South")

                    if let Some(word_index) = normalized_words.iter().position(|w| w == word) {
                        if word_index == 0 {
                            // Generic is first word = French pattern
                            return LanguageContext::French;
                        } else if word_index > 0 {
                            // Generic after specific = English pattern
                            return LanguageContext::English;
                        }
                    }
                }
                (false, false) => {
                    // Should not happen if our maps are correct, but continue checking
                }
            }
        }
    }

    // 3. Check for French determinants
    let french_determinants = [
        "de", "du", "des", "de la", "de l'", "à", "à la", "à l'", "au", "aux",
    ];
    let combined_text = words.join(" ").to_lowercase();

    for det in french_determinants {
        if combined_text.contains(det) {
            return LanguageContext::French;
        }
    }

    // Default to French for Quebec context
    LanguageContext::French
}

/// Maps abbreviated orientations based on language context
fn resolve_abbreviated_orientation(abbreviation: &str, context: LanguageContext) -> Option<String> {
    match context {
        LanguageContext::French => match abbreviation {
            "n" => Some("Nord".to_string()),
            "s" => Some("Sud".to_string()),
            "e" => Some("Est".to_string()),
            "o" => Some("Ouest".to_string()),
            "w" => Some("Ouest".to_string()), // Some streets may use W for Ouest
            "n-e" | "ne" => Some("Nord-Est".to_string()),
            "n-o" | "no" | "nw" => Some("Nord-Ouest".to_string()),
            "s-e" | "se" => Some("Sud-Est".to_string()),
            "s-o" | "so" | "sw" => Some("Sud-Ouest".to_string()),
            _ => None,
        },
        LanguageContext::English => match abbreviation {
            "n" => Some("North".to_string()),
            "s" => Some("South".to_string()),
            "e" => Some("East".to_string()),
            "w" => Some("West".to_string()),
            "n-e" | "ne" => Some("Northeast".to_string()),
            "n-w" | "nw" => Some("Northwest".to_string()),
            "s-e" | "se" => Some("Southeast".to_string()),
            "s-w" | "sw" => Some("Southwest".to_string()),
            _ => None,
        },
        LanguageContext::Ambiguous => {
            // Default to French for Quebec
            resolve_abbreviated_orientation(abbreviation, LanguageContext::French)
        }
    }
}

/// Standardizes orientations with context-aware abbreviation expansion
/// This function handles both full orientation words and abbreviations
fn standardize_orientation_with_context(name: &str) -> String {
    let words: Vec<String> = name.split_whitespace().map(|s| s.to_string()).collect();
    let normalized_words: Vec<String> = words
        .iter()
        .map(|w| normalize_latin_text(w).to_lowercase())
        .collect();

    // First try standard orientation replacement for full words
    let result = standardize_orientation(name);

    // If no change occurred, check for abbreviated orientations
    if result == name && !words.is_empty() {
        // Check if the last word might be an abbreviated orientation
        if let Some(last_word) = normalized_words.last() {
            // For correction, we need to detect context to expand abbreviations properly
            // Quick check for number suffix to help with language detection
            let mut has_number_suffix = false;
            let mut number_suffix = None;

            for word in &normalized_words {
                for (suffix, regex) in NUMBER_SUFFIX_REGEXES.iter() {
                    if regex.is_match(word) {
                        has_number_suffix = true;
                        number_suffix = Some(*suffix);
                        break;
                    }
                }
                if has_number_suffix {
                    break;
                }
            }

            let context = detect_language_context(
                &words,
                &normalized_words,
                has_number_suffix,
                number_suffix,
            );

            // Try to resolve abbreviated orientation
            if let Some(resolved_orientation) = resolve_abbreviated_orientation(last_word, context)
            {
                // Replace the last word with the resolved orientation
                let mut corrected_words = words;
                corrected_words.pop();
                corrected_words.push(resolved_orientation);
                return corrected_words.join(" ");
            }
        }
    }

    result
}

/// Capitalizes generics (street types) to sentence case
fn capitalize_generics(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let mut result_words = Vec::new();

    for word in words {
        let normalized_word = normalize_latin_text(word).to_lowercase();

        // Check if this word is a generic type (either prefix or suffix)
        let is_generic = STREET_GENERICS_PREFIXES_BY_NORMALIZED
            .contains_key(normalized_word.as_str())
            || STREET_GENERICS_SUFFIXES_BY_NORMALIZED.contains_key(normalized_word.as_str());

        if is_generic {
            // Capitalize first letter, lowercase the rest
            let mut chars: Vec<char> = word.chars().collect();
            if let Some(first_char) = chars.first_mut() {
                *first_char = first_char.to_uppercase().next().unwrap_or(*first_char);
            }
            for ch in chars.iter_mut().skip(1) {
                *ch = ch.to_lowercase().next().unwrap_or(*ch);
            }
            result_words.push(chars.into_iter().collect::<String>());
        } else {
            result_words.push(word.to_string());
        }
    }

    result_words.join(" ")
}

/// Corrects a street name by:
/// - Unabbreviate saint/sainte abbreviations
/// - Removing spaces after single quotes (apostrophes)
/// - Removing multiple consecutive spaces
/// - Removing double spaces and leading spaces
/// - Unabbreviate number suffixes
/// - Standardize orientations (including context-aware abbreviation expansion)
/// - Capitalize generics to sentence case
pub fn correct_street_name(name: &str) -> String {
    let mut modified_name = name.to_string();

    modified_name = unabbreviate_saint(&modified_name)
        .replace('’', "'") // ASCII apostrophe, the typographic one is not handled by older search engines
        .replace("' ", "'") // remove spaces after single quotes (apostrophes). Example: "Rue de l' Église" -> "Rue de l'Église"
        .split_whitespace() // remove multiple consecutive spaces
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string(); // remove double spaces and leading spaces

    modified_name = unabbreviate_number_suffixes(&modified_name);
    modified_name = standardize_orientation_with_context(&modified_name);
    modified_name = capitalize_generics(&modified_name);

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
    // Extract discriminator first (before further processing)
    if let Some(captures) = DISCRIMINATOR_REGEX.captures(&corrected_name) {
        let discriminator_part = captures.get(1).unwrap().as_str().trim();
        discriminator = Some(discriminator_part.to_string());
        discriminator_normalized = Some(normalize_street_name(discriminator_part, false));
    }

    // For parsing components, extract main part without discriminator
    let working_corrected_name = DISCRIMINATOR_REGEX
        .replace(&corrected_name, " ")
        .trim()
        .to_string();

    // The normalized full name always ends with the discriminator in parentheses, wherever it is
    // in the original name, so that all sources share the same key
    let normalized = match &discriminator {
        Some(d) => normalize_street_name(&format!("{} ({})", working_corrected_name, d), true),
        None => normalize_street_name(&corrected_name, true),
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

    // 1. Extract orientation from the end (with context-aware detection)
    if let Some(last_word_normalized) = normalized_words.last() {
        // First check if it's in the standard map (full words)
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
        } else {
            // For abbreviated orientations, detect language context first
            // We need to detect if we have a number suffix for context
            let mut temp_has_number_suffix = false;
            let mut temp_number_suffix = None;

            // Quick check for number suffix in remaining words (before extracting number)
            for word in &normalized_words {
                for (suffix, regex) in NUMBER_SUFFIX_REGEXES.iter() {
                    if regex.is_match(word) {
                        temp_has_number_suffix = true;
                        temp_number_suffix = Some(*suffix);
                        break;
                    }
                }
                if temp_has_number_suffix {
                    break;
                }
            }

            let context = detect_language_context(
                &words,
                &normalized_words,
                temp_has_number_suffix,
                temp_number_suffix,
            );

            // Try to resolve abbreviated orientation
            if let Some(resolved_orientation) =
                resolve_abbreviated_orientation(last_word_normalized, context)
            {
                orientation = Some(resolved_orientation);
                orientation_normalized = Some(normalize_street_name(
                    orientation.as_deref().unwrap(),
                    false,
                ));
                normalized_words.pop();
                words.pop();
            }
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
