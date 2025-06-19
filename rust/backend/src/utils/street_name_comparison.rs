//! Street name comparison and normalization utilities.

use anyhow::Result;
use regex::Regex;
use shared::config::{
    normalize_latin_text, unabbreviate_saint, STREET_DETERMINANTS_NORMALIZED,
    STREET_GENERICS_NORMALIZED, STREET_NUMBER_SUFFIXES, STREET_ORIENTATIONS_NORMALIZED,
};
use std::collections::HashSet;

/// Structure to hold the parsed components of a street name
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ParsedStreetName {
    pub original: String,
    pub normalized: String,
    pub generic: Option<String>,
    pub specific: String,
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

    result
}

pub struct StreetNameComparer {
    street_types: HashSet<String>,
    determinants: HashSet<String>,
    orientations: HashSet<String>,
}

impl StreetNameComparer {
    pub async fn new() -> Result<Self> {
        // Convert the static arrays to HashSets for efficient lookups
        let street_types: HashSet<String> = STREET_GENERICS_NORMALIZED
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
            street_types,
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
            if self.street_types.contains(*first_word) {
                result.generic = Some(first_word.to_string());
                words.remove(0);
            }
        }
        // Check suffix only if a prefix was not found
        if result.generic.is_none() {
            if let Some(last_word) = words.last() {
                if self.street_types.contains(*last_word) {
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
        result.specific = remaining_text;

        // 4. Check if the specific part is numeric
        let re = Regex::new(r"^(\d+)(\D*)$").unwrap();
        if let Some(caps) = re.captures(&result.specific) {
            result.is_number = true;
            if let Some(num_match) = caps.get(1) {
                if let Ok(num) = num_match.as_str().parse::<i32>() {
                    result.number = Some(num);
                }
            }
            if let Some(suffix_match) = caps.get(2) {
                let suffix = suffix_match.as_str().trim();
                if !suffix.is_empty() {
                    result.number_suffix = Some(suffix.to_string());
                }
            }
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
            if self.street_types.contains(first_word) {
                return (name[first_word_end..].trim_start(), true);
            }
        }
        (name, false)
    }

    /// Strips common street type suffixes (e.g., "100e avenue")
    fn strip_generic_suffix<'a>(&self, name: &'a str) -> (&'a str, bool) {
        if let Some(last_space) = name.rfind(' ') {
            let last_word = &name[last_space + 1..];
            if self.street_types.contains(last_word) {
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
pub fn parse_street_name(street_name: &str) -> ParsedStreetName {
    let normalized = normalize_street_name(street_name);

    // Try to match known generic parts at the beginning
    for generic in STREET_GENERICS_NORMALIZED.iter() {
        if normalized.starts_with(generic)
            && (normalized.len() == generic.len()
                || normalized.chars().nth(generic.len()) == Some(' '))
        {
            // We found a generic part at the beginning, now parse the rest
            let rest = normalized[generic.len()..].trim();

            // Check if the rest starts with a determinant
            for det in STREET_DETERMINANTS_NORMALIZED.iter() {
                if rest.starts_with(det)
                    && (rest.len() == det.len() || rest.chars().nth(det.len()) == Some(' '))
                {
                    // We found a determinant, the remainder is the specific part
                    let specific = rest[det.len()..].trim();

                    // Check if the specific part is a number with suffix
                    let (is_number, number, number_suffix) = parse_numbered_street(specific);

                    return ParsedStreetName {
                        original: street_name.to_string(),
                        normalized: normalized.clone(),
                        generic: Some(generic.to_string()),
                        determinant: Some(det.to_string()),
                        specific: specific.to_string(),
                        orientation: None,
                        is_number,
                        number,
                        number_suffix,
                    };
                }
            }

            // No determinant found, the rest is just the specific part
            // Check if the specific part is a number with suffix
            let (is_number, number, number_suffix) = parse_numbered_street(rest);

            return ParsedStreetName {
                original: street_name.to_string(),
                normalized: normalized.clone(),
                generic: Some(generic.to_string()),
                determinant: None,
                specific: rest.to_string(),
                orientation: None,
                is_number,
                number,
                number_suffix,
            };
        }
    }

    // If we get here, we couldn't identify a generic part at the beginning
    // Let's check if it's a numbered street
    let (is_number, number, number_suffix) = parse_numbered_street(&normalized);
    if is_number {
        return ParsedStreetName {
            original: street_name.to_string(),
            normalized: normalized.clone(),
            generic: None,
            determinant: None,
            specific: normalized.clone(),
            orientation: None,
            is_number,
            number,
            number_suffix,
        };
    }

    // Default case: just use the whole string as the specific part
    ParsedStreetName {
        original: street_name.to_string(),
        normalized: normalized.clone(),
        generic: None,
        determinant: None,
        specific: normalized,
        orientation: None,
        is_number: false,
        number: None,
        number_suffix: None,
    }
}

/// Helper function to parse a numbered street
/// Returns a tuple of (is_number, number, number_suffix)
fn parse_numbered_street(text: &str) -> (bool, Option<i32>, Option<String>) {
    // First try to match a number followed by a known suffix
    for suffix in STREET_NUMBER_SUFFIXES.iter() {
        let pattern = format!(r"^(\d+){}(.*)$", suffix);
        if let Ok(regex) = Regex::new(&pattern) {
            if let Some(captures) = regex.captures(text) {
                if let Some(num_match) = captures.get(1) {
                    if let Ok(num) = num_match.as_str().parse::<i32>() {
                        let full_suffix =
                            format!("{}{}", suffix, captures.get(2).map_or("", |m| m.as_str()));
                        return (true, Some(num), Some(full_suffix.trim().to_string()));
                    }
                }
            }
        }
    }

    // If no known suffix is found, try to match any number with remaining text
    let numbered_regex = Regex::new(r"^(\d+)(\D*)$").unwrap();
    if let Some(captures) = numbered_regex.captures(text) {
        let number = captures
            .get(1)
            .map(|m| m.as_str().parse::<i32>().unwrap_or(0));
        let suffix = captures
            .get(2)
            .map(|m| {
                let s = m.as_str().trim();
                if s.is_empty() {
                    None
                } else {
                    Some(s.to_string())
                }
            })
            .flatten();

        return (true, number, suffix);
    }

    (false, None, None)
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
        let street_types: HashSet<String> = STREET_GENERICS_NORMALIZED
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
            street_types,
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

        assert_eq!(
            comparer.parse("Rue de la Paix Ouest"),
            ParsedStreetName {
                original: "Rue de la Paix Ouest".to_string(),
                normalized: "rue de la paix ouest".to_string(),
                generic: Some("rue".to_string()),
                specific: "paix".to_string(),
                determinant: Some("de la".to_string()),
                orientation: Some("ouest".to_string()),
                ..Default::default()
            }
        );

        assert_eq!(
            comparer.parse("100e Avenue"),
            ParsedStreetName {
                original: "100e Avenue".to_string(),
                normalized: "100e avenue".to_string(),
                generic: Some("avenue".to_string()),
                specific: "100e".to_string(),
                determinant: None,
                orientation: None,
                is_number: true,
                number: Some(100),
                number_suffix: Some("e".to_string()),
            }
        );

        assert_eq!(
            comparer.parse("Boulevard des Forges"),
            ParsedStreetName {
                original: "Boulevard des Forges".to_string(),
                normalized: "boulevard des forges".to_string(),
                generic: Some("boulevard".to_string()),
                specific: "forges".to_string(),
                determinant: Some("des".to_string()),
                orientation: None,
                ..Default::default()
            }
        );

        assert_eq!(
            comparer.parse("Chemin du Lac"),
            ParsedStreetName {
                original: "Chemin du Lac".to_string(),
                normalized: "chemin du lac".to_string(),
                generic: Some("chemin".to_string()),
                determinant: Some("du".to_string()),
                specific: "lac".to_string(),
                orientation: None,
                is_number: false,
                number: None,
                number_suffix: None,
            }
        );

        assert_eq!(
            comparer.parse("1re Rue"),
            ParsedStreetName {
                original: "1re Rue".to_string(),
                normalized: "1re rue".to_string(),
                generic: Some("rue".to_string()),
                specific: "1re".to_string(),
                determinant: None,
                orientation: None,
                is_number: true,
                number: Some(1),
                number_suffix: Some("re".to_string()),
            }
        );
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
    }
}
