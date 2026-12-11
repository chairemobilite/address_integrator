//! Property registry names spelled differently from the other sources: a property registry street in no
//! other source is moved to the street of the other sources it matches, so its units count for this
//! street. The normalized names are unchanged, only this match differs.
//!
//! - **Spelling**: same matching key (see `pr_match_key`), when only one street matches: the hyphens
//!   replaced by spaces (e.g. `Chemin de LA-GRAVEL-POINT` for `Chemin de la Gravel Point`) and the
//!   number of a numbered street before its generic (e.g. `AVENUE 13e` for `13e Avenue`, never for
//!   `13e Rue`), a number without suffix after a generic being compared the same way (`Rang 2` for
//!   `2e Rang`).
//! - **Nearby similar name**: among the RQRR and OSM streets within `NEARBY_DISTANCE_METERS` of its
//!   units, only one has the same generic and a specific similar to at least
//!   `MIN_SPECIFIC_SIMILARITY` percent, without hyphens and determinants (e.g. `Chemin PATTON` for
//!   `Chemin des Patton`). The determinants are removed from the start of the specific too: the parser
//!   keeps the determinant joined by a hyphen in the specific (`la-gravel-point` in
//!   `Chemin de LA-GRAVEL-POINT`). The same specific written in one word is similar with its determinant
//!   (e.g. `Rue de LAPRAIRIE` for `Rue de La Prairie`).

use anyhow::Result;
use shared::config::SORTED_STREET_DETERMINANTS;
use shared::types::parsed_street::ParsedStreet;
use std::collections::{HashMap, HashSet};

use crate::cli::street_validation::discriminated_streets::spread;
use crate::cli::street_validation::helpers::calculate_specific_similarity;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::db::property_registry::nearby_streets::get_nearby_street_names;
use crate::db::rqrr::osm_endpoint_gaps::street_key;

const PROPERTY_REGISTRY: &str = "Property Registry";
/// Sources with the geometry of the streets, for the nearby streets
const ROAD_SOURCES: [&str; 2] = ["RQRR", "OpenStreetMap"];
/// Maximum distance between a unit and a nearby street
const NEARBY_DISTANCE_METERS: f64 = 100.0;
/// Minimum similarity of the specific with a nearby street, in percent
const MIN_SPECIFIC_SIMILARITY: i16 = 80;

/// Normalized name with the hyphens replaced by spaces
fn without_hyphens(normalized: &str) -> String {
    normalized.replace('-', " ")
}

/// Key comparing a property registry name with the other sources, e.g. `13 avenue nord` for
/// `AVENUE 13e NORD` and `13e Avenue Nord`: the number, generic, orientation and discriminator of a
/// numbered street without specific, whatever their order, otherwise the normalized name without
/// hyphens. A specific of digits only after a generic is the number of a numbered street too (`Rang 2`
/// for `2e Rang`). The normalized names are unchanged.
pub(crate) fn pr_match_key(street: &ParsedStreet) -> String {
    let number = match (street.number, &street.specific_normalized) {
        (Some(number), None) => Some(number.to_string()),
        (None, Some(specific)) if street.generic_normalized.is_some() => {
            Some(specific.clone()).filter(|specific| specific.chars().all(|c| c.is_ascii_digit()))
        }
        _ => None,
    };
    match number {
        Some(number) => [
            Some(number),
            street.generic_normalized.clone(),
            street.orientation_normalized.clone(),
            street.discriminator_normalized.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" "),
        _ => without_hyphens(&street.normalized),
    }
}

/// Normalized names of the other sources than the property registry
fn other_names(all_parsed: &AllParsedStreetsByDataSource) -> HashSet<&String> {
    all_parsed
        .iter()
        .filter(|(source, _)| *source != PROPERTY_REGISTRY)
        .flat_map(|(_, streets)| streets.keys())
        .collect()
}

/// Normalized name of the other sources matching each property registry name in no other source by
/// their key (see `pr_match_key`), when only one matches
fn spelling_matches(all_parsed: &AllParsedStreetsByDataSource) -> HashMap<String, Vec<String>> {
    let Some(pr) = all_parsed.get(PROPERTY_REGISTRY) else {
        return HashMap::new();
    };
    let other_names = other_names(all_parsed);
    let mut by_match_key: HashMap<String, HashSet<&String>> = HashMap::new();
    for street in all_parsed
        .iter()
        .filter(|(source, _)| *source != PROPERTY_REGISTRY)
        .flat_map(|(_, streets)| streets.values())
    {
        by_match_key
            .entry(pr_match_key(street))
            .or_default()
            .insert(&street.normalized);
    }
    pr.values()
        .filter(|street| !other_names.contains(&street.normalized))
        .filter_map(|street| {
            let others = by_match_key.get(&pr_match_key(street))?;
            let mut others = others.iter();
            match (others.next(), others.next()) {
                (Some(other), None) => Some((street.normalized.clone(), vec![(*other).clone()])),
                _ => None,
            }
        })
        .collect()
}

/// Specific without hyphens and without the determinants at its start, e.g. `gravel point` for
/// `la-gravel-point`
fn bare_specific(street: &ParsedStreet) -> Option<String> {
    let mut specific = without_hyphens(street.specific_normalized.as_deref()?);
    while let Some(rest) = SORTED_STREET_DETERMINANTS
        .iter()
        .find_map(|(_, determinant)| {
            specific
                .strip_prefix(determinant)
                .and_then(|rest| rest.strip_prefix(' '))
        })
    {
        specific = rest.to_string();
    }
    Some(specific)
}

/// Specific without hyphens nor spaces, e.g. `laprairie` for `la prairie`
fn joined_specific(street: &ParsedStreet) -> Option<String> {
    Some(without_hyphens(street.specific_normalized.as_deref()?).replace(' ', ""))
}

/// Specific similarity in percent of two streets (see `bare_specific`), 0 for another generic, 100 for the
/// same specific written in one word (see `joined_specific`): its determinant is then not removed
fn similarity(pr: &ParsedStreet, other: &ParsedStreet) -> i16 {
    if pr.generic_normalized != other.generic_normalized {
        return 0;
    }
    if joined_specific(pr).is_some() && joined_specific(pr) == joined_specific(other) {
        return 100;
    }
    let bare = |street: &ParsedStreet| ParsedStreet {
        specific_normalized: bare_specific(street),
        ..street.clone()
    };
    calculate_specific_similarity(&bare(pr), &bare(other))
}

/// Normalized name of the only nearby street similar to the property registry street, if any
fn similar_nearby(pr: &ParsedStreet, nearby: &[&ParsedStreet]) -> Option<String> {
    let mut similar = nearby
        .iter()
        .filter(|other| similarity(pr, other) >= MIN_SPECIFIC_SIMILARITY)
        .map(|other| &other.normalized)
        .collect::<HashSet<_>>()
        .into_iter();
    match (similar.next(), similar.next()) {
        (Some(only), None) => Some(only.clone()),
        _ => None,
    }
}

/// Normalized name of the only similar nearby RQRR or OSM street of each property registry name in no other
/// source (see the module documentation)
async fn nearby_matches(
    municipality_code: i32,
    all_parsed: &AllParsedStreetsByDataSource,
) -> Result<HashMap<String, Vec<String>>> {
    let Some(pr) = all_parsed.get(PROPERTY_REGISTRY) else {
        return Ok(HashMap::new());
    };
    let other_names = other_names(all_parsed);
    let unmatched: HashMap<&String, &ParsedStreet> = pr
        .values()
        .filter(|street| !other_names.contains(&street.normalized))
        .map(|street| (&street.original, street))
        .collect();
    if unmatched.is_empty() {
        return Ok(HashMap::new());
    }
    let pr_names: Vec<String> = unmatched.keys().map(|name| (*name).clone()).collect();
    let mut nearby: HashMap<&String, Vec<&ParsedStreet>> = HashMap::new();
    for (pr_name, name) in
        get_nearby_street_names(municipality_code, &pr_names, NEARBY_DISTANCE_METERS).await?
    {
        let key = street_key(&name, municipality_code);
        let road_street = ROAD_SOURCES
            .iter()
            .find_map(|source| all_parsed.get(*source)?.get(&key));
        if let (Some((pr_name, _)), Some(street)) = (unmatched.get_key_value(&pr_name), road_street)
        {
            nearby.entry(*pr_name).or_default().push(street);
        }
    }
    Ok(nearby
        .into_iter()
        .filter_map(|(pr_name, streets)| {
            let pr_street = unmatched[pr_name];
            Some((
                pr_street.normalized.clone(),
                vec![similar_nearby(pr_street, &streets)?],
            ))
        })
        .collect())
}

/// Move the property registry streets in no other source to the street of the other sources they match
/// (see the module documentation)
pub async fn match_pr_names(
    municipality_code: i32,
    all_streets: &mut AllStreetsByDataSource,
    all_parsed: &mut AllParsedStreetsByDataSource,
) -> Result<()> {
    let mut matches = spelling_matches(all_parsed);
    for (pr, others) in nearby_matches(municipality_code, all_parsed).await? {
        matches.entry(pr).or_insert(others);
    }
    if let Some(pr) = all_parsed.get_mut(PROPERTY_REGISTRY) {
        spread(pr, &matches);
    }
    spread(&mut all_streets.property_registry, &matches);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::street_names::parse_street;

    fn parsed(name: &str) -> ParsedStreet {
        parse_street(name, 1023).unwrap()
    }

    #[test]
    fn test_spelling_matches() {
        // (description, OSM names, property registry names, expected matches)
        type Case<'a> = (
            &'a str,
            &'a [&'a str],
            &'a [&'a str],
            &'a [(&'a str, &'a str)],
        );
        let cases: [Case; 14] = [
            (
                "hyphens instead of spaces",
                &["Chemin de la Gravel Point"],
                &["Chemin de LA-GRAVEL-POINT"],
                &[("chemin de la-gravel-point", "chemin de la gravel point")],
            ),
            (
                "same name with hyphens",
                &["Rue Saint-Laurent"],
                &["Rue SAINT-LAURENT"],
                &[],
            ),
            (
                "kept when in another source",
                &["Chemin de la Gravel Point", "Chemin de la Gravel-Point"],
                &["Chemin de la Gravel-Point"],
                &[],
            ),
            ("other name", &["Chemin Cormier"], &["Chemin Massé"], &[]),
            (
                "number after the generic",
                &["13e Avenue"],
                &["AVENUE 13e"],
                &[("avenue 13e", "13e avenue")],
            ),
            (
                "number after the generic, with the orientation",
                &["13e Avenue Nord"],
                &["AVENUE 13E NORD"],
                &[("avenue 13e nord", "13e avenue nord")],
            ),
            (
                "both orders in the property registry",
                &["13e Avenue"],
                &["13E AVENUE", "AVENUE 13e"],
                &[("avenue 13e", "13e avenue")],
            ),
            ("other generic", &["13e Rue"], &["AVENUE 13e"], &[]),
            (
                "same number with another generic nearby",
                &["13e Avenue", "13e Rue"],
                &["AVENUE 13e", "RUE 13E"],
                &[("avenue 13e", "13e avenue"), ("rue 13e", "13e rue")],
            ),
            ("other number", &["14e Avenue"], &["AVENUE 13e"], &[]),
            (
                "number without suffix after the generic",
                &["2e Rang"],
                &["Rang 2"],
                &[("rang 2", "2e rang")],
            ),
            (
                "number without suffix, kept when in another source",
                &["2e Rang", "Rang 2"],
                &["Rang 2"],
                &[],
            ),
            (
                "first with the suffix of the other numbers, after the generic",
                &["1re Rue"],
                &["Rue 1E"],
                &[("rue 1e", "1re rue")],
            ),
            (
                "first with the suffix of the other numbers, before the generic",
                &["1re Rue"],
                &["1E RUE"],
                &[("1e rue", "1re rue")],
            ),
        ];
        let by_name = |names: &[&str]| -> HashMap<String, ParsedStreet> {
            names
                .iter()
                .map(|name| (parsed(name).normalized, parsed(name)))
                .collect()
        };
        for (description, osm, pr, expected) in cases {
            let all_parsed: AllParsedStreetsByDataSource = HashMap::from([
                ("OpenStreetMap".to_string(), by_name(osm)),
                (PROPERTY_REGISTRY.to_string(), by_name(pr)),
            ]);
            let expected: HashMap<String, Vec<String>> = expected
                .iter()
                .map(|(pr, other)| (pr.to_string(), vec![other.to_string()]))
                .collect();
            assert_eq!(spelling_matches(&all_parsed), expected, "{description}");
        }
    }

    #[test]
    fn test_similar_nearby() {
        // (description, property registry name, nearby names, expected match)
        let cases: [(&str, &str, &[&str], Option<&str>); 6] = [
            (
                "specific in one word",
                "Rue de LAPRAIRIE",
                &["Rue de La Prairie", "Rue des Prairies"],
                Some("rue de la prairie"),
            ),
            (
                "determinant missing",
                "Chemin PATTON",
                &["Chemin des Patton", "Chemin des Antennes"],
                Some("chemin des patton"),
            ),
            (
                "hyphens and small spelling difference",
                "Chemin de LA-GRAVEL-POINT",
                &["Chemin de la Gravel Points"],
                Some("chemin de la gravel points"),
            ),
            ("other generic", "Chemin PATTON", &["Rue Patton"], None),
            (
                "two similar streets nearby",
                "Chemin PATTON",
                &["Chemin des Patton", "Chemin Paton"],
                None,
            ),
            (
                "no similar street",
                "Chemin PATTON",
                &["Chemin des Antennes"],
                None,
            ),
        ];
        for (description, pr, nearby, expected) in cases {
            let nearby: Vec<ParsedStreet> = nearby.iter().map(|name| parsed(name)).collect();
            let nearby: Vec<&ParsedStreet> = nearby.iter().collect();
            assert_eq!(
                similar_nearby(&parsed(pr), &nearby),
                expected.map(str::to_string),
                "{description}"
            );
        }
    }
}
