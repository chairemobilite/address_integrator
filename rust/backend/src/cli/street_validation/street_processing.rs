use anyhow::{Context, Result};
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::service::ValidationData;
use crate::db::rqrr::split_streets::get_split_street_keys;
use crate::utils::street_names::parse_street;

/// Normalized names of the RQRR streets with a discriminator whose name without discriminator is in
/// a source: the street may have been split in several streets, or merged with another one. An OSM
/// street without discriminator only counts near the RQRR street, for the keys in `near_osm_base_keys`
/// (see `get_keys_with_near_osm_base`): elsewhere, it is another street, e.g. a usual name kept.
/// Odonymie Québec does not count: it is not a required source, and a name missing its discriminator there
/// is at most to report to it, which does not hold the street back.
pub fn discriminator_ambiguous_keys(
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    near_osm_base_keys: &HashSet<String>,
) -> HashSet<String> {
    let Some(rqrr) = all_parsed_streets_by_data_source.get("RQRR") else {
        return HashSet::new();
    };
    rqrr.values()
        .filter(|street| {
            street
                .discriminator_normalized
                .as_ref()
                .and_then(|d| street.normalized.strip_suffix(&format!(" ({d})")))
                .is_some_and(|base| {
                    all_parsed_streets_by_data_source
                        .iter()
                        .filter(|(source, _)| match source.as_str() {
                            "Quebec Odonyms" => false,
                            "OpenStreetMap" => near_osm_base_keys.contains(&street.normalized),
                            _ => true,
                        })
                        .any(|(_, streets)| streets.contains_key(base))
                })
        })
        .map(|street| street.normalized.clone())
        .collect()
}

/// Normalized names of the streets of any source with parentheses that are not a known discriminator of the
/// municipality (see `get_discriminated_names`), e.g. `Canton Cloridorme (Non-divisée)`, an abbreviated
/// discriminator, `Rue Beaudoin (P.-a.-T.)`, or a route number, `Laurentides (A-15)`: their name is to correct
/// before they are combined
/// * `discriminated_names` - Street names of the municipality with a known discriminator
pub fn get_invalid_parentheses_keys(
    municipality_code: i32,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    discriminated_names: &[String],
) -> HashSet<String> {
    let discriminated_keys: HashSet<String> = discriminated_names
        .iter()
        .filter_map(|name| parse_street(name, municipality_code).ok())
        .map(|street| street.normalized)
        .collect();
    all_parsed_streets_by_data_source
        .values()
        .flat_map(|streets| streets.keys())
        .filter(|normalized| {
            normalized.contains(['(', ')']) && !discriminated_keys.contains(*normalized)
        })
        .cloned()
        .collect()
}

/// Normalized names of the streets to check by the user before being combined: RQRR streets in
/// several parts (see `get_split_street_keys`) or with an ambiguous discriminator (see
/// `discriminator_ambiguous_keys`)
/// * `near_osm_base_keys` - See `get_keys_with_near_osm_base`
pub async fn get_keys_to_check(
    municipality_code: i32,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    near_osm_base_keys: &HashSet<String>,
) -> Result<HashSet<String>> {
    let mut keys = get_split_street_keys(municipality_code).await?;
    keys.extend(discriminator_ambiguous_keys(
        all_parsed_streets_by_data_source,
        near_osm_base_keys,
    ));
    Ok(keys)
}

/// Save the streets present in all the required sources (perfect matches), except the `excluded_keys`:
/// streets with a RQRR road segment or an OSM street differing from the other source (see
/// `get_osm_mismatched_keys`), until corrected or ignored, and streets to check (see `get_keys_to_check`)
/// Returns the number of streets added, or the error of the first street that cannot be saved
pub async fn process_perfect_matches(
    normalizeds_with_all_sources: &HashSet<String>,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
    excluded_keys: &HashSet<String>,
) -> Result<usize> {
    println!("\n{}", "Processing perfect matches...".bold().green());
    println!(
        "   Found {} streets present in RQRR, Property Registry and OpenStreetMap",
        normalizeds_with_all_sources.len()
    );

    let mut sorted_normalizeds_with_all_sources: Vec<String> =
        normalizeds_with_all_sources.iter().cloned().collect();
    sorted_normalizeds_with_all_sources.sort();

    let mut new_streets_added = 0;
    let mut existing_streets_skipped = 0;
    let mut needs_correction_skipped = 0;

    // Process each perfect match
    for (idx, normalized) in sorted_normalizeds_with_all_sources.iter().enumerate() {
        if excluded_keys.contains(normalized) {
            println!(
                "   [{}/{}] {} Skipping street differing between RQRR and OSM or to check: {}",
                idx + 1,
                normalizeds_with_all_sources.len(),
                "⚠️".yellow(),
                normalized.yellow()
            );
        } else if existing_data.has_combined(normalized) {
            existing_streets_skipped += 1;
            println!(
                "   [{}/{}] Street already exists: {}",
                idx + 1,
                normalizeds_with_all_sources.len(),
                normalized
            );
        } else {
            // Find the original street name from sources
            // This will get the original name from first data source having this street
            // except for Property Registry, which have uppercase street names,
            // and RQA, which have lowercase street names.
            match find_original_name(normalized, all_parsed_streets_by_data_source) {
                Ok(original_street) => {
                    // Process streets with proper names
                    println!(
                        "   [{}/{}] {} Processing perfect match: {}",
                        idx + 1,
                        normalizeds_with_all_sources.len(),
                        "✓".green(),
                        original_street.green()
                    );

                    let data = ValidationData {
                        municipality_code,
                        existing_data,
                        all_streets_by_data_source,
                        all_parsed_streets_by_data_source,
                    };
                    data.perfect_match(normalized, &original_street)
                        .await
                        .with_context(|| format!("Saving perfect match {original_street}"))?;
                    new_streets_added += 1;
                }
                Err(error_message) => {
                    needs_correction_skipped += 1;
                    println!(
                        "   [{}/{}] {} Skipping street: {} ({})",
                        idx + 1,
                        normalizeds_with_all_sources.len(),
                        "⚠️".yellow(),
                        normalized.yellow(),
                        error_message.dimmed()
                    );
                }
            }
        }
    }

    println!(
        "   {} Perfect matches processed: {} new streets added, {} existing streets skipped",
        "✓".green(),
        new_streets_added,
        existing_streets_skipped
    );

    if needs_correction_skipped > 0 {
        println!(
            "   {} Warning: {} streets need capitalization correction and were skipped",
            "⚠️".yellow(),
            needs_correction_skipped
        );
    }

    Ok(new_streets_added)
}

/// Street names of a normalized name in each source
pub type SourceNames = (
    Option<String>, // property_registry_street
    Option<String>, // openstreetmap_street
    Option<String>, // rqa_street
    Option<String>, // stat_can_oda_street
    Option<String>, // qo_name
    Option<i32>,    // dgeq_odonym_no_sequence
);

/// Collect all source-specific street names for a given normalized street name
pub fn collect_source_names(
    normalized: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
) -> SourceNames {
    let mut pr_name = None;
    let mut osm_name = None;
    let mut rqa_name = None;
    let mut stat_can_name = None;
    let mut qo_name = None;
    let mut dgeq_no = None;

    // Collect Property Registry name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("Property Registry") {
        if let Some(parsed_street) = data_source.get(normalized) {
            pr_name = Some(parsed_street.original.clone());
        }
    }

    // Collect OpenStreetMap name and alt_names
    if let Some(data_source) = all_parsed_streets_by_data_source.get("OpenStreetMap") {
        if let Some(parsed_street) = data_source.get(normalized) {
            osm_name = Some(parsed_street.original.clone());
        }
    }

    // Collect RQA name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("RQA") {
        if let Some(parsed_street) = data_source.get(normalized) {
            rqa_name = Some(parsed_street.original.clone());
        }
    }

    // Collect Statistics Canada ODA name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("Statistics Canada ODA") {
        if let Some(parsed_street) = data_source.get(normalized) {
            stat_can_name = Some(parsed_street.original.clone());
        }
    }

    // Collect Quebec Odonym name
    if let Some(data_source) = all_parsed_streets_by_data_source.get("Quebec Odonyms") {
        if let Some(parsed_street) = data_source.get(normalized) {
            qo_name = Some(parsed_street.original.clone());
        }
    }

    // Collect DGEQ name and sequence number
    if let Some(data_source_street) = all_streets_by_data_source.dgeq.get(normalized) {
        dgeq_no = Some(data_source_street.dgeq_odonym_no_sequence);
    }

    // Add all variant names to alt_names if they're different from each other
    let mut all_names = Vec::new();
    if let Some(name) = &pr_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &osm_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &rqa_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &stat_can_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &qo_name {
        all_names.push(name.clone());
    }

    (pr_name, osm_name, rqa_name, stat_can_name, qo_name, dgeq_no)
}

/// Find the original street name with proper capitalization and accents
/// Uses priority order: QO (Quebec Odonyms), RQA, OSM (OpenStreetMap),
/// ODA (Statistics Canada ODA), DGEQ, PR (Property Registry)
pub fn find_original_name(
    normalized_street: &str,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Result<String, String> {
    use crate::cli::street_validation::helpers::find_original_name_with_priority;

    match find_original_name_with_priority(normalized_street, all_parsed_streets_by_data_source) {
        Some(name) => Ok(name),
        None => Err(format!(
            "No proper name found for street: {}",
            normalized_street
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::types::parsed_street::ParsedStreet;
    use std::collections::HashMap;

    #[test]
    fn test_get_invalid_parentheses_keys() {
        let code = 65005;
        let parsed = |names: &[&str]| -> HashMap<String, ParsedStreet> {
            let streets = names.iter().map(|name| parse_street(name, code).unwrap());
            streets
                .map(|street| (street.normalized.clone(), street))
                .collect()
        };
        let all_parsed: AllParsedStreetsByDataSource = HashMap::from([
            (
                "RQRR".to_string(),
                parsed(&[
                    "Rue Principale",
                    "Boulevard Dagenais (Fabreville) Ouest",
                    "Canton Cloridorme (Non-divisée)",
                ]),
            ),
            (
                "Quebec Odonyms".to_string(),
                parsed(&["Rue Beaudoin (P.-a.-T.)"]),
            ),
            (
                "Property Registry".to_string(),
                parsed(&[
                    "LAURENTIDES (A-15)",
                    "BOULEVARD DAGENAIS OUEST (FABREVILLE)",
                ]),
            ),
        ]);
        // The RQRR writes its discriminator before the orientation
        let discriminated = ["Boulevard Dagenais (Fabreville) Ouest".to_string()];
        let mut invalid: Vec<String> =
            get_invalid_parentheses_keys(code, &all_parsed, &discriminated)
                .into_iter()
                .collect();
        invalid.sort();
        assert_eq!(
            invalid,
            vec![
                "canton cloridorme (non-divisee)",
                "laurentides (a-15)",
                "rue beaudoin (p.-a.-t.)"
            ]
        );
    }

    #[test]
    fn test_discriminator_ambiguous_keys() {
        // (RQRR names, other source, its names, keys with a near OSM base, expected normalized names)
        type Case<'a> = (
            Vec<&'a str>,
            &'a str,
            Vec<&'a str>,
            Vec<&'a str>,
            Vec<&'a str>,
        );
        let cases: Vec<Case> = vec![
            (
                vec!["Chemin Massé"],
                "Property Registry",
                vec!["Chemin Massé"],
                vec![],
                vec![],
            ),
            (
                vec!["Route 199 (Fatima)"],
                "Property Registry",
                vec!["Route 199 (Fatima)"],
                vec![],
                vec![],
            ),
            (
                vec!["Route 199 (Fatima)"],
                "Property Registry",
                vec!["Route 199"],
                vec![],
                vec!["route 199 (fatima)"],
            ),
            (
                vec!["Route 199 (Fatima)"],
                "Quebec Odonyms",
                vec!["Route 199"],
                vec![],
                vec![],
            ),
            (
                vec!["Chemin des Buttes (Havre-Aubert)"],
                "OpenStreetMap",
                vec!["Chemin des Buttes"],
                vec![],
                vec![],
            ),
            (
                vec!["Chemin des Buttes (Havre-Aubert)"],
                "OpenStreetMap",
                vec!["Chemin des Buttes"],
                vec!["chemin des buttes (havre-aubert)"],
                vec!["chemin des buttes (havre-aubert)"],
            ),
        ];
        let parsed = |names: &[&str]| -> HashMap<String, _> {
            names
                .iter()
                .map(|name| {
                    let street = parse_street(name, 1023).unwrap();
                    (street.normalized.clone(), street)
                })
                .collect()
        };
        let set =
            |keys: &[&str]| -> HashSet<String> { keys.iter().map(|s| s.to_string()).collect() };
        for (rqrr, source, other, near, expected) in cases {
            let sources: AllParsedStreetsByDataSource = HashMap::from([
                ("RQRR".to_string(), parsed(&rqrr)),
                (source.to_string(), parsed(&other)),
            ]);
            assert_eq!(
                discriminator_ambiguous_keys(&sources, &set(&near)),
                set(&expected),
                "{rqrr:?} {source} {other:?} {near:?}"
            );
        }
    }
}
