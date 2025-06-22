use std::collections::HashMap;
use strsim;

use crate::cli::street_validation::models::AllParsedStreetNamesByDataSource;
use crate::db::openstreetmap::queries::OsmStreetName;
use shared::types::combined_streets::ParsedStreetName;

/// Helper function to get the list of data sources for a given normalized street name
pub fn get_sources_for_normalized_street_name(
    normalized_street_name: &str,
    all_parsed_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
) -> Vec<String> {
    all_parsed_street_names_by_data_source
        .iter()
        .filter_map(|(source_name, street_data)| {
            if street_data.contains_key(normalized_street_name) {
                Some(source_name.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Calculate number similarity percentage between two parsed street names
/// Returns 100.0 if numbers match exactly, 0.0 if they don't match, or 0.0 if either doesn't have a number
pub fn calculate_number_similarity(street1: &ParsedStreetName, street2: &ParsedStreetName) -> i16 {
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
pub fn calculate_specific_similarity(
    street1: &ParsedStreetName,
    street2: &ParsedStreetName,
) -> i16 {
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
pub fn calculate_global_similarity(street1: &ParsedStreetName, street2: &ParsedStreetName) -> i16 {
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
    normalized_street_name: &str,
    all_osm_streets: &HashMap<String, OsmStreetName>,
) -> Vec<String> {
    if let Some(osm_street) = all_osm_streets.get(normalized_street_name) {
        osm_street.alt_names.clone()
    } else {
        Vec::new()
    }
}
