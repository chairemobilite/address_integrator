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

/// Find the original street name with proper priority order for display
/// Priority order: QO (Quebec Odonyms), AQ (AQ Geo Routes), OSM (OpenStreetMap),
/// ODA (Statistics Canada ODA), DGEQ, PR (Property Registry)
pub fn find_original_name_with_priority(
    normalized_street: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Option<String> {
    // Define priority order of data sources
    let priority_sources = [
        "Quebec Odonyms",
        "AQ Geo Routes",
        "OpenStreetMap",
        "Statistics Canada ODA",
        "DGEQ",
        "Property Registry",
    ];

    // Check each source in priority order
    for source_name in &priority_sources {
        if let Some(parsed_streets) = all_parsed_streets_by_data_source.get(*source_name) {
            if let Some(parsed_street) = parsed_streets.get(normalized_street) {
                return Some(parsed_street.original.clone());
            }
        }
    }

    None
}

/// Get the streets to validate (iterate over)
/// If stop_at_all_streets is true, we show all streets including those with existing validations
/// If stop_at_all_streets is false, we show only streets missing from at least one source, exclude ignored ones,
/// and exclude streets that already have validation actions
/// exclude_empty_sources: if true, empty data sources are excluded from the "all sources" check
pub fn categorize_normalizeds(
    all_normalizeds: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    existing_combined_group: &CombinedStreetGroup,
    stop_at_all_streets: bool,
    exclude_empty_sources: bool,
) -> (
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
) {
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

        if existing_combined_group.is_ignored(&normalized) {
            is_ignored = true;
            normalizeds_to_ignore.insert(normalized.clone());
        }

        if existing_combined_group.is_errored(&normalized) {
            is_errored = true;
            normalizeds_to_ignore.insert(normalized.clone()); // Treat errored as ignored for iteration
        }

        if existing_combined_group.has_missing_discriminator(&normalized) {
            has_missing_discriminator = true;
            normalizeds_to_ignore.insert(normalized.clone()); // Treat missing discriminator as ignored for iteration
        }

        if existing_combined_group.has_combined(&normalized) {
            has_combined_data = true;
            normalizeds_with_existing_combined.insert(normalized.clone());
        }

        let sources_count =
            get_sources_for_normalized(normalized, all_parsed_streets_by_data_source).len();

        // Calculate effective total sources based on exclude_empty_sources flag
        let total_sources = if exclude_empty_sources {
            // Only count non-empty data sources
            all_parsed_streets_by_data_source
                .iter()
                .filter(|(_, streets)| !streets.is_empty())
                .count()
        } else {
            all_parsed_streets_by_data_source.len()
        };

        if !is_ignored
            && !is_errored
            && !has_missing_discriminator
            && sources_count == total_sources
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
    (
        normalizeds_to_ignore,
        normalizeds_to_iterate,
        normalizeds_to_match_with,
        normalizeds_with_all_sources,
        normalizeds_with_missing_sources,
        normalizeds_with_existing_combined,
    )
}

/// Calculate potential matches for a given street against a set of candidates
/// Returns a sorted vector of (normalized_name, specific_similarity, global_similarity)
pub fn calculate_potential_matches(
    target_normalized: &str,
    normalizeds_to_match_with: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Vec<(String, i16, i16)> {
    // Get the parsed street for the target
    let parsed_street1 = match all_parsed_streets_by_data_source
        .values()
        .find_map(|source_data| source_data.get(target_normalized))
    {
        Some(parsed) => parsed,
        None => return Vec::new(), // Return empty if target street not found
    };

    let mut potential_matches = Vec::new();

    // Calculate similarities against all candidate streets
    for normalized2 in normalizeds_to_match_with.iter() {
        // Skip comparing the street with itself
        if normalized2 == target_normalized {
            continue;
        }

        // Get precomputed parsed street for candidate
        let parsed_street2 = match all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| source_data.get(normalized2))
        {
            Some(parsed) => parsed,
            None => continue, // Skip if candidate street not found
        };

        // Calculate similarities
        let specific_similarity_percentage =
            if parsed_street1.number.is_some() && parsed_street2.number.is_some() {
                calculate_number_similarity(&parsed_street1, &parsed_street2)
            } else {
                calculate_specific_similarity(&parsed_street1, &parsed_street2)
            };

        let global_similarity_percentage =
            calculate_global_similarity(parsed_street1, parsed_street2);

        // Apply threshold filter
        if specific_similarity_percentage < 25 || global_similarity_percentage < 25 {
            continue;
        }

        potential_matches.push((
            normalized2.clone(),
            specific_similarity_percentage,
            global_similarity_percentage,
        ));
    }

    // Sort matches by decreasing specific similarity
    potential_matches.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    potential_matches
}
