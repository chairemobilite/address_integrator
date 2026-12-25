//! Property registry units with the same civic number, merged in one address per building (e.g. the condominiums of a
//! tower)

use super::pr::OtherUnit;
use super::rqa::MAX_SAME_BUILDING_DISTANCE_M;
use super::*;
use crate::db::combined::address_decisions::PrAddressDecisions;
use std::collections::BTreeMap;

/// Whether the address is the one of its civic number, which the other units of its building can have too: not a
/// civic number of a range, nor an address with a civic suffix or with units in its civic letters, which can be
/// distinct doors
fn has_civic_number_only(address: &PrAddress) -> bool {
    address.simple
        && address.range.is_none()
        && address.distinct_suffix().is_none()
        && address.letter_units.is_empty()
}

/// Units in groups by building, each unit being within `MAX_SAME_BUILDING_DISTANCE_M` of another one of its group
fn by_building(units: Vec<PrAddress>) -> Vec<Vec<PrAddress>> {
    let mut buildings: Vec<Vec<PrAddress>> = Vec::new();
    for unit in units {
        // The unit joins the buildings of the units beside it, which are then a single one
        let (beside, mut others): (Vec<_>, Vec<_>) = buildings.into_iter().partition(|building| {
            building.iter().any(|other| {
                distance_meters(other.lat, other.lon, unit.lat, unit.lon)
                    <= MAX_SAME_BUILDING_DISTANCE_M
            })
        });
        others.push(beside.into_iter().flatten().chain([unit]).collect());
        buildings = others;
    }
    buildings
}

/// Address of units, on the first one having a decision, else on the first one by `id_provinc`: the decisions are
/// saved on this unit. The apartment numbers of the units are its units (`letter_units`).
fn merged(mut units: Vec<PrAddress>, decisions: &PrAddressDecisions) -> Option<PrAddress> {
    let is_decided = |unit: &PrAddress| {
        decisions.contains_key(&(
            unit.id_provinc.clone(),
            unit.civic,
            unit.street_name.clone(),
        ))
    };
    units.sort_by_cached_key(|unit| (!is_decided(unit), unit.id_provinc.clone()));
    let mut address = units.first()?.clone();
    let mut other_units: Vec<OtherUnit> = units
        .iter()
        .map(|unit| OtherUnit {
            id_provinc: unit.id_provinc.clone(),
            point: (unit.lon, unit.lat),
        })
        .collect();
    // A unit has one address row per dwelling
    other_units.dedup_by(|a, b| a.id_provinc == b.id_provinc);
    other_units.remove(0);
    address.other_units = other_units;
    address.letter_units = units
        .iter()
        .filter_map(|unit| unit.apartment.clone())
        .collect();
    sort_units(&mut address.letter_units);
    address.apartment = address.letter_units.first().cloned();
    address.has_flats = units.iter().any(|unit| unit.has_flats);
    address.entrance_aligned = units.iter().any(|unit| unit.entrance_aligned);
    address.in_bounds = units.iter().any(|unit| unit.in_bounds);
    address.moved = units.iter().any(|unit| unit.moved);
    Some(address)
}

/// Property registry addresses with those of the units at the same civic number of a street (see
/// `has_civic_number_only`) merged in one per building: each condominium is a unit of the property registry, with or
/// without its apartment number, but the units of a building have a single address. The units farther than
/// `MAX_SAME_BUILDING_DISTANCE_M` from each other unit are in another building.
///
/// * `addresses` - Property registry addresses of a municipality
/// * `decisions` - Decisions on the property registry addresses of the municipality
pub(in crate::db::combined) fn merge_building_units(
    addresses: Vec<PrAddress>,
    decisions: &PrAddressDecisions,
) -> Vec<PrAddress> {
    let (same_civic, mut merged_addresses): (Vec<_>, Vec<_>) =
        addresses.into_iter().partition(has_civic_number_only);
    let mut by_civic: BTreeMap<(String, i32), Vec<PrAddress>> = BTreeMap::new();
    for address in same_civic {
        by_civic
            .entry((address.street_name.clone(), address.civic))
            .or_default()
            .push(address);
    }
    merged_addresses.extend(
        by_civic
            .into_values()
            .flat_map(by_building)
            .filter_map(|units| merged(units, decisions)),
    );
    merged_addresses
}

/// Point of the units of an address closest to one of `points` ((longitude, latitude) of its OSM addresses), the point
/// of its unit without any
pub(super) fn closest_unit_point(
    address: &PrAddress,
    points: impl Iterator<Item = (f64, f64)>,
) -> (f64, f64) {
    let own_point = (address.lon, address.lat);
    let unit_points: Vec<(f64, f64)> = std::iter::once(own_point)
        .chain(address.other_units.iter().map(|unit| unit.point))
        .collect();
    points
        .flat_map(|(lon, lat)| {
            unit_points.iter().map(move |&unit_point| {
                let (unit_lon, unit_lat) = unit_point;
                (unit_point, distance_meters(unit_lat, unit_lon, lat, lon))
            })
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map_or(own_point, |(unit_point, _)| unit_point)
}

#[cfg(test)]
mod tests {
    use super::super::pr::range_address;
    use super::*;
    use crate::db::combined::address_decisions::SavedDecision;

    /// Decision without action, e.g. of an address only reported
    fn no_action() -> SavedDecision {
        SavedDecision {
            action: None,
            report: true,
            report_mamh: false,
            reason: None,
            report_reason: None,
            report_mamh_reason: None,
            accepted_osm_id: None,
            accepted_osm_reason: None,
            accepted_rqa_id: None,
            forced_osm: None,
            forced_osm_reason: None,
            revalidate: false,
            moved: None,
        }
    }

    /// One metre north, in degrees of latitude
    const METER: f64 = 1.0 / 111_195.0;

    /// Address at the civic number 7 of a street of a property registry unit, with its apartment number, if any,
    /// `north` metres north
    fn unit(id_provinc: &str, apartment: Option<&str>, north: f64) -> PrAddress {
        let mut address = range_address(7, 7);
        address.id_provinc = id_provinc.to_string();
        address.simple = true;
        address.range = None;
        address.apartment = apartment.map(String::from);
        (address.lon, address.lat) = (-73.0, 45.0 + north * METER);
        address
    }

    #[test]
    fn test_merge_building_units() {
        let changed = |id_provinc: &str, change: fn(&mut PrAddress)| {
            let mut address = unit(id_provinc, None, 0.0);
            change(&mut address);
            address
        };
        // (description, addresses, unit with a decision, `id_provinc` and apartments of each expected address)
        type Case<'a> = (
            &'a str,
            Vec<PrAddress>,
            Option<&'a str>,
            Vec<(Vec<&'a str>, Vec<&'a str>)>,
        );
        let cases: Vec<Case> = vec![
            ("no address", vec![], None, vec![]),
            (
                "single unit with an apartment",
                vec![unit("a", Some("4"), 0.0)],
                None,
                vec![(vec!["a"], vec!["4"])],
            ),
            (
                "apartments sorted, on the first unit",
                vec![
                    unit("c", Some("10"), 0.0),
                    unit("b", Some("A12"), 2.0),
                    unit("a", Some("2"), 0.0),
                ],
                None,
                vec![(vec!["a", "b", "c"], vec!["2", "10", "A12"])],
            ),
            (
                "with and without apartment",
                vec![unit("a", None, 0.0), unit("b", Some("2"), 0.0)],
                None,
                vec![(vec!["a", "b"], vec!["2"])],
            ),
            (
                "without any apartment",
                vec![unit("a", None, 0.0), unit("b", None, 0.0)],
                None,
                vec![(vec!["a", "b"], vec![])],
            ),
            (
                "several apartments of a unit",
                vec![unit("a", Some("1"), 0.0), unit("a", Some("2"), 0.0)],
                None,
                vec![(vec!["a"], vec!["1", "2"])],
            ),
            (
                "on the unit with a decision",
                vec![unit("a", Some("1"), 0.0), unit("b", Some("2"), 0.0)],
                Some("b"),
                vec![(vec!["b", "a"], vec!["1", "2"])],
            ),
            (
                "two buildings 11 m apart",
                vec![unit("a", Some("1"), 0.0), unit("b", Some("2"), 11.0)],
                None,
                vec![(vec!["a"], vec!["1"]), (vec!["b"], vec!["2"])],
            ),
            (
                "units 18 m apart in a building, with one between them",
                vec![
                    unit("a", Some("1"), 0.0),
                    unit("b", Some("2"), 18.0),
                    unit("c", Some("3"), 9.0),
                ],
                None,
                vec![(vec!["a", "b", "c"], vec!["1", "2", "3"])],
            ),
            (
                "other addresses: units in the civic letters, not simple, range, other civic number, other street",
                vec![
                    unit("a", None, 0.0),
                    changed("b", |address| address.letter_units = vec!["1".to_string()]),
                    changed("c", |address| address.simple = false),
                    changed("d", |address| address.range = range_address(7, 9).range),
                    changed("e", |address| address.civic = 9),
                    changed("f", |address| address.street_name = "RUE B".to_string()),
                ],
                None,
                vec![
                    (vec!["a"], vec![]),
                    (vec!["b"], vec!["1"]),
                    (vec!["c"], vec![]),
                    (vec!["d"], vec![]),
                    (vec!["e"], vec![]),
                    (vec!["f"], vec![]),
                ],
            ),
        ];
        for (description, addresses, decided, expected) in cases {
            let decisions: PrAddressDecisions = decided
                .map(|id| {
                    let key = (id.to_string(), 7, addresses[0].street_name.clone());
                    (key, no_action())
                })
                .into_iter()
                .collect();
            let mut merged = merge_building_units(addresses, &decisions);
            merged.sort_by(|a, b| a.id_provinc.cmp(&b.id_provinc));
            let units: Vec<(Vec<&str>, Vec<&str>)> = merged
                .iter()
                .map(|address| {
                    let apartments = address.letter_units.iter().map(String::as_str).collect();
                    (address.unit_ids().collect(), apartments)
                })
                .collect();
            assert_eq!(units, expected, "{description}");
        }
    }

    #[test]
    fn test_closest_unit_point() {
        let units = vec![unit("a", None, 0.0), unit("b", None, 4.0)];
        let address = merge_building_units(units, &PrAddressDecisions::new()).remove(0);
        let point = |north: f64| (-73.0, 45.0 + north * METER);
        // (description, OSM points, expected point)
        let cases = [
            ("no OSM address: on its own unit", vec![], point(0.0)),
            ("closest to its own unit", vec![point(-3.0)], point(0.0)),
            ("closest to the other unit", vec![point(6.0)], point(4.0)),
            (
                "closest of several OSM addresses",
                vec![point(-9.0), point(5.0)],
                point(4.0),
            ),
        ];
        for (description, osm_points, expected) in cases {
            assert_eq!(
                closest_unit_point(&address, osm_points.into_iter()),
                expected,
                "{description}"
            );
        }
    }
}
