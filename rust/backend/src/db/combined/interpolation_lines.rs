//! OSM address interpolation lines of a municipality compared with the addresses of its address validation: a
//! line is to delete from OSM once each address of its range has its own point in OSM

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;
use sqlx::Row;
use std::collections::{BTreeMap, HashMap};

use super::matched_addresses::{osm_street_name_sql, OsmStatus};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_address_interpolations_table;
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// A stored OSM address interpolation line
#[derive(Debug)]
pub(super) struct InterpolationLine {
    /// e.g. `way/123`
    pub(super) osm_id: String,
    /// Value of its `addr:interpolation` tag
    pub(super) interpolation: String,
    /// `addr:housenumber` of each of its nodes, none for a node without one
    pub(super) housenumbers: Vec<Option<String>>,
    /// Name of its street: the one of the OSM street closest to it named as the `addr:street` of its nodes (see
    /// `osm_street_name_sql`), none when its nodes have no `addr:street`
    pub(super) street: Option<String>,
}

/// What to do with an address interpolation line
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) enum LineStatus {
    /// Each address of its range has its own point in OSM
    #[serde(rename = "a_supprimer")]
    ToDelete,
    /// Addresses of its range have no point of their own in OSM
    #[serde(rename = "incomplete")]
    Incomplete,
    /// Its range cannot be read (see `civic_range`), or has no address
    #[serde(rename = "a_verifier")]
    ToCheck,
}

/// An address interpolation line compared with the addresses, see `line_states`
#[derive(Debug, PartialEq)]
pub(super) struct LineState {
    pub(super) status: LineStatus,
    /// First and last civic numbers of the line, none when they cannot be read
    pub(super) range: Option<(i32, i32)>,
}

/// Address interpolation lines of a municipality, in the order of their OSM element id
///
/// * `municipality_code` - Municipality of the lines
pub(super) async fn get_interpolation_lines(
    municipality_code: i32,
) -> Result<Vec<InterpolationLine>> {
    let rows = sqlx::query(&format!(
        "SELECT i.osm_id, i.interpolation, i.housenumbers, \
         CASE WHEN i.street IS NOT NULL THEN {street} END AS street \
         FROM {} i WHERE i.municipality_code = $1 ORDER BY i.element_id",
        get_full_address_interpolations_table(),
        street = osm_street_name_sql("i"),
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| InterpolationLine {
            osm_id: row.get("osm_id"),
            interpolation: row.get("interpolation"),
            housenumbers: row.get("housenumbers"),
            street: row.get("street"),
        })
        .collect())
}

/// First and last civic numbers of a line: the smallest and largest housenumbers of its nodes. None when less
/// than two nodes have a housenumber, or when one of them is not a plain number (e.g. `12A`): the range is then
/// to check by hand.
fn civic_range(line: &InterpolationLine) -> Option<(i32, i32)> {
    let civics: Vec<i32> = line
        .housenumbers
        .iter()
        .flatten()
        .map(|housenumber| housenumber.trim().parse().ok())
        .collect::<Option<_>>()?;
    if civics.len() < 2 {
        return None;
    }
    Some((*civics.iter().min()?, *civics.iter().max()?))
}

/// Whether a civic number is one of those a line stands for, by its `addr:interpolation`: `odd`, `even` or `all`.
/// None for another value (e.g. `alphabetic`, or a step), not handled.
fn has_parity(interpolation: &str, civic: i32) -> Option<bool> {
    match interpolation {
        "all" => Some(true),
        "even" => Some(civic % 2 == 0),
        "odd" => Some(civic % 2 != 0),
        _ => None,
    }
}

/// Whether each civic number of the addresses of the validation has its own point in OSM, by street key. A
/// combined address has its point when it is in OSM on its point (`OsmStatus::Present` or `ToComplete`). An address
/// not combined has none, unless it is ignored or postponed: it is then not expected in OSM, and left out. A civic
/// number with several addresses (units, civic suffixes) has its point when each of them has.
///
/// * `features` - Features of the address validation (see `get_matched_addresses_geojson`)
/// * `municipality_code` - Municipality of the addresses
fn civics_on_their_point(
    features: &[Value],
    municipality_code: i32,
) -> HashMap<String, BTreeMap<i32, bool>> {
    // Parsing a street name is costly: one key per distinct name, not per address
    let mut keys: HashMap<&str, String> = HashMap::new();
    let mut civics: HashMap<String, BTreeMap<i32, bool>> = HashMap::new();
    let on_point =
        [OsmStatus::Present, OsmStatus::ToComplete].map(|status| serde_json::json!(status));
    for feature in features {
        let properties = &feature["properties"];
        let name = properties["odonyme"]
            .as_str()
            .or(properties["odonyme_pr"].as_str());
        let (Some(name), Some(civic)) = (name, properties["numero"].as_i64()) else {
            continue;
        };
        let has_point = if properties["combinee"] == true {
            on_point.contains(&properties["osm"])
        } else if matches!(properties["decision"].as_str(), Some("ignore" | "postpone")) {
            continue;
        } else {
            false
        };
        let key = keys
            .entry(name)
            .or_insert_with(|| street_key(name, municipality_code));
        civics
            .entry(key.clone())
            .or_default()
            .entry(civic as i32)
            .and_modify(|all| *all &= has_point)
            .or_insert(has_point);
    }
    civics
}

/// State of each address interpolation line, from the addresses of its street with a civic number of its range
/// and parity
///
/// * `lines` - Lines of the municipality
/// * `features` - Features of the address validation of the whole municipality
/// * `municipality_code` - Municipality of the lines and addresses
pub(super) fn line_states(
    lines: &[InterpolationLine],
    features: &[Value],
    municipality_code: i32,
) -> Vec<LineState> {
    let civics = civics_on_their_point(features, municipality_code);
    let mut keys: HashMap<&str, String> = HashMap::new();
    lines
        .iter()
        .map(|line| {
            let range = civic_range(line);
            let state = |status| LineState { status, range };
            let (Some((first, last)), Some(street)) = (range, line.street.as_deref()) else {
                return state(LineStatus::ToCheck);
            };
            if has_parity(&line.interpolation, first).is_none() {
                return state(LineStatus::ToCheck);
            }
            let key = keys
                .entry(street)
                .or_insert_with(|| street_key(street, municipality_code));
            let mut in_range = civics
                .get(key)
                .into_iter()
                .flat_map(|of_street| of_street.range(first..=last))
                .filter(|(&civic, _)| has_parity(&line.interpolation, civic) == Some(true))
                .map(|(_, &has_point)| has_point)
                .peekable();
            state(if in_range.peek().is_none() {
                LineStatus::ToCheck
            } else if in_range.all(|has_point| has_point) {
                LineStatus::ToDelete
            } else {
                LineStatus::Incomplete
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line(
        interpolation: &str,
        housenumbers: &[Option<&str>],
        street: Option<&str>,
    ) -> InterpolationLine {
        InterpolationLine {
            osm_id: "way/1".to_string(),
            interpolation: interpolation.to_string(),
            housenumbers: housenumbers
                .iter()
                .map(|housenumber| housenumber.map(str::to_string))
                .collect(),
            street: street.map(str::to_string),
        }
    }

    /// Feature of a combined address of Rue A with its OSM status
    fn combined(civic: i32, osm: &str) -> Value {
        json!({"properties": {"combinee": true, "numero": civic, "odonyme": "Rue A", "osm": osm}})
    }

    /// Feature of an address of Rue A not combined, with its decision
    fn unmatched(civic: i32, decision: Option<&str>) -> Value {
        json!({"properties": {"combinee": false, "numero": civic, "odonyme": "Rue A", "decision": decision}})
    }

    #[test]
    fn test_line_states() {
        let odd = || line("odd", &[Some("1"), None, Some("7")], Some("Rue A"));
        let state = |status, range| LineState { status, range };
        let cases = [
            (
                "each address of the range on its point, the others left out",
                odd(),
                vec![
                    combined(1, "presente"),
                    combined(3, "a_completer"),
                    // Other parity, out of the range, ignored and postponed
                    combined(4, "absente"),
                    combined(9, "absente"),
                    unmatched(5, Some("ignore")),
                    unmatched(7, Some("postpone")),
                ],
                state(LineStatus::ToDelete, Some((1, 7))),
            ),
            (
                "addresses absent, too far and not combined",
                odd(),
                vec![
                    combined(1, "presente"),
                    combined(3, "absente"),
                    combined(5, "a_corriger"),
                    unmatched(7, None),
                ],
                state(LineStatus::Incomplete, Some((1, 7))),
            ),
            (
                "one of the addresses of a civic number without its point",
                odd(),
                vec![combined(3, "presente"), combined(3, "absente")],
                state(LineStatus::Incomplete, Some((1, 7))),
            ),
            (
                "all the civic numbers of an all line, from its last node to its first",
                line("all", &[Some("8"), Some("5")], Some("Rue A")),
                vec![
                    combined(5, "presente"),
                    combined(6, "absente"),
                    combined(9, "absente"),
                ],
                state(LineStatus::Incomplete, Some((5, 8))),
            ),
            (
                "even civic numbers",
                line("even", &[Some("2"), Some("8")], Some("Rue A")),
                vec![combined(3, "absente"), combined(4, "presente")],
                state(LineStatus::ToDelete, Some((2, 8))),
            ),
            (
                "no address in the range",
                odd(),
                vec![combined(9, "presente")],
                state(LineStatus::ToCheck, Some((1, 7))),
            ),
            (
                "addresses of another street",
                line("odd", &[Some("1"), Some("7")], Some("Rue B")),
                vec![combined(3, "presente")],
                state(LineStatus::ToCheck, Some((1, 7))),
            ),
            (
                "no street",
                line("odd", &[Some("1"), Some("7")], None),
                vec![combined(3, "presente")],
                state(LineStatus::ToCheck, Some((1, 7))),
            ),
            (
                "a single housenumber",
                line("odd", &[Some("1"), None], Some("Rue A")),
                vec![combined(1, "presente")],
                state(LineStatus::ToCheck, None),
            ),
            (
                "a housenumber which is not a number",
                line("odd", &[Some("1"), Some("7A")], Some("Rue A")),
                vec![combined(3, "presente")],
                state(LineStatus::ToCheck, None),
            ),
            (
                "an interpolation not handled",
                line("alphabetic", &[Some("1"), Some("7")], Some("Rue A")),
                vec![combined(3, "presente")],
                state(LineStatus::ToCheck, Some((1, 7))),
            ),
        ];
        for (description, line, features, expected) in cases {
            assert_eq!(
                line_states(&[line], &features, 66023),
                vec![expected],
                "{description}"
            );
        }
    }
}
