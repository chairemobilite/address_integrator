use std::collections::{HashMap, HashSet};

use crate::cli::street_validation::helpers::find_original_name_with_priority;
use crate::cli::street_validation::models::AllParsedStreetsByDataSource;
use crate::utils::street_names::normalize_street_name;
use shared::types::parsed_street::ParsedStreet;

/// Result of a street search containing the street information
#[derive(Debug, Clone)]
pub struct StreetSearchResult {
    pub normalized: String,
    pub original_name: String,
    pub sources: Vec<String>,
    pub parsed_street: ParsedStreet,
}

/// Streets whose original name in any source (case-insensitive) or normalized name (without accents)
/// contains `search_term`, one per normalized name with the sources having it, named by the source of
/// highest priority. The normalized names starting with `search_term` come first, then by name.
///
/// * `search_term` - Part of the street name
/// * `all_parsed_streets_by_data_source` - Parsed streets of each source, by normalized name
/// * `allowed` - Normalized names to search, `None` for all the streets
/// * `limit` - Maximum number of streets returned
pub fn search_streets_by_name(
    search_term: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    allowed: Option<&HashSet<String>>,
    limit: usize,
) -> Vec<StreetSearchResult> {
    let search_lower = search_term.to_lowercase();
    let search_normalized = normalize_street_name(search_term, true);
    let mut by_normalized: HashMap<String, StreetSearchResult> = HashMap::new();

    for (source_name, streets) in all_parsed_streets_by_data_source {
        for (normalized, parsed_street) in streets {
            if allowed.is_some_and(|allowed| !allowed.contains(normalized))
                || !(normalized.contains(&search_normalized)
                    || parsed_street
                        .original
                        .to_lowercase()
                        .contains(&search_lower))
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
    results.sort_by_cached_key(|result| {
        (
            !result.normalized.starts_with(&search_normalized),
            result.original_name.clone(),
        )
    });
    results.truncate(limit);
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
        pr_streets.insert(
            "cote genevieve".to_string(),
            create_test_parsed_street("COTE GENEVIEVE"),
        );
        pr_streets.insert(
            "12e rang".to_string(),
            create_test_parsed_street("12e Rang"),
        );
        let mut osm_streets = HashMap::new();
        osm_streets.insert("ruetest".to_string(), create_test_parsed_street("Rue Test"));
        osm_streets.insert(
            "place helene".to_string(),
            create_test_parsed_street("Place Hélène"),
        );
        osm_streets.insert("2e rang".to_string(), create_test_parsed_street("2e Rang"));
        let all_parsed_streets = HashMap::from([
            ("Property Registry".to_string(), pr_streets),
            ("OpenStreetMap".to_string(), osm_streets),
        ]);
        let only_rue: HashSet<String> = HashSet::from(["ruetest".to_string()]);

        const LIMIT: usize = 2;
        // (search term, allowed, expected names with their number of sources)
        type Case<'a> = (&'a str, Option<&'a HashSet<String>>, Vec<(&'a str, usize)>);
        let cases: [Case; 9] = [
            ("test", None, vec![("Avenue Test", 1), ("Rue Test", 2)]),
            ("TEST", Some(&only_rue), vec![("Rue Test", 2)]),
            ("avenue", Some(&only_rue), vec![]),
            ("chemin", None, vec![]),
            ("Geneviève", None, vec![("COTE GENEVIEVE", 1)]),
            ("helene", None, vec![("Place Hélène", 1)]),
            ("Hélène ", None, vec![("Place Hélène", 1)]),
            // The names starting with the search term first
            ("2e rang", None, vec![("2e Rang", 1), ("12e Rang", 1)]),
            // More streets than the limit
            ("e", None, vec![("12e Rang", 1), ("2e Rang", 1)]),
        ];
        for (search_term, allowed, expected) in cases {
            let found: Vec<(String, usize)> =
                search_streets_by_name(search_term, &all_parsed_streets, allowed, LIMIT)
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
