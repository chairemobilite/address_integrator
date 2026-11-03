use std::collections::HashSet;

use crate::cli::street_validation::models::AllParsedStreetsByDataSource;

pub fn get_sorted_streets_in_all_sources_and_with_missing_sources(
    all_normalizeds: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> (Vec<String>, Vec<String>) {
    let mut normalizeds_in_all_sources = Vec::new();
    let mut normalizeds_missing_sources = Vec::new();

    for normalized in all_normalizeds {
        let mut present_in_all = true;
        for data_source_name in all_parsed_streets_by_data_source.keys() {
            if !all_parsed_streets_by_data_source
                .get(data_source_name)
                .unwrap()
                .contains_key(normalized)
            {
                present_in_all = false;
                break;
            }
        }

        if present_in_all {
            normalizeds_in_all_sources.push(normalized.clone());
        } else {
            normalizeds_missing_sources.push(normalized.clone());
        }
    }

    // Sort the lists alphabetically
    normalizeds_in_all_sources.sort();
    normalizeds_missing_sources.sort();

    (normalizeds_in_all_sources, normalizeds_missing_sources)
}
