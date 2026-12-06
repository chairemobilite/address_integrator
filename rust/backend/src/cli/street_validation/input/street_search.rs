use std::collections::{HashMap, HashSet};

use crate::cli::street_validation::helpers::find_original_name_with_priority;
use crate::cli::street_validation::models::AllParsedStreetsByDataSource;
use shared::types::parsed_street::ParsedStreet;

/// Result of a street search containing the street information
#[derive(Debug, Clone)]
pub struct StreetSearchResult {
    pub normalized: String,
    pub original_name: String,
    pub sources: Vec<String>,
    pub parsed_street: ParsedStreet,
}

/// Streets whose original name in any source contains `search_term` (case-insensitive), one per
/// normalized name with the sources having it, named by the source of highest priority and sorted by
/// name
///
/// * `search_term` - Part of the street name
/// * `all_parsed_streets_by_data_source` - Parsed streets of each source, by normalized name
/// * `allowed` - Normalized names to search, `None` for all the streets
pub fn search_streets_by_name(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    allowed: Option<&HashSet<String>>,
) -> Vec<StreetSearchResult> {
    let search_lower = search_term.to_lowercase();
    let mut by_normalized: HashMap<String, StreetSearchResult> = HashMap::new();

    for (source_name, streets) in all_parsed_streets_by_data_source {
        for (normalized, parsed_street) in streets {
            if allowed.is_some_and(|allowed| !allowed.contains(normalized))
                || !parsed_street
                    .original
                    .to_lowercase()
                    .contains(&search_lower)
            {
                continue;
            }
            let result =
                by_normalized
                    .entry(normalized.clone())
                    .or_insert_with(|| StreetSearchResult {
                        normalized: normalized.clone(),
                        original_name: parsed_street.original.clone(),
                        sources: Vec::new(),
                        parsed_street: parsed_street.clone(),
                    });
            if !result.sources.contains(source_name) {
                result.sources.push(source_name.clone());
            }
        }
    }

    let mut results: Vec<StreetSearchResult> = by_normalized
        .into_values()
        .map(|mut result| {
            if let Some(name) = find_original_name_with_priority(
                &result.normalized,
                all_parsed_streets_by_data_source,
            ) {
                result.original_name = name;
            }
            result
        })
        .collect();
    results.sort_by(|a, b| a.original_name.cmp(&b.original_name));
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::types::parsed_street::ParsedStreet;
    use std::collections::HashMap;

    fn create_test_parsed_street(original: &str) -> ParsedStreet {
        ParsedStreet {
            municipality_code: 123,
            original: original.to_string(),
            corrected: original.to_string(),
            normalized: original.to_lowercase().replace(" ", ""),
            generic: Some("rue".to_string()),
            generic_normalized: Some("rue".to_string()),
            specific: Some("test".to_string()),
            specific_normalized: Some("test".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            number: None,
            number_suffix: None,
        }
    }

    #[test]
    fn test_search_streets_by_name() {
        let mut pr_streets = HashMap::new();
        pr_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));
        pr_streets.insert(
            "avtest".to_string(),
            create_test_parsed_street("Avenue Test"),
        );
        let mut osm_streets = HashMap::new();
        osm_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));
        let all_parsed_streets = HashMap::from([
            ("Property Registry".to_string(), pr_streets),
            ("OpenStreetMap".to_string(), osm_streets),
        ]);
        let only_rue: HashSet<String> = HashSet::from(["ruetest".to_string()]);

        // (search term, allowed, expected names with their number of sources)
        type Case<'a> = (&'a str, Option<&'a HashSet<String>>, Vec<(&'a str, usize)>);
        let cases: [Case; 4] = [
            ("test", None, vec![("Avenue Test", 1), ("Rue Test", 2)]),
            ("TEST", Some(&only_rue), vec![("Rue Test", 2)]),
            ("avenue", Some(&only_rue), vec![]),
            ("chemin", None, vec![]),
        ];
        for (search_term, allowed, expected) in cases {
            let found: Vec<(String, usize)> =
                search_streets_by_name(search_term, &all_parsed_streets, allowed)
                    .into_iter()
                    .map(|r| (r.original_name, r.sources.len()))
                    .collect();
            let expected: Vec<(String, usize)> = expected
                .into_iter()
                .map(|(n, c)| (n.to_string(), c))
                .collect();
            assert_eq!(found, expected, "{search_term} {allowed:?}");
        }
    }
}
