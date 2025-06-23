use std::collections::{HashMap, HashSet};
use strsim;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::AllParsedStreetsByDataSource;
use crate::db::openstreetmap::queries::OsmStreet;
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
        (Some(num1), Some(num2)) => {
            if num1 == num2 {
                100
            } else {
                0
            }
        }
        _ => 0,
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

/// Get the streets to validate (iterate over)
/// If stop_at_all_streets is true, we show all streets including those with existing validations
/// If stop_at_all_streets is false, we show only streets missing from at least one source, exclude ignored ones,
/// and exclude streets that already have validation actions
pub fn categorize_normalizeds(
    all_normalizeds: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    existing_combined_street_data: &CombinedStreetGroup,
    stop_at_all_streets: bool,
) -> (
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
) {
    // All ignored
    let mut normalizeds_of_ignored_streets = HashSet::new();
    // All except ignored, already combined, or 100% coverage  (all sources)
    // or all, including ignored, if stop_at_all_streets is true
    let mut normalizeds_of_streets_to_iterate = HashSet::new();
    // All except ignored
    let mut normalizeds_of_streets_to_match_with = HashSet::new();
    // All associated with all sources
    let mut normalizeds_of_streets_with_all_sources = HashSet::new();
    // All missing from at least one source
    let mut normalizeds_of_streets_with_missing_sources = HashSet::new();
    // All already combined
    let mut normalizeds_of_streets_with_existing_combined = HashSet::new();

    for normalized in all_normalizeds {
        let mut has_combined_data = false;
        let mut is_ignored = false;
        let mut has_all_sources = false;

        if existing_combined_street_data.is_ignored(&normalized) {
            is_ignored = true;
            normalizeds_of_ignored_streets.insert(normalized.clone());
        }

        if existing_combined_street_data.has_combined(&normalized)
            || existing_combined_street_data.has_validation_actions(&normalized)
        {
            has_combined_data = true;
            normalizeds_of_streets_with_existing_combined.insert(normalized.clone());
        }

        if !is_ignored
            && get_sources_for_normalized(normalized, all_parsed_streets_by_data_source).len()
                == all_parsed_streets_by_data_source.len()
        {
            has_all_sources = true;
            normalizeds_of_streets_with_all_sources.insert(normalized.clone());
        } else if !is_ignored {
            normalizeds_of_streets_with_missing_sources.insert(normalized.clone());
        }

        if stop_at_all_streets {
            normalizeds_of_streets_to_iterate.insert(normalized.clone());
            normalizeds_of_streets_to_match_with.insert(normalized.clone());
        } else {
            if !is_ignored && !has_combined_data && !has_all_sources {
                normalizeds_of_streets_to_iterate.insert(normalized.clone());
            }
            if !is_ignored {
                normalizeds_of_streets_to_match_with.insert(normalized.clone());
            }
        }
    }
    (
        normalizeds_of_ignored_streets,
        normalizeds_of_streets_to_iterate,
        normalizeds_of_streets_to_match_with,
        normalizeds_of_streets_with_all_sources,
        normalizeds_of_streets_with_missing_sources,
        normalizeds_of_streets_with_existing_combined,
    )
}
