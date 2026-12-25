//! Units of the property registry missing in the RQA: the units in the numeric civic letters of a property
//! registry address (e.g. 38-1 - 38-3 Chemin Park, units 1 to 3 of 38, see `pr_letter_units`), or the apartment
//! numbers of the units of its building (see `merge_building_units`), which are not units of the RQA addresses with
//! this civic number on the same street. They are only exported to report to the RQA when the property registry
//! address is reported by hand (see `address_decisions`); those in OSM are combined (see
//! `get_matched_addresses_geojson`).

use anyhow::Result;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use super::address_decisions::get_pr_address_decisions;
use super::matched_addresses::{
    all_units, merge_building_units, pr_addresses, pr_keys, rqa_addresses, simple_index, Area,
    RqaAddresses, SimpleIndex,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Units in the numeric civic letters of a property registry address (`letter_units`) not in the RQA units at
/// its civic number on the same street (`rqa_units`, none when the RQA addresses have no unit)
pub fn missing_units(letter_units: &[String], rqa_units: Option<&Vec<String>>) -> Vec<String> {
    letter_units
        .iter()
        .filter(|unit| !rqa_units.is_some_and(|units| units.contains(unit)))
        .cloned()
        .collect()
}

/// Number of units of a property registry range below which its missing units are all listed
const MAX_LISTED_RANGE: usize = 6;

/// Text of the missing units of a property registry range of `range_len` units: each unit when the range has
/// less than `MAX_LISTED_RANGE` units (`2, 3, 4`), else the consecutive units as sub-ranges, followed by the apartment
/// numbers which are not numeric (`2 à 5, 8, A12`)
pub fn missing_units_text(range_len: usize, units: &[String]) -> String {
    if range_len < MAX_LISTED_RANGE {
        return units.join(", ");
    }
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for unit in units.iter().filter_map(|unit| unit.parse::<u32>().ok()) {
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 == unit => *end = unit,
            _ => ranges.push((unit, unit)),
        }
    }
    ranges
        .iter()
        .map(|&(start, end)| match end - start {
            0 => start.to_string(),
            1 => format!("{start}, {end}"),
            _ => format!("{start} à {end}"),
        })
        .chain(
            units
                .iter()
                .filter(|unit| unit.parse::<u32>().is_err())
                .cloned(),
        )
        .collect::<Vec<_>>()
        .join(", ")
}

/// Street key of the RQA addresses with this civic number among street keys of a property registry address, the
/// first one having it
pub(super) fn rqa_key<'a>(keys: &'a [String], civic: i32, rqa: &SimpleIndex) -> Option<&'a String> {
    keys.iter()
        .find(|key| rqa.contains_key(&((*key).clone(), civic)))
}

/// Units missing in the RQA of the reported property registry addresses of the municipality, as GeoJSON
/// features at the RQA point of their civic number, with the same properties as the RQA reports (see
/// `rqa::reports`): correction `unite_manquante` and the missing unit in `numero_unite_corrige`
pub async fn get_missing_units_features(code: i32) -> Result<Vec<Value>> {
    let decisions = get_pr_address_decisions(code).await?;
    if !decisions.values().any(|d| d.report) {
        return Ok(vec![]);
    }
    let mut seen = HashSet::new();
    let addresses = pr_addresses(Area::Municipality(code))
        .await?
        .remove(&code)
        .unwrap_or_default();
    let addresses: Vec<_> = merge_building_units(addresses, &decisions)
        .into_iter()
        .filter(|a| {
            !a.letter_units.is_empty()
                && decisions
                    .get(&(a.id_provinc.clone(), a.civic, a.street_name.clone()))
                    .is_some_and(|d| d.report)
                && seen.insert((a.id_provinc.clone(), a.civic, a.street_name.clone()))
        })
        .collect();
    let civics: Vec<i32> = addresses.iter().map(|a| a.civic).collect();
    let RqaAddresses {
        addresses: rqa,
        names: rqa_names,
        points: rqa_points,
        units: rqa_units,
        horizontal_units,
        ..
    // Addresses with units in their civic letters: none has a civic suffix
    } = rqa_addresses(code, &civics, &HashSet::new()).await?;
    let rqa = simple_index(&rqa);
    let names_by_key: HashMap<String, &String> = rqa_names
        .iter()
        .map(|name| (street_key(name, code), name))
        .collect();
    let mut features = Vec::new();
    for (address, (_, name_keys)) in addresses.iter().zip(pr_keys(code, &addresses).await?) {
        let Some(key) = rqa_key(&name_keys, address.civic, &rqa) else {
            continue;
        };
        let rqa_key = (key.clone(), address.civic);
        let (lon, lat) = rqa_points
            .get(&rqa_key)
            .copied()
            .unwrap_or((address.lon, address.lat));
        let units = all_units(&rqa_units, &horizontal_units, &rqa_key);
        for unit in missing_units(&address.letter_units, units.as_ref()) {
            features.push(json!({
                "type": "Feature",
                "properties": {
                    "identifiant_unique_adresse": null,
                    "numero_municipal": address.civic,
                    "numero_municipal_suffixe": null,
                    "numero_unite": null,
                    "odonyme_recompose_normal": names_by_key.get(key),
                    "code_municipalite": code,
                    "correction": "unite_manquante",
                    "numero_unite_corrige": unit,
                    "numero_municipal_suffixe_corrige": null,
                    "id_provinc": address.id_provinc,
                    "raison_decision": decisions
                        .get(&(address.id_provinc.clone(), address.civic, address.street_name.clone()))
                        .and_then(|d| d.reason.as_ref()),
                },
                "geometry": { "type": "Point", "coordinates": [lon, lat] },
            }));
        }
    }
    Ok(features)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_missing_units_text() {
        let units = |list: &[&str]| list.iter().map(|u| u.to_string()).collect::<Vec<_>>();
        let cases = [
            ("short range listed", 5, units(&["2", "3", "4"]), "2, 3, 4"),
            (
                "long range compressed",
                6,
                units(&["2", "3", "4", "5"]),
                "2 à 5",
            ),
            (
                "sub-ranges",
                233,
                units(&["2", "3", "4", "8", "10", "11"]),
                "2 à 4, 8, 10, 11",
            ),
            (
                "apartment numbers which are not numeric",
                6,
                units(&["2", "3", "4", "A12", "B1"]),
                "2 à 4, A12, B1",
            ),
        ];
        for (name, range_len, missing, expected) in cases {
            assert_eq!(missing_units_text(range_len, &missing), expected, "{name}");
        }
    }

    #[test]
    fn test_missing_units() {
        let units = |list: &[&str]| list.iter().map(|u| u.to_string()).collect::<Vec<_>>();
        let cases = [
            (
                "unit in the middle",
                units(&["1", "2", "3"]),
                Some(units(&["1", "3"])),
                units(&["2"]),
            ),
            (
                "all in the RQA",
                units(&["1", "2"]),
                Some(units(&["1", "2", "4"])),
                units(&[]),
            ),
            (
                "RQA without units",
                units(&["1", "2"]),
                None,
                units(&["1", "2"]),
            ),
            (
                "no letter units",
                units(&[]),
                Some(units(&["1"])),
                units(&[]),
            ),
        ];
        for (name, letter_units, rqa_units, expected) in cases {
            assert_eq!(
                missing_units(&letter_units, rqa_units.as_ref()),
                expected,
                "{name}"
            );
        }
    }
}
