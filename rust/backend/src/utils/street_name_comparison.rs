//! Street name comparison and normalization utilities.

use anyhow::Result;
use regex::Regex;
use shared::config::{
    normalize_latin_text, unabbreviate_saint, REPLACE_NUMBER_SUFFIXES_MAP,
    STREET_DETERMINANTS_NORMALIZED, STREET_GENERICS_NORMALIZED, STREET_NUMBER_SUFFIXES,
    STREET_ORIENTATIONS_NORMALIZED,
};
use std::collections::HashSet;

/// Structure to hold the parsed components of a street name
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ParsedStreetName {
    pub original: String,
    pub normalized: String,
    pub generic: Option<String>,
    pub specific: Option<String>,
    pub determinant: Option<String>,
    pub orientation: Option<String>,
    pub is_number: bool,
    pub number: Option<i32>,
    pub number_suffix: Option<String>,
}

/// Normalize street name for comparison by:
/// - Removing accents and special characters
/// - Converting to lowercase
/// - Normalizing whitespace
/// - Normalizing saint/sainte abbreviations (only when followed by a dash)
/// - Normalizing number suffixes (e.g., "ième" -> "e", "ère" -> "re") only when preceded by a number and followed by a space or end of string
pub fn normalize_street_name(name: &str) -> String {
    // First normalize Latin characters
    let normalized = normalize_latin_text(name)
        .replace("' ", "'")
        .to_lowercase()
        .trim()
        .to_string();

    // Normalize whitespace
    let normalized = normalized
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();

    // Unabbreviate saint/sainte
    let normalized_lowercase = normalized.to_lowercase();
    let result = unabbreviate_saint(&normalized_lowercase);

    // Normalize number suffixes only when preceded by a number and followed by a space or end of string
    let mut result_with_normalized_suffixes = result.clone();

    // Use regex to find patterns like "123ième " or "123ième$" and replace only the suffix part
    for (original, replacement) in REPLACE_NUMBER_SUFFIXES_MAP.iter() {
        let pattern = format!(r"(\d+){}(\s|$)", regex::escape(original));
        if let Ok(re) = regex::Regex::new(&pattern) {
            result_with_normalized_suffixes = re
                .replace_all(
                    &result_with_normalized_suffixes,
                    |caps: &regex::Captures| format!("{}{}{}", &caps[1], replacement, &caps[2]),
                )
                .to_string();
        }
    }

    result_with_normalized_suffixes
}

pub struct StreetNameComparer {
    generics: HashSet<String>,
    determinants: HashSet<String>,
    orientations: HashSet<String>,
}

impl StreetNameComparer {
    pub async fn new() -> Result<Self> {
        // Convert the static arrays to HashSets for efficient lookups
        let generics: HashSet<String> = STREET_GENERICS_NORMALIZED
            .iter()
            .map(|s| s.to_string())
            .collect();
        let determinants: HashSet<String> = STREET_DETERMINANTS_NORMALIZED
            .iter()
            .map(|s| s.to_string())
            .collect();
        let orientations: HashSet<String> = STREET_ORIENTATIONS_NORMALIZED
            .iter()
            .map(|s| s.to_string())
            .collect();

        Ok(Self {
            generics,
            determinants,
            orientations,
        })
    }

    /// Takes a full street name and returns its parsed components.
    pub fn parse(&self, name: &str) -> ParsedStreetName {
        let normalized_name = normalize_street_name(name);
        let mut words: Vec<&str> = normalized_name.split_whitespace().collect();
        let mut result = ParsedStreetName {
            original: name.to_string(),
            normalized: normalized_name.clone(),
            ..Default::default()
        };

        // 1. Extract orientation from the end
        if let Some(last_word) = words.last() {
            if self.orientations.contains(*last_word) {
                result.orientation = Some(last_word.to_string());
                words.pop();
            }
        }

        // 2. Extract generic type (can be prefix or suffix)
        if let Some(first_word) = words.first() {
            if self.generics.contains(*first_word) {
                result.generic = Some(first_word.to_string());
                words.remove(0);
            }
        }
        // Check suffix only if a prefix was not found
        if result.generic.is_none() {
            if let Some(last_word) = words.last() {
                if self.generics.contains(*last_word) {
                    result.generic = Some(last_word.to_string());
                    words.pop();
                }
            }
        }

        // 3. Extract determinant from the beginning of the remaining words
        let mut sorted_determinants: Vec<_> = self.determinants.iter().collect();
        sorted_determinants.sort_unstable_by_key(|b| std::cmp::Reverse(b.len()));

        let mut remaining_text = words.join(" ");
        for det in &sorted_determinants {
            let pattern = if det.ends_with('\'') {
                det.to_string()
            } else {
                format!("{} ", det)
            };
            if let Some(stripped) = remaining_text.strip_prefix(&pattern) {
                if !stripped.is_empty() {
                    result.determinant = Some(det.trim().to_string());
                    remaining_text = stripped.to_string();
                    break; // Restart the loop with the new, shorter string
                }
            }
        }
        result.specific = Some(remaining_text);

        // 4. Check for numbered streets - search in all words, not just specific
        // This helps identify both "100e Avenue" and "Avenue 100e" patterns
        let mut found_number = false;

        // First check in the specific part (most common case)
        if let Some(specific_text) = &result.specific {
            for suffix in STREET_NUMBER_SUFFIXES.iter() {
                let pattern = format!(r"^(\d+){}(.*)$", suffix);
                if let Ok(regex) = Regex::new(&pattern) {
                    if let Some(captures) = regex.captures(specific_text) {
                        if let Some(num_match) = captures.get(1) {
                            if let Ok(num) = num_match.as_str().parse::<i32>() {
                                result.is_number = true;
                                result.number = Some(num);
                                result.number_suffix = Some(suffix.to_string());
                                found_number = true;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // If no number found in specific, check in the original normalized name
        // This catches cases where the number might be in a different position
        if !found_number {
            for word in normalized_name.split_whitespace() {
                for suffix in STREET_NUMBER_SUFFIXES.iter() {
                    let pattern = format!(r"^(\d+){}$", suffix);
                    if let Ok(regex) = Regex::new(&pattern) {
                        if let Some(captures) = regex.captures(word) {
                            if let Some(num_match) = captures.get(1) {
                                if let Ok(num) = num_match.as_str().parse::<i32>() {
                                    result.is_number = true;
                                    result.number = Some(num);
                                    result.number_suffix = Some(suffix.to_string());
                                    found_number = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                if found_number {
                    break;
                }
            }
        }

        // If there's a determinant, never treat it as a numbered street
        // This handles cases like "Rang des 20"
        if result.determinant.is_some() {
            result.is_number = false;
            result.number = None;
            result.number_suffix = None;
        } else if result.is_number {
            // For numbered streets, clear the specific field
            result.specific = None;
        }

        result
    }

    /// Takes a full street name and returns a processed core name
    /// by stripping orientations, generics, and determinants in the correct order.
    pub fn get_processed_core_name(&self, name: &str) -> String {
        // First normalize the street name to handle accents, case, and saint/sainte abbreviations
        let normalized_name = normalize_street_name(name);

        // 1. Strip orientation from the end
        let without_orientation = self.strip_orientation_suffix(&normalized_name);

        // 2. Strip generic from the end, then from the beginning
        let (after_suffix, suffix_stripped) = self.strip_generic_suffix(without_orientation);
        let (after_prefix, prefix_stripped) = self.strip_generic_prefix(after_suffix);

        let generic_was_stripped = suffix_stripped || prefix_stripped;

        // 3. Strip determinant from the beginning, but only if a generic was
        //    already stripped.
        if generic_was_stripped {
            self.normalize_determinants(after_prefix)
        } else {
            after_prefix.to_string()
        }
    }

    /// Strips common street type prefixes (rue, av, etc.) from a street name.
    fn strip_generic_prefix<'a>(&self, name: &'a str) -> (&'a str, bool) {
        if let Some(first_word_end) = name.find(' ') {
            let first_word = &name[..first_word_end];
            if self.generics.contains(first_word) {
                return (name[first_word_end..].trim_start(), true);
            }
        }
        (name, false)
    }

    /// Strips common street type suffixes (e.g., "100e avenue")
    fn strip_generic_suffix<'a>(&self, name: &'a str) -> (&'a str, bool) {
        if let Some(last_space) = name.rfind(' ') {
            let last_word = &name[last_space + 1..];
            if self.generics.contains(last_word) {
                return (name[..last_space].trim_end(), true);
            }
        }
        (name, false)
    }

    /// Strips common French determinant prefixes (du, de la, etc.) from a name.
    /// Does not strip if the name is a single word (e.g., "de").
    pub fn normalize_determinants(&self, name: &str) -> String {
        let mut current_name = name.to_string();

        // Sort determinants by length descending to match longer ones first (e.g., "de l'" before "de")
        let mut sorted_determinants: Vec<_> = self.determinants.iter().collect();
        sorted_determinants.sort_unstable_by_key(|b| std::cmp::Reverse(b.len()));

        loop {
            let mut was_stripped = false;
            for det in &sorted_determinants {
                let pattern = if det.ends_with('\'') {
                    det.to_string()
                } else {
                    format!("{} ", det)
                };

                if let Some(stripped) = current_name.strip_prefix(&pattern) {
                    // Don't strip if it leaves an empty string.
                    if !stripped.is_empty() {
                        current_name = stripped.to_string();
                        was_stripped = true;
                        break; // Restart the loop with the new, shorter string
                    }
                }
            }
            if !was_stripped {
                break; // No more determinants found at the beginning
            }
        }
        current_name
    }

    // Strips orientation suffix if present
    fn strip_orientation_suffix<'a>(&self, name: &'a str) -> &'a str {
        if let Some(last_space) = name.rfind(' ') {
            let last_word = &name[last_space + 1..];
            if self.orientations.contains(last_word) {
                return name[..last_space].trim_end();
            }
        }
        name
    }
}

/// Parse a street name into its components
/// @deprecated Use StreetNameComparer.parse instead
/// This function is kept for backward compatibility only
pub fn parse_street_name(street_name: &str) -> ParsedStreetName {
    // Use the new implementation via StreetNameComparer
    let comparer = create_test_comparer();
    comparer.parse(street_name)
}

/// Extract street components suitable for creating a CombinedStreet record
pub fn extract_street_components(
    street_name: &str,
) -> (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i32>,
    Option<String>,
) {
    // Use the existing StreetNameComparer to parse the street name
    let comparer = create_test_comparer();
    let parsed = comparer.parse(street_name);

    // Return components in the format needed for CombinedStreet creation:
    // (normalized_name, generic, specific, determinant, orientation, number, number_suffix)
    (
        parsed.normalized,
        parsed.generic,
        parsed.specific,
        parsed.determinant,
        parsed.orientation,
        parsed.number,
        parsed.number_suffix,
    )
}

/// Create a test comparer for use in non-async contexts
/// This is useful for extracting components without needing to use async
pub fn create_test_comparer() -> StreetNameComparer {
    use shared::config::{
        STREET_DETERMINANTS_NORMALIZED, STREET_GENERICS_NORMALIZED, STREET_ORIENTATIONS_NORMALIZED,
    };

    // Convert the static arrays to HashSets for efficient lookups
    let generics: HashSet<String> = STREET_GENERICS_NORMALIZED
        .iter()
        .map(|s| s.to_string())
        .collect();
    let determinants: HashSet<String> = STREET_DETERMINANTS_NORMALIZED
        .iter()
        .map(|s| s.to_string())
        .collect();
    let orientations: HashSet<String> = STREET_ORIENTATIONS_NORMALIZED
        .iter()
        .map(|s| s.to_string())
        .collect();

    StreetNameComparer {
        generics,
        determinants,
        orientations,
    }
}

impl ParsedStreetName {
    /// Normalize any number suffixes in the street name
    pub fn normalize_suffixes(&mut self) {
        // No need to do anything here since normalization is done in normalize_street_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn create_test_comparer() -> StreetNameComparer {
        use shared::config::{
            STREET_DETERMINANTS_NORMALIZED, STREET_GENERICS_NORMALIZED,
            STREET_ORIENTATIONS_NORMALIZED,
        };

        // Convert the static arrays to HashSets for efficient lookups
        let generics: HashSet<String> = STREET_GENERICS_NORMALIZED
            .iter()
            .map(|s| s.to_string())
            .collect();
        let determinants: HashSet<String> = STREET_DETERMINANTS_NORMALIZED
            .iter()
            .map(|s| s.to_string())
            .collect();
        let orientations: HashSet<String> = STREET_ORIENTATIONS_NORMALIZED
            .iter()
            .map(|s| s.to_string())
            .collect();

        StreetNameComparer {
            generics,
            determinants,
            orientations,
        }
    }

    #[test]
    fn test_strip_generic_prefix() {
        let comparer = create_test_comparer();
        assert_eq!(
            comparer.strip_generic_prefix("rue de la paix"),
            ("de la paix", true)
        );
        assert_eq!(
            comparer.strip_generic_prefix("avenue du parc"),
            ("du parc", true)
        );
        assert_eq!(
            comparer.strip_generic_prefix("boulevard saint-laurent"),
            ("saint-laurent", true)
        );
        assert_eq!(
            comparer.strip_generic_prefix("boubou saint-laurent"),
            ("boubou saint-laurent", false)
        );
    }

    #[test]
    fn test_strip_generic_suffix() {
        let comparer = create_test_comparer();
        assert_eq!(comparer.strip_generic_suffix("100e avenue"), ("100e", true));
        assert_eq!(
            comparer.strip_generic_suffix("avenue 100e"),
            ("avenue 100e", false)
        );
        assert_eq!(
            comparer.strip_generic_suffix("principale rue"),
            ("principale", true)
        );
    }

    #[test]
    fn test_normalize_determinants() {
        let comparer = create_test_comparer();
        assert_eq!(comparer.normalize_determinants("du parc"), "parc");
        assert_eq!(comparer.normalize_determinants("de la reunion"), "reunion");
        assert_eq!(comparer.normalize_determinants("de l'eglise"), "eglise");
        assert_eq!(comparer.normalize_determinants("d'eau"), "eau");
        assert_eq!(
            comparer.normalize_determinants("chemin de la cote"),
            "chemin de la cote"
        );
        assert_eq!(
            comparer.normalize_determinants("de"),
            "de",
            "Should not strip if it is the only word"
        );
        assert_eq!(
            comparer.normalize_determinants("des grands-jardins"),
            "grands-jardins"
        );
        assert_eq!(
            comparer.normalize_determinants("de la petite ourse"),
            "petite ourse"
        );
    }

    #[test]
    fn test_strip_orientation_suffix() {
        let comparer = create_test_comparer();
        assert_eq!(
            comparer.strip_orientation_suffix("rue du parc nord"),
            "rue du parc"
        );
        assert_eq!(
            comparer.strip_orientation_suffix("avenue de la reunion sud"),
            "avenue de la reunion"
        );
        assert_eq!(
            comparer.strip_orientation_suffix("boulevard des reves est"),
            "boulevard des reves"
        );
        assert_eq!(
            comparer.strip_orientation_suffix("boulevard du nordet"),
            "boulevard du nordet"
        );
        assert_eq!(comparer.get_processed_core_name("rue des pins"), "pins");
    }

    #[test]
    fn test_get_processed_core_name() {
        let comparer = create_test_comparer();
        assert_eq!(
            comparer.get_processed_core_name("rue de la paix nord"),
            "paix"
        );
        assert_eq!(comparer.get_processed_core_name("avenue du parc"), "parc");
        assert_eq!(
            comparer.get_processed_core_name("boulevard de de l'orme"),
            "orme"
        );
        assert_eq!(comparer.get_processed_core_name("rue dé ouest"), "de");
        assert_eq!(
            comparer.get_processed_core_name("100e avenue ouest"),
            "100e"
        );
        assert_eq!(
            comparer.get_processed_core_name("de l'eglise"),
            "de l'eglise",
            "Should not strip determinant if there is no generic"
        );
        assert_eq!(
            comparer.get_processed_core_name("de la reunion"),
            "de la reunion",
            "Should not strip determinant if it is the only part of the name"
        );

        // Test the specific case that was failing
        assert_eq!(
            comparer.get_processed_core_name("avenue pacific"),
            "pacific"
        );
        assert_eq!(
            comparer.get_processed_core_name("rue du pacifique"),
            "pacifique"
        );

        // Test saint/sainte abbreviation normalization
        assert_eq!(
            comparer.get_processed_core_name("rue st-jean"),
            "saint-jean"
        );
        assert_eq!(
            comparer.get_processed_core_name("avenue ste-marie"),
            "sainte-marie"
        );
        assert_eq!(
            comparer.get_processed_core_name("boulevard st-laurent nord"),
            "saint-laurent"
        );

        // Test that saint/sainte without dash are NOT normalized (kept as is)
        assert_eq!(comparer.get_processed_core_name("rue st jean"), "st jean");
    }

    #[test]
    fn test_parse_street_name() {
        let comparer = create_test_comparer();

        // Test cases with short and long suffix forms
        let test_cases = vec![
            // Short suffix forms
            (
                "100e Avenue",
                ParsedStreetName {
                    original: "100e Avenue".to_string(),
                    normalized: "100e avenue".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(100),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "Avenue 100e",
                ParsedStreetName {
                    original: "Avenue 100e".to_string(),
                    normalized: "avenue 100e".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(100),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "1re Avenue",
                ParsedStreetName {
                    original: "1re Avenue".to_string(),
                    normalized: "1re avenue".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            (
                "Avenue 1ère",
                ParsedStreetName {
                    original: "Avenue 1ère".to_string(),
                    normalized: "avenue 1re".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            // Long suffix forms that should be normalized
            (
                "100ième Avenue",
                ParsedStreetName {
                    original: "100ième Avenue".to_string(),
                    normalized: "100e avenue".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(100),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "1ère Avenue",
                ParsedStreetName {
                    original: "1ère Avenue".to_string(),
                    normalized: "1re avenue".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            (
                "1re Avenue",
                ParsedStreetName {
                    original: "1re Avenue".to_string(),
                    normalized: "1re avenue".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(1),
                    number_suffix: Some("re".to_string()),
                },
            ),
            // Highway numbers should remain in the specific field
            (
                "Route 132",
                ParsedStreetName {
                    original: "Route 132".to_string(),
                    normalized: "route 132".to_string(),
                    generic: Some("route".to_string()),
                    specific: Some("132".to_string()),
                    determinant: None,
                    orientation: None,
                    is_number: false,
                    number: None,
                    number_suffix: None,
                },
            ),
            (
                "Route 132e",
                ParsedStreetName {
                    original: "Route 132e".to_string(),
                    normalized: "route 132e".to_string(),
                    generic: Some("route".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: None,
                    is_number: true,
                    number: Some(132),
                    number_suffix: Some("e".to_string()),
                },
            ),
            // Numbers with determinants should remain in specific
            (
                "Rang des 21",
                ParsedStreetName {
                    original: "Rang des 21".to_string(),
                    normalized: "rang des 21".to_string(),
                    generic: Some("rang".to_string()),
                    specific: Some("21".to_string()),
                    determinant: Some("des".to_string()),
                    orientation: None,
                    is_number: false,
                    number: None,
                    number_suffix: None,
                },
            ),
            (
                "Rang des Deux-Cents",
                ParsedStreetName {
                    original: "Rang des Deux-Cents".to_string(),
                    normalized: "rang des deux-cents".to_string(),
                    generic: Some("rang".to_string()),
                    specific: Some("deux-cents".to_string()),
                    determinant: Some("des".to_string()),
                    orientation: None,
                    is_number: false,
                    number: None,
                    number_suffix: None,
                },
            ),
            // Additional test cases for numbered streets
            (
                "10e Rue Nord",
                ParsedStreetName {
                    original: "10e Rue Nord".to_string(),
                    normalized: "10e rue nord".to_string(),
                    generic: Some("rue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: Some("nord".to_string()),
                    is_number: true,
                    number: Some(10),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "Rue 10e Nord",
                ParsedStreetName {
                    original: "Rue 10e Nord".to_string(),
                    normalized: "rue 10e nord".to_string(),
                    generic: Some("rue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: Some("nord".to_string()),
                    is_number: true,
                    number: Some(10),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "2e Avenue Est",
                ParsedStreetName {
                    original: "2e Avenue Est".to_string(),
                    normalized: "2e avenue est".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: Some("est".to_string()),
                    is_number: true,
                    number: Some(2),
                    number_suffix: Some("e".to_string()),
                },
            ),
            (
                "Avenue 2e Est",
                ParsedStreetName {
                    original: "Avenue 2e Est".to_string(),
                    normalized: "avenue 2e est".to_string(),
                    generic: Some("avenue".to_string()),
                    specific: None,
                    determinant: None,
                    orientation: Some("est".to_string()),
                    is_number: true,
                    number: Some(2),
                    number_suffix: Some("e".to_string()),
                },
            ),
        ];

        for (input, expected) in test_cases {
            let result = comparer.parse(input);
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
        assert_eq!(normalize_street_name("rue st-jean"), "rue saint-jean");
        assert_eq!(normalize_street_name("rue ste-anne"), "rue sainte-anne");
        assert_eq!(normalize_street_name("rue st. paul"), "rue saint-paul");
        assert_eq!(normalize_street_name("rue ste. marie"), "rue sainte-marie");

        // Test that saint/sainte without dash are NOT normalized
        assert_eq!(normalize_street_name("rue st jean"), "rue st jean");
        assert_eq!(normalize_street_name("rue ste anne"), "rue ste anne");

        // Test combined cases
        assert_eq!(
            normalize_street_name("Rue Ste-Thérèse"),
            "rue sainte-therese"
        );
        assert_eq!(
            normalize_street_name("Boulevard St-Laurent Nord"),
            "boulevard saint-laurent nord"
        );

        // Test number suffix normalization
        assert_eq!(normalize_street_name("100ième Avenue"), "100e avenue");
        assert_eq!(normalize_street_name("1ère Rue"), "1re rue");
        assert_eq!(normalize_street_name("2ième"), "2e");

        // Test that number suffixes are NOT normalized when not preceded by a number
        assert_eq!(normalize_street_name("Thérèse"), "therese");
        assert_eq!(normalize_street_name("Rivière"), "riviere");

        // Test that number suffixes are NOT normalized when not followed by a space or end of string
        assert_eq!(normalize_street_name("123ièmeAve"), "123iemeave");
        assert_eq!(normalize_street_name("1èreAvenue"), "1ereavenue");
    }

    #[test]
    fn test_normalize_number_suffix() {
        // Test number suffix normalization with normalize_street_name
        assert_eq!(normalize_street_name("1ème"), "1e");
        assert_eq!(normalize_street_name("2ième"), "2e");
        assert_eq!(normalize_street_name("1ère"), "1re");
        assert_eq!(normalize_street_name("3ière"), "3re");
        assert_eq!(normalize_street_name("1ier"), "1er");

        // Test that standard suffixes are unchanged
        assert_eq!(normalize_street_name("1e"), "1e");
        assert_eq!(normalize_street_name("2er"), "2er");
        assert_eq!(normalize_street_name("3re"), "3re");
        assert_eq!(normalize_street_name("4th"), "4th");

        // Test that number suffixes are NOT normalized when not preceded by a number
        assert_eq!(normalize_street_name("Thérèse"), "therese");
        assert_eq!(normalize_street_name("Rivière"), "riviere");

        // Test that number suffixes are NOT normalized when not followed by a space or end of string
        assert_eq!(normalize_street_name("123ièmeAve"), "123iemeave");
        assert_eq!(normalize_street_name("1èreAvenue"), "1ereavenue");
    }
}
