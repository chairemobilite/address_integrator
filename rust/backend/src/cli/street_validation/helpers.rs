use colored::*;
use std::collections::{HashMap, HashSet};
use strsim;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{
    AllParsedStreetsByDataSource, PROPERTY_REGISTRY_SOURCE, REQUIRED_SOURCES,
};
use crate::db::openstreetmap::queries::OsmStreet;
use shared::config::STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL;
use shared::types::parsed_street::ParsedStreet;

/// Helper function to get the list of data sources for a given normalized street name
pub fn get_sources_for_normalized(
    normalized: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Vec<String> {
    all_parsed_streets_by_data_source
        .iter()
        .filter_map(|(source_name, street_data)| {
            if street_data.contains_key(normalized) {
                Some(source_name.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Calculate number similarity percentage between two parsed street names
/// Returns 100.0 if numbers match exactly, 0.0 if they don't match, or 0.0 if either doesn't have a number
pub fn calculate_number_similarity(street1: &ParsedStreet, street2: &ParsedStreet) -> i16 {
    match (street1.number, street2.number) {
        (Some(num1), Some(num2)) if num1 == num2 => 100,
        _ => 0,
    }
}

/// Check if two numbered streets have matching number, suffix, and generic
/// This handles cases where the generic and number are in different positions
/// (e.g., "Rang 4e" matches "4e Rang" on these components)
/// Returns true if number, suffix, and generic all match
pub fn numbered_streets_match_number_and_generic(
    street1: &ParsedStreet,
    street2: &ParsedStreet,
) -> bool {
    // Both must have numbers
    let (Some(num1), Some(num2)) = (street1.number, street2.number) else {
        return false;
    };

    // Numbers must match
    if num1 != num2 {
        return false;
    }

    // Number suffixes must match (if both have them)
    match (&street1.number_suffix, &street2.number_suffix) {
        (Some(suffix1), Some(suffix2)) => {
            if suffix1 != suffix2 {
                return false;
            }
        }
        (None, None) => {
            // Both have no suffix, that's fine
        }
        _ => {
            // One has suffix, other doesn't - don't match
            return false;
        }
    }

    // Generics must match (if both have them)
    match (&street1.generic_normalized, &street2.generic_normalized) {
        (Some(gen1), Some(gen2)) => {
            if gen1 != gen2 {
                return false;
            }
        }
        (None, None) => {
            // Both have no generic, that's fine
        }
        _ => {
            // One has generic, other doesn't - don't match
            return false;
        }
    }

    true
}

/// Calculate component-based similarity for numbered streets
/// Returns a similarity score (0-100) based on matching components
/// Only considers streets that have matching number + generic
pub fn calculate_numbered_street_component_similarity(
    street1: &ParsedStreet,
    street2: &ParsedStreet,
) -> i16 {
    // Start with number+suffix+generic as one guaranteed matching component
    let mut matching_components = 1;
    let mut total_components = 1; // Number+suffix+generic counted as 1 component

    // Determinant
    total_components += 1;
    match (
        &street1.determinant_normalized,
        &street2.determinant_normalized,
    ) {
        (Some(det1), Some(det2)) => {
            if det1 == det2 {
                matching_components += 1;
            }
        }
        (None, None) => {
            // Both have no determinant - count as match
            matching_components += 1;
        }
        _ => {
            // One has determinant, other doesn't - no match
        }
    }

    // Specific
    total_components += 1;
    match (&street1.specific_normalized, &street2.specific_normalized) {
        (Some(spec1), Some(spec2)) => {
            if spec1 == spec2 {
                matching_components += 1;
            }
        }
        (None, None) => {
            // Both have no specific - count as match
            matching_components += 1;
        }
        _ => {
            // One has specific, other doesn't - no match
        }
    }

    // Orientation
    total_components += 1;
    match (
        &street1.orientation_normalized,
        &street2.orientation_normalized,
    ) {
        (Some(orient1), Some(orient2)) => {
            if orient1 == orient2 {
                matching_components += 1;
            }
        }
        (None, None) => {
            // Both have no orientation - count as match
            matching_components += 1;
        }
        _ => {
            // One has orientation, other doesn't - no match
        }
    }

    // Discriminator
    total_components += 1;
    match (
        &street1.discriminator_normalized,
        &street2.discriminator_normalized,
    ) {
        (Some(disc1), Some(disc2)) => {
            if disc1 == disc2 {
                matching_components += 1;
            }
        }
        (None, None) => {
            // Both have no discriminator - count as match
            matching_components += 1;
        }
        _ => {
            // One has discriminator, other doesn't - no match
        }
    }

    // Calculate percentage
    if total_components > 0 {
        ((matching_components as f64 / total_components as f64) * 100.0).round() as i16
    } else {
        0
    }
}

/// Calculate specific similarity percentage between two parsed street names
/// Returns similarity percentage based on the specific_normalized part of the street names
pub fn calculate_specific_similarity(street1: &ParsedStreet, street2: &ParsedStreet) -> i16 {
    match (&street1.specific_normalized, &street2.specific_normalized) {
        (Some(spec1), Some(spec2)) => {
            let specific_similarity = strsim::levenshtein(spec1, spec2);
            let specific_max_len = std::cmp::max(spec1.len(), spec2.len());
            if specific_max_len > 0 {
                ((1.0 - (specific_similarity as f64 / specific_max_len as f64)) * 100.0).round()
                    as i16
            } else {
                100
            }
        }
        _ => 0,
    }
}

/// Calculate global similarity percentage between two parsed street names
/// Returns similarity percentage based on the full normalized street names
pub fn calculate_global_similarity(street1: &ParsedStreet, street2: &ParsedStreet) -> i16 {
    let global_similarity = strsim::levenshtein(&street1.normalized, &street2.normalized);
    let global_max_len = std::cmp::max(street1.normalized.len(), street2.normalized.len());
    if global_max_len > 0 {
        ((1.0 - (global_similarity as f64 / global_max_len as f64)) * 100.0).round() as i16
    } else {
        100
    }
}

/// Get the alt names for a given street name from the OSM data source
pub fn get_osm_alt_names(
    normalized: &str,
    all_osm_streets: &HashMap<String, OsmStreet>,
) -> Vec<String> {
    if let Some(osm_street) = all_osm_streets.get(normalized) {
        osm_street.alt_names.clone()
    } else {
        Vec::new()
    }
}

/// Find the parsed street of a normalized name in the first source, by priority order, that has it.
/// Priority order: QO (Quebec Odonyms), RQA, OSM (OpenStreetMap),
/// ODA (Statistics Canada ODA), DGEQ, PR (Property Registry)
///
/// * `normalized_street` - Normalized street name
/// * `all_parsed_streets_by_data_source` - Parsed streets by source, then by normalized name
pub fn find_parsed_street_with_priority<'a>(
    normalized_street: &str,
    all_parsed_streets_by_data_source: &'a AllParsedStreetsByDataSource,
) -> Option<&'a ParsedStreet> {
    // Define priority order of data sources
    let priority_sources = [
        "Quebec Odonyms",
        "RQA",
        "OpenStreetMap",
        "Statistics Canada ODA",
        "DGEQ",
        "Property Registry",
    ];

    priority_sources.iter().find_map(|source_name| {
        all_parsed_streets_by_data_source
            .get(*source_name)?
            .get(normalized_street)
    })
}

/// Find the parsed street of a normalized name: in the first source of the priority order having it
/// (see [`find_parsed_street_with_priority`]), else in any source (e.g. only in the RQRR)
///
/// * `normalized_street` - Normalized street name
/// * `all_parsed_streets_by_data_source` - Parsed streets by source, then by normalized name
pub fn find_parsed_street<'a>(
    normalized_street: &str,
    all_parsed_streets_by_data_source: &'a AllParsedStreetsByDataSource,
) -> Option<&'a ParsedStreet> {
    find_parsed_street_with_priority(normalized_street, all_parsed_streets_by_data_source).or_else(
        || {
            all_parsed_streets_by_data_source
                .values()
                .find_map(|source_data| source_data.get(normalized_street))
        },
    )
}

/// Whether the sources of a street include all the `REQUIRED_SOURCES` (a perfect match when it has
/// no status), except the property registry for a place: its addresses may be in another name, e.g. of
/// the street serving the island. The OSM name of a place is its OSM place (see
/// `get_place_names_in_osm`).
///
/// * `sources` - Sources having the street
/// * `is_place` - Whether the name is a RQRR place (see `get_place_normalizeds`)
pub fn in_required_sources(sources: &[String], is_place: bool) -> bool {
    REQUIRED_SOURCES
        .iter()
        .filter(|required| !(is_place && **required == PROPERTY_REGISTRY_SOURCE))
        .all(|required| sources.iter().any(|source| source == required))
}

/// Find the original street name with proper priority order for display, see
/// [`find_parsed_street_with_priority`]
pub fn find_original_name_with_priority(
    normalized_street: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Option<String> {
    find_parsed_street_with_priority(normalized_street, all_parsed_streets_by_data_source)
        .map(|parsed_street| parsed_street.original.clone())
}

/// Normalized street names of a municipality by validation category, see `categorize_normalizeds`
#[derive(Debug, Default)]
pub struct NormalizedCategories {
    /// Ignored
    pub to_ignore: HashSet<String>,
    /// All except ignored, already combined, or with all sources; or all, including ignored, if
    /// `stop_at_all_streets` is true
    pub to_iterate: HashSet<String>,
    /// All except ignored
    pub to_match_with: HashSet<String>,
    /// In all the required sources
    pub with_all_sources: HashSet<String>,
    /// Missing from at least one source
    pub with_missing_sources: HashSet<String>,
    /// Already combined
    pub with_existing_combined: HashSet<String>,
}

/// Get the streets to validate (iterate over)
/// If stop_at_all_streets is true, we show all streets including those with existing validations
/// If stop_at_all_streets is false, we show only streets missing from at least one source, exclude ignored ones,
/// and exclude streets that already have validation actions
/// The streets "with all sources" (perfect matches) are those in all the `REQUIRED_SOURCES`
pub fn categorize_normalizeds(
    all_normalizeds: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    existing_combined_group: &CombinedStreetGroup,
    stop_at_all_streets: bool,
) -> NormalizedCategories {
    // All ignored
    let mut normalizeds_to_ignore = HashSet::new();
    // All except ignored, already combined, or 100% coverage  (all sources)
    // or all, including ignored, if stop_at_all_streets is true
    let mut normalizeds_to_iterate = HashSet::new();
    // All except ignored
    let mut normalizeds_to_match_with = HashSet::new();
    // All associated with all sources
    let mut normalizeds_with_all_sources = HashSet::new();
    // All missing from at least one source
    let mut normalizeds_with_missing_sources = HashSet::new();
    // All already combined
    let mut normalizeds_with_existing_combined = HashSet::new();

    for normalized in all_normalizeds {
        let mut has_combined_data = false;
        let mut is_ignored = false;
        let mut is_errored = false;
        let mut has_missing_discriminator = false;
        let mut has_all_sources = false;

        if existing_combined_group.is_ignored(normalized) {
            is_ignored = true;
            normalizeds_to_ignore.insert(normalized.clone());
        }

        if existing_combined_group.is_errored(normalized) {
            is_errored = true;
            normalizeds_to_ignore.insert(normalized.clone()); // Treat errored as ignored for iteration
        }

        if existing_combined_group.has_missing_discriminator(normalized) {
            has_missing_discriminator = true;
            normalizeds_to_ignore.insert(normalized.clone()); // Treat missing discriminator as ignored for iteration
        }

        if existing_combined_group.has_combined(normalized) {
            has_combined_data = true;
            normalizeds_with_existing_combined.insert(normalized.clone());
        }

        let sources = get_sources_for_normalized(normalized, all_parsed_streets_by_data_source);
        if !is_ignored
            && !is_errored
            && !has_missing_discriminator
            && in_required_sources(&sources, existing_combined_group.is_place(normalized))
        {
            has_all_sources = true;
            normalizeds_with_all_sources.insert(normalized.clone());
        } else if !is_ignored && !is_errored && !has_missing_discriminator {
            normalizeds_with_missing_sources.insert(normalized.clone());
        }

        if stop_at_all_streets {
            normalizeds_to_iterate.insert(normalized.clone());
            normalizeds_to_match_with.insert(normalized.clone());
        } else {
            if !is_ignored
                && !is_errored
                && !has_missing_discriminator
                && !has_combined_data
                && !has_all_sources
            {
                normalizeds_to_iterate.insert(normalized.clone());
            }

            if !is_ignored && !is_errored && !has_missing_discriminator {
                normalizeds_to_match_with.insert(normalized.clone());
            }
        }
    }
    NormalizedCategories {
        to_ignore: normalizeds_to_ignore,
        to_iterate: normalizeds_to_iterate,
        to_match_with: normalizeds_to_match_with,
        with_all_sources: normalizeds_with_all_sources,
        with_missing_sources: normalizeds_with_missing_sources,
        with_existing_combined: normalizeds_with_existing_combined,
    }
}

/// Maximum number of streets of the municipality with a word in their specific part for this word to tell
/// streets apart, e.g. "martin" but not "riviere" or "lac" where many streets are named after one.
/// Chosen by us: a word in more streets proposes too many of them.
const MAX_STREETS_WITH_DISTINCTIVE_WORD: usize = 5;

/// Words of the normalized specific part of a street, without the determinants, e.g. "martin" and "mer"
/// for "martin-la-mer"
fn specific_words(street: &ParsedStreet) -> HashSet<&str> {
    street
        .specific_normalized
        .iter()
        .flat_map(|specific| specific.split(|character: char| !character.is_alphanumeric()))
        .filter(|word| !word.is_empty() && !is_determinant_word(word))
        .collect()
}

/// Whether the word is one of a determinant (see `STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL`), e.g.
/// "de" or "la"
fn is_determinant_word(word: &str) -> bool {
    STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL
        .values()
        .any(|determinant| {
            determinant
                .split(|character: char| !character.is_alphanumeric())
                .any(|determinant_word| determinant_word == word)
        })
}

/// Parsed street of a normalized name, in the first source having it
fn parsed_street<'a>(
    normalized: &str,
    all_parsed_streets_by_data_source: &'a AllParsedStreetsByDataSource,
) -> Option<&'a ParsedStreet> {
    all_parsed_streets_by_data_source
        .values()
        .find_map(|source_data| source_data.get(normalized))
}

/// Number of streets having each word in their specific part (see `specific_words`)
fn specific_word_counts<'a>(
    normalizeds: &HashSet<String>,
    all_parsed_streets_by_data_source: &'a AllParsedStreetsByDataSource,
) -> HashMap<&'a str, usize> {
    let mut counts = HashMap::new();
    for normalized in normalizeds {
        let words = parsed_street(normalized, all_parsed_streets_by_data_source)
            .map(specific_words)
            .unwrap_or_default();
        for word in words {
            *counts.entry(word).or_default() += 1;
        }
    }
    counts
}

/// Calculate potential matches for a given street against a set of candidates
/// Returns a vector of (normalized_name, specific_similarity, global_similarity). A candidate sharing a
/// distinctive word (see `MAX_STREETS_WITH_DISTINCTIVE_WORD`) of its specific part with the street is
/// kept whatever its similarities, lowered by the other words of the longer name: e.g. "GENEVIEVE" and
/// "Chemin de la Pourvoirie Lac-Geneviève", or "RUISSEAU MARTIN" and "Chemin de Martin-la-Mer". The
/// candidates are sorted by decreasing number of shared distinctive words, then by decreasing specific
/// similarity.
pub fn calculate_potential_matches(
    target_normalized: &str,
    normalizeds_to_match_with: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Vec<(String, i16, i16)> {
    // Get the parsed street for the target
    let parsed_street1 = match parsed_street(target_normalized, all_parsed_streets_by_data_source) {
        Some(parsed) => parsed,
        None => return Vec::new(), // Return empty if target street not found
    };
    let word_counts =
        specific_word_counts(normalizeds_to_match_with, all_parsed_streets_by_data_source);
    let distinctive_words: HashSet<&str> = specific_words(parsed_street1)
        .into_iter()
        .filter(|word| word_counts.get(word).copied() <= Some(MAX_STREETS_WITH_DISTINCTIVE_WORD))
        .collect();

    let mut potential_matches = Vec::new();

    // Calculate similarities against all candidate streets
    for normalized2 in normalizeds_to_match_with.iter() {
        // Skip comparing the street with itself
        if normalized2 == target_normalized {
            continue;
        }

        // Get precomputed parsed street for candidate
        let parsed_street2 = match parsed_street(normalized2, all_parsed_streets_by_data_source) {
            Some(parsed) => parsed,
            None => continue, // Skip if candidate street not found
        };

        // Calculate similarities
        let (specific_similarity_percentage, global_similarity_percentage) =
            if parsed_street1.number.is_some() && parsed_street2.number.is_some() {
                // Both streets have numbers - check if they match based on number + generic
                if numbered_streets_match_number_and_generic(parsed_street1, parsed_street2) {
                    // Number, suffix, and generic match - calculate component-based similarity
                    let component_sim = calculate_numbered_street_component_similarity(
                        parsed_street1,
                        parsed_street2,
                    );
                    // Use component similarity for specific, and a weighted average with global for overall
                    let global_sim = calculate_global_similarity(parsed_street1, parsed_street2);
                    // For global similarity, give more weight to component match but still consider string similarity
                    let weighted_global =
                        ((component_sim as f64 * 0.7) + (global_sim as f64 * 0.3)).round() as i16;
                    (component_sim, weighted_global)
                } else {
                    // Numbers don't match or generics differ
                    let num_sim = calculate_number_similarity(parsed_street1, parsed_street2);
                    let global_sim = calculate_global_similarity(parsed_street1, parsed_street2);
                    (num_sim, global_sim)
                }
            } else {
                // At least one doesn't have a number - use standard similarity calculations
                let spec_sim = calculate_specific_similarity(parsed_street1, parsed_street2);
                let global_sim = calculate_global_similarity(parsed_street1, parsed_street2);
                (spec_sim, global_sim)
            };

        let shared_words = specific_words(parsed_street2)
            .intersection(&distinctive_words)
            .count();
        // Apply threshold filter
        if shared_words == 0
            && (specific_similarity_percentage < 25 || global_similarity_percentage < 25)
        {
            continue;
        }

        potential_matches.push((
            shared_words,
            normalized2.clone(),
            specific_similarity_percentage,
            global_similarity_percentage,
        ));
    }

    potential_matches.sort_by_key(|candidate| std::cmp::Reverse((candidate.0, candidate.2)));

    potential_matches
        .into_iter()
        .map(|(_, normalized, specific, global)| (normalized, specific, global))
        .collect()
}

/// Whether a street sorts before `start_letter` (option `--start-at` of the validators): the first
/// letter of its specific part, or of its normalized name when it has no specific part
///
/// * `specific_normalized` - Normalized specific part of the street
/// * `normalized` - Normalized name of the street
/// * `start_letter` - First letter of the streets to validate
pub fn starts_before(
    specific_normalized: Option<&str>,
    normalized: &str,
    start_letter: char,
) -> bool {
    let name = specific_normalized.unwrap_or(normalized);
    // A name without letter sorts at the end
    name.chars().next().unwrap_or('z') < start_letter
}

/// Check the `--start-at` option of the validators, a lowercase ASCII letter, and print it
///
/// * `start_at` - First letter of the streets to validate, if any
pub fn check_start_letter(start_at: Option<char>) -> anyhow::Result<()> {
    let Some(start_letter) = start_at else {
        return Ok(());
    };
    if !start_letter.is_ascii_lowercase() {
        anyhow::bail!(
            "The --start-at option requires a lowercase ASCII letter (a-z), got: '{}'",
            start_letter
        );
    }
    println!(
        "Starting validation at streets beginning with '{}'",
        start_letter.to_string().yellow()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::street_names::parse_street;
    use shared::types::parsed_street::ParsedStreet;
    use shared::types::CombinedStreet;
    use std::collections::HashMap;

    fn create_test_parsed_street(
        original: &str,
        normalized: &str,
        specific_normalized: Option<&str>,
        number: Option<i32>,
    ) -> ParsedStreet {
        ParsedStreet {
            municipality_code: 66023,
            original: original.to_string(),
            corrected: original.to_string(),
            normalized: normalized.to_string(),
            generic: Some("rue".to_string()),
            generic_normalized: Some("rue".to_string()),
            specific: specific_normalized.map(|s| s.to_string()),
            specific_normalized: specific_normalized.map(|s| s.to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            number,
            number_suffix: None,
        }
    }

    fn create_test_data_sources() -> AllParsedStreetsByDataSource {
        let mut data_sources = HashMap::new();

        let mut quebec_odonyms = HashMap::new();
        quebec_odonyms.insert(
            "rue saint jean".to_string(),
            create_test_parsed_street("Rue Saint-Jean", "rue saint jean", Some("saint jean"), None),
        );

        let mut property_registry = HashMap::new();
        property_registry.insert(
            "avenue maple".to_string(),
            create_test_parsed_street("Avenue Maple", "avenue maple", Some("maple"), None),
        );
        property_registry.insert(
            "rue saint jean".to_string(),
            create_test_parsed_street("Rue St-Jean", "rue saint jean", Some("saint jean"), None),
        );

        let mut osm = HashMap::new();
        osm.insert(
            "boulevard laurier".to_string(),
            create_test_parsed_street(
                "Boulevard Laurier",
                "boulevard laurier",
                Some("laurier"),
                None,
            ),
        );
        osm.insert(
            "rue saint jean".to_string(),
            create_test_parsed_street("Rue Saint-Jean", "rue saint jean", Some("saint jean"), None),
        );

        data_sources.insert("Quebec Odonyms".to_string(), quebec_odonyms);
        data_sources.insert("Property Registry".to_string(), property_registry);
        data_sources.insert("OpenStreetMap".to_string(), osm);

        data_sources
    }

    #[test]
    fn test_get_sources_for_normalized() {
        let data_sources = create_test_data_sources();

        // Street present in multiple sources
        let sources = get_sources_for_normalized("rue saint jean", &data_sources);
        assert_eq!(sources.len(), 3);
        assert!(sources.contains(&"Quebec Odonyms".to_string()));
        assert!(sources.contains(&"Property Registry".to_string()));
        assert!(sources.contains(&"OpenStreetMap".to_string()));

        // Street present in one source
        let sources = get_sources_for_normalized("avenue maple", &data_sources);
        assert_eq!(sources.len(), 1);
        assert!(sources.contains(&"Property Registry".to_string()));

        // Street not present
        let sources = get_sources_for_normalized("nonexistent street", &data_sources);
        assert_eq!(sources.len(), 0);
    }

    #[test]
    fn test_calculate_number_similarity() {
        let street1 =
            create_test_parsed_street("123 Rue Main", "123 rue main", Some("main"), Some(123));
        let street2 = create_test_parsed_street(
            "123 Avenue Main",
            "123 avenue main",
            Some("main"),
            Some(123),
        );
        let street3 =
            create_test_parsed_street("456 Rue Main", "456 rue main", Some("main"), Some(456));
        let street4 = create_test_parsed_street("Rue Main", "rue main", Some("main"), None);

        // Same numbers
        assert_eq!(calculate_number_similarity(&street1, &street2), 100);

        // Different numbers
        assert_eq!(calculate_number_similarity(&street1, &street3), 0);

        // One has no number
        assert_eq!(calculate_number_similarity(&street1, &street4), 0);

        // Both have no numbers
        assert_eq!(calculate_number_similarity(&street4, &street4), 0);
    }

    #[test]
    fn test_calculate_specific_similarity() {
        let street1 = create_test_parsed_street("Rue Main", "rue main", Some("main"), None);
        let street2 = create_test_parsed_street("Avenue Main", "avenue main", Some("main"), None);
        let street3 = create_test_parsed_street("Rue Pine", "rue pine", Some("pine"), None);
        let street4 = create_test_parsed_street("Rue", "rue", None, None);

        // Identical specific parts
        assert_eq!(calculate_specific_similarity(&street1, &street2), 100);

        // Different specific parts
        let similarity = calculate_specific_similarity(&street1, &street3);
        assert!(similarity < 100);
        assert!(similarity >= 0);

        // One has no specific part
        assert_eq!(calculate_specific_similarity(&street1, &street4), 0);
    }

    #[test]
    fn test_calculate_global_similarity() {
        let street1 = create_test_parsed_street("Rue Main", "rue main", Some("main"), None);
        let street2 = create_test_parsed_street("Avenue Main", "avenue main", Some("main"), None);
        let street3 = create_test_parsed_street("Rue Pine", "rue pine", Some("pine"), None);

        // Identical normalized names
        assert_eq!(calculate_global_similarity(&street1, &street1), 100);

        // Similar normalized names
        let similarity = calculate_global_similarity(&street1, &street2);
        assert!(similarity > 50);
        assert!(similarity < 100);

        // Different normalized names
        let similarity = calculate_global_similarity(&street1, &street3);
        assert!(similarity < 100);
        assert!(similarity >= 0);
    }

    #[test]
    fn test_get_osm_alt_names() {
        let mut osm_streets = HashMap::new();

        let osm_street_with_alts = OsmStreet {
            municipality_code: 66023,
            street_name: "boulevard laurier".to_string(),
            alt_names: vec!["Boul. Laurier".to_string(), "Laurier Blvd".to_string()],
            osm_ids: Some(vec!["123".to_string()]),
        };

        let osm_street_without_alts = OsmStreet {
            municipality_code: 66023,
            street_name: "rue main".to_string(),
            alt_names: vec![],
            osm_ids: Some(vec!["456".to_string()]),
        };

        osm_streets.insert("boulevard laurier".to_string(), osm_street_with_alts);
        osm_streets.insert("rue main".to_string(), osm_street_without_alts);

        // Street with alt names
        let alt_names = get_osm_alt_names("boulevard laurier", &osm_streets);
        assert_eq!(alt_names.len(), 2);
        assert!(alt_names.contains(&"Boul. Laurier".to_string()));
        assert!(alt_names.contains(&"Laurier Blvd".to_string()));

        // Street without alt names
        let alt_names = get_osm_alt_names("rue main", &osm_streets);
        assert_eq!(alt_names.len(), 0);

        // Nonexistent street
        let alt_names = get_osm_alt_names("nonexistent", &osm_streets);
        assert_eq!(alt_names.len(), 0);
    }

    #[test]
    fn test_find_original_name_with_priority() {
        let data_sources = create_test_data_sources();

        // Street present in Quebec Odonyms (highest priority)
        let original = find_original_name_with_priority("rue saint jean", &data_sources);
        assert_eq!(original, Some("Rue Saint-Jean".to_string()));

        // Street only in Property Registry (lower priority)
        let original = find_original_name_with_priority("avenue maple", &data_sources);
        assert_eq!(original, Some("Avenue Maple".to_string()));

        // Street only in OpenStreetMap
        let original = find_original_name_with_priority("boulevard laurier", &data_sources);
        assert_eq!(original, Some("Boulevard Laurier".to_string()));

        // Nonexistent street
        let original = find_original_name_with_priority("nonexistent", &data_sources);
        assert_eq!(original, None);
    }

    #[test]
    fn test_categorize_normalizeds() {
        let mut all_normalizeds = HashSet::new();
        all_normalizeds.insert("rue saint jean".to_string());
        all_normalizeds.insert("avenue maple".to_string());
        all_normalizeds.insert("boulevard laurier".to_string());
        all_normalizeds.insert("ignored street".to_string());

        let mut data_sources = create_test_data_sources();
        data_sources.insert(
            "RQRR".to_string(),
            HashMap::from([(
                "rue saint jean".to_string(),
                create_test_parsed_street(
                    "Rue Saint-Jean",
                    "rue saint jean",
                    Some("saint jean"),
                    None,
                ),
            )]),
        );

        // Create a test combined group with ignored street
        let mut combined_group = CombinedStreetGroup::new(66023);
        let ignored_street = CombinedStreet {
            id: None,
            uuid: None,
            municipality_code: Some(66023),
            borough_code: None,
            corrected: Some("ignored street".to_string()),
            normalized: "ignored street".to_string(),
            generic: None,
            generic_normalized: None,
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
            is_in_dgeq: false,
            is_in_rqa: false,
            rqrr_name: None,
            is_in_rqrr: false,
            note: None,
            is_ignored: true,
            ignored_reason: Some("ignored street".to_string()),
            is_errored: false,
            error_reason: None,
            is_missing_discriminator: false,
            language: None,
        };
        combined_group
            .combined_streets_by_normalized
            .insert("ignored street".to_string(), ignored_street);

        let NormalizedCategories {
            to_ignore: normalizeds_to_ignore,
            with_all_sources: normalizeds_with_all_sources,
            with_missing_sources: normalizeds_with_missing_sources,
            ..
        } = categorize_normalizeds(
            &all_normalizeds,
            &data_sources,
            &combined_group,
            false, // stop_at_all_streets = false
        );

        // Ignored street should be in the ignore set
        assert!(normalizeds_to_ignore.contains("ignored street"));

        // Streets present in all sources should be in all_sources
        assert!(normalizeds_with_all_sources.contains("rue saint jean"));

        // Streets missing from some sources should be in missing_sources
        assert!(normalizeds_with_missing_sources.contains("avenue maple"));
        assert!(normalizeds_with_missing_sources.contains("boulevard laurier"));

        // Test with stop_at_all_streets = true
        let NormalizedCategories {
            to_iterate: normalizeds_to_iterate_all,
            to_match_with: normalizeds_to_match_with_all,
            ..
        } = categorize_normalizeds(
            &all_normalizeds,
            &data_sources,
            &combined_group,
            true, // stop_at_all_streets = true
        );

        // With stop_at_all_streets = true, all streets should be included (even ignored ones)
        assert_eq!(normalizeds_to_iterate_all.len(), 4); // All streets including ignored
        assert_eq!(normalizeds_to_match_with_all.len(), 4); // All streets including ignored
    }

    #[test]
    fn test_calculate_potential_matches() {
        let data_sources = create_test_data_sources();

        let mut normalizeds_to_match_with = HashSet::new();
        normalizeds_to_match_with.insert("rue saint jean".to_string());
        normalizeds_to_match_with.insert("avenue maple".to_string());
        normalizeds_to_match_with.insert("boulevard laurier".to_string());

        // Test finding matches for a street with high similarity
        let matches = calculate_potential_matches(
            "rue saint jean",
            &normalizeds_to_match_with,
            &data_sources,
        );

        // Should not match with itself
        assert!(!matches.iter().any(|(name, _, _)| name == "rue saint jean"));

        // Should return matches sorted by similarity
        if !matches.is_empty() {
            for i in 1..matches.len() {
                assert!(matches[i - 1].1 >= matches[i].1); // Specific similarity should be descending
            }
        }

        // Test with nonexistent target street
        let matches = calculate_potential_matches(
            "nonexistent street",
            &normalizeds_to_match_with,
            &data_sources,
        );
        assert_eq!(matches.len(), 0);
    }

    #[test]
    fn test_calculate_potential_matches_sharing_a_distinctive_word() {
        const MUNICIPALITY: i32 = 98020;
        let cases = [
            // (street, candidates, expected matches)
            (
                "GENEVIEVE",
                vec![
                    "Chemin de la Pourvoirie Lac-Geneviève",
                    "Chemin Gérard-Lelièvre",
                    "Chemin du Lac-Simonne",
                ],
                vec![
                    ("chemin de la pourvoirie lac-genevieve", 38, 24),
                    ("chemin gerard-lelievre", 47, 32),
                ],
            ),
            (
                "RUISSEAU MARTIN",
                vec![
                    "Chemin de Martin-la-Mer",
                    "Chemin du Ruisseau-Corbet",
                    "Chemin de la Mer",
                ],
                vec![
                    ("chemin du ruisseau-corbet", 60, 36),
                    ("chemin de martin-la-mer", 20, 30),
                ],
            ),
            // "riviere" is in the specific part of too many streets to propose them all
            (
                "RIVIERE BELL",
                vec![
                    "Chemin de la Rivière-Bell Est",
                    "Chemin de la Rivière-aux-Canards",
                    "Chemin de la Rivière-Dauphinée",
                    "Chemin de la Rivière-Observation",
                    "Chemin de la Rivière-de-l'Ours",
                    "Chemin de la Rivière-du-Brick",
                ],
                vec![
                    ("chemin de la riviere-bell est", 92, 38),
                    ("chemin de la riviere-de-l'ours", 53, 30),
                    ("chemin de la riviere-du-brick", 50, 28),
                    ("chemin de la riviere-observation", 47, 28),
                ],
            ),
        ];
        for (street, candidates, expected) in cases {
            let parsed: HashMap<String, ParsedStreet> = candidates
                .iter()
                .chain([&street])
                .map(|name| {
                    let parsed = parse_street(name, MUNICIPALITY).unwrap();
                    (parsed.normalized.clone(), parsed)
                })
                .collect();
            let target = parse_street(street, MUNICIPALITY).unwrap().normalized;
            let to_match_with = parsed.keys().cloned().collect();
            let data_sources = HashMap::from([("OpenStreetMap".to_string(), parsed)]);

            let matches = calculate_potential_matches(&target, &to_match_with, &data_sources);

            let expected: Vec<(String, i16, i16)> = expected
                .into_iter()
                .map(|(normalized, specific, global)| (normalized.to_string(), specific, global))
                .collect();
            assert_eq!(matches, expected, "{street}");
        }
    }

    #[test]
    fn test_categorize_normalizeds_requires_rqrr_pr_and_osm() {
        let street = || {
            create_test_parsed_street("Rue Saint-Jean", "rue saint jean", Some("saint jean"), None)
        };
        for (sources, is_perfect_match) in [
            (vec!["RQRR", "Property Registry", "OpenStreetMap"], true),
            (
                vec![
                    "RQRR",
                    "Property Registry",
                    "OpenStreetMap",
                    "Quebec Odonyms",
                ],
                true,
            ),
            (vec!["RQRR", "Property Registry"], false),
            (
                vec![
                    "Property Registry",
                    "OpenStreetMap",
                    "Quebec Odonyms",
                    "RQA",
                ],
                false,
            ),
        ] {
            let data_sources: AllParsedStreetsByDataSource = sources
                .iter()
                .map(|source| {
                    (
                        source.to_string(),
                        HashMap::from([("rue saint jean".to_string(), street())]),
                    )
                })
                .collect();
            let NormalizedCategories {
                with_all_sources,
                with_missing_sources,
                ..
            } = categorize_normalizeds(
                &HashSet::from(["rue saint jean".to_string()]),
                &data_sources,
                &CombinedStreetGroup::new(66023),
                false,
            );
            assert_eq!(
                with_all_sources.contains("rue saint jean"),
                is_perfect_match,
                "{sources:?}"
            );
            assert_eq!(
                with_missing_sources.contains("rue saint jean"),
                !is_perfect_match,
                "{sources:?}"
            );
        }
    }

    #[test]
    fn test_starts_before() {
        // (specific part, normalized name, start letter, expected)
        let cases = [
            (Some("alfred"), "rue alfred", 'b', true),
            (Some("bernard"), "rue bernard", 'b', false),
            (None, "chemin", 'd', true),
            (None, "rue", 'd', false),
            // No letter: sorted at the end
            (None, "", 'y', false),
        ];
        for (specific, normalized, start_letter, expected) in cases {
            assert_eq!(
                starts_before(specific, normalized, start_letter),
                expected,
                "{specific:?} {normalized} {start_letter}"
            );
        }
    }

    #[test]
    fn test_check_start_letter() {
        let cases = [
            (None, true),
            (Some('a'), true),
            (Some('A'), false),
            (Some('é'), false),
        ];
        for (start_at, expected) in cases {
            assert_eq!(
                check_start_letter(start_at).is_ok(),
                expected,
                "{start_at:?}"
            );
        }
    }

    #[test]
    fn test_find_parsed_street() {
        let mut data_sources = create_test_data_sources();
        data_sources.insert(
            "RQRR".to_string(),
            HashMap::from([(
                "chemin du lac".to_string(),
                create_test_parsed_street("Chemin du Lac", "chemin du lac", Some("lac"), None),
            )]),
        );
        // (normalized name, expected original name): the priority source first, else any source
        let cases = [
            ("rue saint jean", Some("Rue Saint-Jean")),
            ("avenue maple", Some("Avenue Maple")),
            ("chemin du lac", Some("Chemin du Lac")),
            ("nonexistent", None),
        ];
        for (normalized, expected) in cases {
            let original =
                find_parsed_street(normalized, &data_sources).map(|p| p.original.as_str());
            assert_eq!(original, expected, "{normalized}");
        }
    }

    #[test]
    fn test_in_required_sources() {
        // (sources, is_place, expected)
        let cases: [(&[&str], bool, bool); 6] = [
            (
                &["RQRR", "Property Registry", "OpenStreetMap", "RQA"],
                false,
                true,
            ),
            (&["RQRR", "Property Registry"], false, false),
            (&[], false, false),
            // A place needs no property registry name
            (&["RQRR", "OpenStreetMap"], true, true),
            (&["RQRR", "Property Registry", "OpenStreetMap"], true, true),
            (&["RQRR", "Property Registry"], true, false),
        ];
        for (sources, is_place, expected) in cases {
            let sources: Vec<String> = sources.iter().map(|s| s.to_string()).collect();
            assert_eq!(
                in_required_sources(&sources, is_place),
                expected,
                "{sources:?} {is_place}"
            );
        }
    }
}
