//! Street name comparison and normalization utilities.

use crate::db::property_registry::queries::fetch_lookup_descriptio_as_hashset;
use anyhow::Result;
use std::collections::HashSet;

/// Normalize Latin text by removing accents and special characters
pub fn normalize_latin_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ÿ' => 'y',
            'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
            'È' | 'É' | 'Ê' | 'Ë' => 'E',
            'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
            'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => 'O',
            'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
            'Ç' => 'C',
            'Ñ' => 'N',
            'Ÿ' => 'Y',
            _ => c,
        })
        .collect()
}

/// Normalize street name for comparison by:
/// - Removing accents and special characters
/// - Converting to lowercase
/// - Normalizing whitespace
/// - Normalizing saint/sainte abbreviations (only when followed by a dash)
pub fn normalize_street_name(name: &str) -> String {
    let mut result = normalize_latin_text(name)
        .replace("' ", "'")
        .to_lowercase()
        .trim()
        .to_string();

    // Normalize whitespace
    result = result
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();

    // Normalize saint/sainte abbreviations, but only when followed by a dash
    result = result
        .replace(" st-", " saint-")
        .replace(" ste-", " sainte-")
        .replace("-st-", "-saint-")
        .replace("-ste-", "-sainte-")
        .replace(" st. ", " saint-")
        .replace(" ste. ", " sainte-")
        .replace("-st. ", "-saint-")
        .replace("-ste. ", "-sainte-");

    result
}

pub struct StreetNameComparer {
    street_types: HashSet<String>,
    determinants: HashSet<String>,
    orientations: HashSet<String>,
}

impl StreetNameComparer {
    pub async fn new() -> Result<Self> {
        let street_types =
            fetch_lookup_descriptio_as_hashset("code_generique_adresse", None).await?;
        let determinants = fetch_lookup_descriptio_as_hashset("code_lien_adresse", None).await?;
        let orientations =
            fetch_lookup_descriptio_as_hashset("code_orientation_adresse", None).await?;

        Ok(Self {
            street_types,
            determinants,
            orientations,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_comparer() -> StreetNameComparer {
        let mut street_types = HashSet::new();
        street_types.insert("rue".to_string());
        street_types.insert("avenue".to_string());
        street_types.insert("boulevard".to_string());

        let mut determinants = HashSet::new();
        determinants.insert("du".to_string());
        determinants.insert("de la".to_string());
        determinants.insert("de l'".to_string());
        determinants.insert("de".to_string());
        determinants.insert("des".to_string());
        determinants.insert("d'".to_string());

        let mut orientations = HashSet::new();
        orientations.insert("nord".to_string());
        orientations.insert("sud".to_string());
        orientations.insert("est".to_string());
        orientations.insert("ouest".to_string());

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
    fn test_normalize_latin_text() {
        assert_eq!(normalize_latin_text("éèêë"), "eeee");
        assert_eq!(normalize_latin_text("àáâäãå"), "aaaaaa");
        assert_eq!(normalize_latin_text("ìíîï"), "iiii");
        assert_eq!(normalize_latin_text("òóôöõ"), "ooooo");
        assert_eq!(normalize_latin_text("ùúûü"), "uuuu");
        assert_eq!(normalize_latin_text("ç"), "c");
        assert_eq!(normalize_latin_text("ñ"), "n");
        assert_eq!(normalize_latin_text("ÿ"), "y");
        assert_eq!(normalize_latin_text("ÉÈÊË"), "EEEE");
        assert_eq!(normalize_latin_text("ÀÁÂÄÃÅ"), "AAAAAA");
        assert_eq!(normalize_latin_text("ÌÍÎÏ"), "IIII");
        assert_eq!(normalize_latin_text("ÒÓÔÖÕ"), "OOOOO");
        assert_eq!(normalize_latin_text("ÙÚÛÜ"), "UUUU");
        assert_eq!(normalize_latin_text("Ç"), "C");
        assert_eq!(normalize_latin_text("Ñ"), "N");
        assert_eq!(normalize_latin_text("Ÿ"), "Y");
        assert_eq!(normalize_latin_text("Rue du Château"), "Rue du Chateau");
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
