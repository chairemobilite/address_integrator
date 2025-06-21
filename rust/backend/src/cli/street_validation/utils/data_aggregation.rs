use std::collections::HashSet;

use crate::cli::street_validation::models::AllParsedStreetNamesByDataSource;

pub fn get_sorted_streets_in_all_sources_and_with_missing_sources(
    all_normalized_street_names: &HashSet<String>,
    all_parsed_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
) -> (Vec<String>, Vec<String>) {
    let mut normalized_street_names_in_all_sources = Vec::new();
    let mut normalized_street_names_missing_sources = Vec::new();

    for normalized_street_name in all_normalized_street_names {
        let mut present_in_all = true;
        for (data_source_name, _) in all_parsed_street_names_by_data_source {
            if !all_parsed_street_names_by_data_source
                .get(data_source_name)
                .unwrap()
                .contains_key(normalized_street_name)
            {
                present_in_all = false;
                break;
            }
        }

        if present_in_all {
            normalized_street_names_in_all_sources.push(normalized_street_name.clone());
        } else {
            normalized_street_names_missing_sources.push(normalized_street_name.clone());
        }
    }

    // Sort the lists alphabetically
    normalized_street_names_in_all_sources.sort();
    normalized_street_names_missing_sources.sort();

    (
        normalized_street_names_in_all_sources,
        normalized_street_names_missing_sources,
    )
}
