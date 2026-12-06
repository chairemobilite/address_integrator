//! Street name comparison and normalization utilities.

use anyhow::Result;
use once_cell::sync::Lazy;
use regex::Regex;
use shared::config::{
    ligate_oe, normalize_latin_text, standardize_orientation, unabbreviate_number_suffixes,
    unabbreviate_saint, REPLACE_ORIENTATIONS_MAP, STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL,
    STREET_GENERICS_BY_LANGUAGE, STREET_GENERICS_PREFIXES_BY_NORMALIZED,
    STREET_GENERICS_SUFFIXES_BY_NORMALIZED, STREET_NUMBER_SUFFIXES,
};
use shared::types::parsed_street::ParsedStreet;

// Pre-compile regexes for number suffixes to avoid recompiling on every parse: a word made of a
// number and the suffix (anchored, so a word matches one suffix at most)
static NUMBER_SUFFIX_REGEXES: Lazy<Vec<(&'static str, Regex)>> = Lazy::new(|| {
    STREET_NUMBER_SUFFIXES
        .iter()
        .map(|suffix| {
            let regex = Regex::new(&format!(r"^(\d+){}$", suffix))
                .expect("Failed to compile number suffix regex");
            (*suffix, regex)
        })
        .collect()
});

/// Suffix of the first word made of a number and a suffix (ex: "e" for "3e"), if any
fn first_number_suffix(words: &[String]) -> Option<&'static str> {
    words.iter().find_map(|word| {
        NUMBER_SUFFIX_REGEXES
            .iter()
            .find(|(_, regex)| regex.is_match(word))
            .map(|(suffix, _)| *suffix)
    })
}

/// Number and suffix of a word made of a number and a suffix (ex: (3, "e") for "3e")
fn number_with_suffix(word: &str) -> Option<(i32, String)> {
    NUMBER_SUFFIX_REGEXES.iter().find_map(|(suffix, regex)| {
        let number = regex.captures(word)?.get(1)?.as_str().parse().ok()?;
        Some((number, suffix.to_string()))
    })
}

// Pre-compile regex for discriminator extraction: text in parentheses, at the end or before the
// orientation (ex: RQA "Boulevard Dagenais (Fabreville) Ouest")
static DISCRIMINATOR_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\s*\(([^)]+)\)\s*").expect("Failed to compile discriminator regex"));

/// Detects the language context (French vs English) based on street components
#[derive(Debug, PartialEq)]
enum LanguageContext {
    French,
    English,
}

fn detect_language_context(
    normalized_words: &[String],
    number_suffix: Option<&str>,
) -> LanguageContext {
    // 1. Check number suffix language first (most reliable indicator)
    match number_suffix {
        Some("re" | "e" | "er") => return LanguageContext::French,
        Some("st" | "nd" | "rd" | "th") => return LanguageContext::English,
        _ => {}
    }

    // 2. Check for language-specific generics using constants
    let french_generics = &STREET_GENERICS_BY_LANGUAGE["fr"];
    let english_generics = &STREET_GENERICS_BY_LANGUAGE["en"];

    for (word_index, word) in normalized_words.iter().enumerate() {
        // The properly capitalized form of the generic, in the prefix or suffix maps
        let Some(capitalized_generic) = STREET_GENERICS_PREFIXES_BY_NORMALIZED
            .get(word.as_str())
            .or_else(|| STREET_GENERICS_SUFFIXES_BY_NORMALIZED.get(word.as_str()))
        else {
            continue;
        };

        // Check if this generic is unique to one language
        match (
            french_generics.contains(capitalized_generic),
            english_generics.contains(capitalized_generic),
        ) {
            (true, false) => return LanguageContext::French, // French-only generic
            (false, true) => return LanguageContext::English, // English-only generic
            // Generic exists in both languages (like "Avenue", "Boulevard")
            // Determine language based on word order patterns:
            // French: Generic + Specific [+ Orientation] (e.g., "Avenue Jean-Paul Sud")
            // English: Specific + Generic [+ Orientation] (e.g., "Jean-Paul Avenue South")
            (true, true) if word_index == 0 => return LanguageContext::French,
            (true, true) => return LanguageContext::English,
            // Should not happen if our maps are correct, but continue checking
            (false, false) => {}
        }
    }

    // Default to French for Quebec context
    LanguageContext::French
}

/// Language of a street name, `fr` or `en`, from its generic and number suffix (see `detect_language_context`):
/// the order of its parts when the name is rebuilt, `fr` by default
///
/// * `normalized` - Normalized street name (see `normalize_street_name`), e.g. `east cape alley`
pub fn street_language(normalized: &str) -> &'static str {
    let words: Vec<String> = normalized.split_whitespace().map(str::to_string).collect();
    match detect_language_context(&words, first_number_suffix(&words)) {
        LanguageContext::French => "fr",
        LanguageContext::English => "en",
    }
}

/// Maps abbreviated orientations based on language context
fn resolve_abbreviated_orientation(abbreviation: &str, context: LanguageContext) -> Option<String> {
    let abbreviations = match context {
        LanguageContext::English => &shared::config::ENGLISH_ORIENTATION_ABBREVIATIONS,
        LanguageContext::French => &shared::config::FRENCH_ORIENTATION_ABBREVIATIONS,
    };
    abbreviations
        .get(abbreviation)
        .map(|orientation| orientation.to_string())
}

/// Whether the words of a street name before its last word (normalized) name the street: more than a generic and a
/// determinant. Its last word is then its orientation when it is one; otherwise it is its specific (Rue du Nord,
/// Rue Est, Rue E).
fn has_specific(normalized_words: &[String]) -> bool {
    let after_generic = match normalized_words.split_first() {
        Some((first, rest))
            if STREET_GENERICS_PREFIXES_BY_NORMALIZED.contains_key(first.as_str()) =>
        {
            rest
        }
        _ => normalized_words,
    };
    let rest = after_generic.join(" ");
    !rest.is_empty()
        && !STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL
            .values()
            .any(|determinant| *determinant == rest)
}

/// Standardizes orientations with context-aware abbreviation expansion
/// This function handles both full orientation words and abbreviations: the last word of the name, before its
/// discriminator in parentheses when it ends with one. An abbreviation is expanded only when the name has a specific
/// before it (see `has_specific`).
fn standardize_orientation_with_context(name: &str) -> String {
    if let Some((main, discriminator)) = name
        .strip_suffix(')')
        .and_then(|name| name.rsplit_once(" ("))
    {
        return format!(
            "{} ({discriminator})",
            standardize_orientation_with_context(main)
        );
    }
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
            // For correction, we need to detect context to expand abbreviations properly, the number
            // suffix helping with language detection
            let context =
                detect_language_context(&normalized_words, first_number_suffix(&normalized_words));

            // Try to resolve abbreviated orientation
            if let Some(resolved_orientation) = resolve_abbreviated_orientation(last_word, context)
                .filter(|_| has_specific(&normalized_words[..normalized_words.len() - 1]))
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
/// - Write the ligature `œ` in the words that require it (see `ligate_oe`)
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
    modified_name = ligate_oe(&modified_name);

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
        let discriminator_part = captures[1].trim();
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

    // 1. Extract orientation from the end (with context-aware detection): a full word of the
    // standard map, or an abbreviation resolved in the language of the name, when the name has a
    // specific before it
    if let Some(last_word_normalized) = normalized_words
        .last()
        .filter(|_| has_specific(&normalized_words[..normalized_words.len() - 1]))
    {
        let resolved = REPLACE_ORIENTATIONS_MAP
            .get(last_word_normalized.as_str())
            .map(|full| full.to_string())
            .or_else(|| {
                // The number suffix (before extracting the number) gives the language context
                let context = detect_language_context(
                    &normalized_words,
                    first_number_suffix(&normalized_words),
                );
                resolve_abbreviated_orientation(last_word_normalized, context)
            });
        if let Some(resolved) = resolved {
            orientation_normalized = Some(normalize_street_name(&resolved, false));
            orientation = Some(resolved);
            normalized_words.pop();
            words.pop();
        }
    }

    // 2. Extract number if present: in the first word, otherwise in the last one when there are at
    // least two words
    if let Some((num, suffix)) = normalized_words
        .first()
        .and_then(|word| number_with_suffix(word))
    {
        number = Some(num);
        number_suffix = Some(suffix);
        normalized_words.remove(0);
        words.remove(0);
    } else if normalized_words.len() >= 2 {
        if let Some((num, suffix)) = normalized_words
            .last()
            .and_then(|word| number_with_suffix(word))
        {
            number = Some(num);
            number_suffix = Some(suffix);
            normalized_words.pop();
            words.pop();
        }
    }

    // 3. Extract generic type
    // 3a. Extract generic type (if found as a prefix)
    if let Some(first_word_normalized) = normalized_words.first() {
        if let Some(prefix) =
            STREET_GENERICS_PREFIXES_BY_NORMALIZED.get(first_word_normalized.as_str())
        {
            generic = Some(prefix.to_string());
            generic_normalized = Some(first_word_normalized.clone());
            normalized_words.remove(0);
            words.remove(0);
        }
    }

    // 3b. Extract generic type (if found as a suffix).
    // Check suffix only if a generic was not found at 3a.
    if generic.is_none() {
        if let Some(last_word_normalized) = normalized_words.last() {
            if let Some(suffix) =
                STREET_GENERICS_SUFFIXES_BY_NORMALIZED.get(last_word_normalized.as_str())
            {
                generic = Some(suffix.to_string());
                generic_normalized = Some(last_word_normalized.clone());
                normalized_words.pop();
                words.pop();
            }
        }
    }

    // 4. Extract determinant
    let mut remaining_text_normalized = normalized_words.join(" ");
    let mut remaining_text = words.join(" ");

    for det in STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL.keys() {
        // A determinant ending with an apostrophe is followed by the word, the others by a space
        let followed_by = if det.ends_with('\'') { "" } else { " " };
        let Some(stripped) = remaining_text.strip_prefix(&format!("{det}{followed_by}")) else {
            continue;
        };
        if stripped.is_empty() {
            continue;
        }
        let det_normalized = normalize_street_name(det, false);
        remaining_text_normalized = remaining_text_normalized
            .strip_prefix(&format!("{det_normalized}{followed_by}"))
            .expect("the normalized name starts with the normalized determinant")
            .to_string();
        remaining_text = stripped.to_string();
        determinant = Some(det.to_string());
        determinant_normalized = Some(det_normalized);
        break;
    }

    // A determinant alone, before the number at the end of the name (Chemin du 10e)
    if number.is_some() {
        if let Some((det, det_normalized)) =
            STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL.get_key_value(remaining_text.as_str())
        {
            determinant = Some(det.to_string());
            determinant_normalized = Some(det_normalized.to_string());
            remaining_text.clear();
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
        // The discriminator comes last, after the orientation, as in the normalized name
        corrected: match &discriminator {
            Some(d) => format!("{working_corrected_name} ({d})"),
            None => corrected_name,
        },
        normalized,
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

/// Discriminator of a street name: its last part in parentheses, `Route 199 (Grande-Entrée)`
pub fn discriminator(street_name: &str) -> Option<&str> {
    street_name
        .strip_suffix(')')?
        .rsplit_once(" (")
        .map(|(_, discriminator)| discriminator)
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
            serde_saphyr::from_reader(reader).expect("Failed to parse YAML test cases");

        // Every failing case is reported: stopping at the first one would hide the others
        let mut failures = Vec::new();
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
            if result != expected {
                failures.push(format!(
                    "Failed for input: {}\n  left: {result:?}\n right: {expected:?}",
                    test_case.original
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn test_street_language() {
        let cases = [
            ("east cape alley", "en"),
            ("71st street west", "en"),
            ("jean-paul avenue south", "en"),
            ("avenue jean-paul sud", "fr"),
            ("3e rang", "fr"),
            ("chemin central (havre-aux-maisons)", "fr"),
            // Without generic: French by default
            ("east cape", "fr"),
        ];
        for (normalized, expected) in cases {
            assert_eq!(street_language(normalized), expected, "{normalized}");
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

    #[test]
    fn test_discriminator() {
        let cases = [
            ("Route 199 (Grande-Entrée)", Some("Grande-Entrée")),
            ("Chemin Principal", None),
            ("Chemin (du Quai) Sud", None),
            ("", None),
        ];
        for (street_name, discriminator_of_street) in cases {
            assert_eq!(
                discriminator(street_name),
                discriminator_of_street,
                "{street_name}"
            );
        }
    }
}
