//! Property registry units with the same civic number, merged in one address per door or per building (e.g. the
//! condominiums of a tower)

use super::pr::{Approximation, OtherUnit, PhysicalLink};
use super::rqa::MAX_SAME_BUILDING_DISTANCE_M;
use super::*;
use crate::db::combined::address_decisions::PrAddressDecisions;
use std::collections::BTreeMap;

/// Largest distance, in metres, between the points of two property registry units on the same door: the points moved
/// by hand on their door are less than 1 m apart when they are put on the same one, by the developer moving them in
/// the reference property registry
const MAX_SAME_DOOR_DISTANCE_M: f64 = 1.0;

/// Whether the address is the one of its civic number, which the other units of its building can have too: not a
/// civic number of a range, nor an address with a civic suffix or with units in its civic letters, which can be
/// distinct doors
fn has_civic_number_only(address: &PrAddress) -> bool {
    address.simple
        && address.range.is_none()
        && address.distinct_suffix().is_none()
        && address.letter_units.is_empty()
}

/// Whether the point of the unit is on its door: moved by hand in the reference property registry, or on a copy of it
fn is_on_door(unit: &PrAddress) -> bool {
    unit.entrance_aligned || unit.moved
}

/// Whether the unit has its own door, not on its point: with an apartment number in a detached building
fn has_door_to_place(unit: &PrAddress) -> bool {
    unit.apartment.is_some()
        && !is_on_door(unit)
        && unit.physical_link == Some(PhysicalLink::Detached)
}

/// Distance between the points of two units, in metres
fn distance_between(a: &PrAddress, b: &PrAddress) -> f64 {
    distance_meters(a.lat, a.lon, b.lat, b.lon)
}

/// Units in groups, each unit being linked (see `are_linked`) to another one of its group
fn grouped(
    units: Vec<PrAddress>,
    are_linked: impl Fn(&PrAddress, &PrAddress) -> bool,
) -> Vec<Vec<PrAddress>> {
    let mut groups: Vec<Vec<PrAddress>> = Vec::new();
    for unit in units {
        // The unit joins the groups of the units linked to it, which are then a single one
        let (linked, mut others): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|group| group.iter().any(|other| are_linked(other, &unit)));
        others.push(linked.into_iter().flatten().chain([unit]).collect());
        groups = others;
    }
    groups
}

/// Index of the group of units closest to a unit, none farther than `max_distance` metres
fn closest_group(unit: &PrAddress, groups: &[Vec<PrAddress>], max_distance: f64) -> Option<usize> {
    groups
        .iter()
        .enumerate()
        .flat_map(|(index, group)| group.iter().map(move |other| (index, other)))
        .map(|(index, other)| (index, distance_between(unit, other)))
        .filter(|(_, distance)| *distance <= max_distance)
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(index, _)| index)
}

/// Units added to their group: each one with the index of its group in `groups`
fn add_to_groups(groups: &mut [Vec<PrAddress>], units: Vec<(usize, PrAddress)>) {
    for (index, unit) in units {
        groups[index].push(unit);
    }
}

/// Whether a door is the one of a single unit, which has one address row per dwelling
fn is_single_unit(door: &[PrAddress]) -> bool {
    door.iter()
        .all(|unit| unit.id_provinc == door[0].id_provinc)
}

/// Units on their doors, by door (see `MAX_SAME_DOOR_DISTANCE_M`). An integrated unit alone on its point beside the
/// door of several units, within the tolerance of an OSM address on its point, is behind this door: in some towers,
/// a single unit was moved on the OSM address, 1 to 3 m from the point of the other ones.
fn by_door(units: Vec<PrAddress>) -> Vec<Vec<PrAddress>> {
    let on_same_point = grouped(units, |a, b| {
        distance_between(a, b) <= MAX_SAME_DOOR_DISTANCE_M
    });
    let (alone, mut doors): (Vec<_>, Vec<_>) = on_same_point
        .into_iter()
        .partition(|door| is_single_unit(door));
    let mut behind_doors = Vec::new();
    let mut other_doors = Vec::new();
    for door in alone {
        let closest = (door[0].physical_link == Some(PhysicalLink::Integrated))
            .then(|| closest_group(&door[0], &doors, MAX_OSM_DISTANCE_M))
            .flatten();
        match closest {
            Some(index) => behind_doors.extend(door.into_iter().map(|unit| (index, unit))),
            None => other_doors.push(door),
        }
    }
    add_to_groups(&mut doors, behind_doors);
    doors.extend(other_doors);
    doors
}

/// Units at a civic number of a street in groups having the same address (see `merge_building_units`)
fn by_address(units: Vec<PrAddress>) -> Vec<Vec<PrAddress>> {
    let (on_door, others): (Vec<_>, Vec<_>) = units
        .into_iter()
        .partition(|unit| is_on_door(unit) && unit.apartment.is_some());
    let (door_to_place, others): (Vec<_>, Vec<_>) = others.into_iter().partition(has_door_to_place);
    let mut doors = by_door(on_door);
    // The other units of the building of a door are behind the closest one
    let mut behind_doors = Vec::new();
    let mut without_door = Vec::new();
    for unit in others {
        match closest_group(&unit, &doors, MAX_SAME_BUILDING_DISTANCE_M) {
            Some(index) => behind_doors.push((index, unit)),
            None => without_door.push(unit),
        }
    }
    add_to_groups(&mut doors, behind_doors);
    doors.extend(grouped(without_door, |a, b| {
        distance_between(a, b) <= MAX_SAME_BUILDING_DISTANCE_M
    }));
    // A unit has one address row per dwelling
    doors.extend(grouped(door_to_place, |a, b| a.id_provinc == b.id_provinc));
    doors
}

/// Whether the units of an address, more than one, can have distinct doors: they are not all on the same door, and one
/// of them is neither on its door with its apartment number nor integrated in its building
fn are_doors_to_check(units: &[PrAddress]) -> bool {
    let first = &units[0];
    let is_same_door = units
        .iter()
        .all(|unit| is_on_door(unit) && distance_between(first, unit) <= MAX_SAME_DOOR_DISTANCE_M);
    units.iter().any(|unit| unit.id_provinc != first.id_provinc)
        && !is_same_door
        && units.iter().any(|unit| {
            !(is_on_door(unit) && unit.apartment.is_some())
                && unit.physical_link != Some(PhysicalLink::Integrated)
        })
}

/// Address of units, on the first one having a decision, else on the first one by `id_provinc`: the decisions are
/// saved on this unit. Its point is the one of a unit on its door, if any, else the one of this unit. The apartment
/// numbers of the units are its units (`letter_units`).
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
            on_door: is_on_door(unit),
            approximation: unit.approximation,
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
    address.is_door = units
        .iter()
        .any(|unit| unit.apartment.is_some() && is_on_door(unit) || has_door_to_place(unit));
    address.doors_to_check = are_doors_to_check(&units);
    address.has_flats = units.iter().any(|unit| unit.has_flats);
    address.entrance_aligned = units.iter().any(|unit| unit.entrance_aligned);
    address.in_bounds = units.iter().any(|unit| unit.in_bounds);
    address.moved = units.iter().any(|unit| unit.moved);
    if let Some(on_door) = units.iter().find(|unit| is_on_door(unit)) {
        (address.lon, address.lat) = (on_door.lon, on_door.lat);
        address.approximation = on_door.approximation;
    }
    Some(address)
}

/// Property registry addresses with those of the units at the same civic number of a street (see
/// `has_civic_number_only`) merged in one per door or building: each condominium is a unit of the property registry,
/// with or without its apartment number, but the units behind a door have a single address.
///
/// - The units with an apartment number moved by hand on their door: one address per door (see `by_door`).
/// - Those not moved, in a detached building: one address each, its door being to place. Of the units moved by hand on
///   their door in the reference property registry (December 2026), about 89 % of the detached ones are alone on it,
///   38 % of the semi-detached and row ones, and 0.7 % of the integrated ones.
/// - The other ones: one address per building, the units farther than `MAX_SAME_BUILDING_DISTANCE_M` from each other
///   unit being in another building, or the one of the closest door within this distance. Their doors are to check
///   (`PrAddress::doors_to_check`) when they are not known to be integrated in it.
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
            .flat_map(by_address)
            .filter_map(|units| merged(units, decisions)),
    );
    merged_addresses
}

/// Point of a unit, whether it is on a door, and its approximation
type UnitPoint = ((f64, f64), bool, Option<Approximation>);

/// Point of the units of an address closest to one of `points` ((longitude, latitude) of its OSM addresses): the
/// point of its unit without any. With whether this point is on a door (see `is_on_door`), and
/// its approximation.
pub(super) fn closest_unit_point(
    address: &PrAddress,
    points: impl Iterator<Item = (f64, f64)>,
) -> UnitPoint {
    let own_point = (
        (address.lon, address.lat),
        is_on_door(address),
        address.approximation,
    );
    let other_points = address.other_units.iter();
    let unit_points: Vec<UnitPoint> = std::iter::once(own_point)
        .chain(other_points.map(|unit| (unit.point, unit.on_door, unit.approximation)))
        .collect();
    points
        .flat_map(|(lon, lat)| {
            unit_points.iter().map(move |&unit_point| {
                let ((unit_lon, unit_lat), ..) = unit_point;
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
            osm_place_confirmed: false,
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
    fn test_merge_building_units_by_door() {
        use PhysicalLink::{Attached, Detached, Integrated};
        // Unit with its physical link, moved by hand on its door or not
        let linked = |id: &str, apartment: Option<&str>, north: f64, on_door, link| {
            let mut address = unit(id, apartment, north);
            address.entrance_aligned = on_door;
            address.physical_link = link;
            address
        };
        // (description, addresses, `id_provinc`, `is_door` and `doors_to_check` of each expected address)
        type Case<'a> = (&'a str, Vec<PrAddress>, Vec<(Vec<&'a str>, bool, bool)>);
        let cases: Vec<Case> = vec![
            (
                "on distinct doors, whatever the physical link",
                vec![
                    linked("a", Some("1"), 0.0, true, Some(Integrated)),
                    linked("b", Some("2"), 1.5, true, Some(Integrated)),
                ],
                vec![(vec!["a"], true, false), (vec!["b"], true, false)],
            ),
            (
                "on the same door",
                vec![
                    linked("a", Some("1"), 0.0, true, Some(Attached)),
                    linked("b", Some("2"), 0.9, true, Some(Attached)),
                ],
                vec![(vec!["a", "b"], true, false)],
            ),
            (
                "less doors than units",
                vec![
                    linked("a", Some("1"), 0.0, true, None),
                    linked("b", Some("2"), 0.0, true, None),
                    linked("c", Some("3"), 6.0, true, None),
                ],
                vec![(vec!["a", "b"], true, false), (vec!["c"], true, false)],
            ),
            (
                "integrated, one alone 3 m from the door of the others, another one 6 m away",
                vec![
                    linked("a", Some("1"), 0.0, true, Some(Integrated)),
                    linked("b", Some("2"), 0.0, true, Some(Integrated)),
                    linked("c", Some("3"), 3.0, true, Some(Integrated)),
                    linked("d", Some("4"), 6.0, true, Some(Integrated)),
                ],
                vec![(vec!["a", "b", "c"], true, false), (vec!["d"], true, false)],
            ),
            (
                "attached, one alone 3 m from the door of the others",
                vec![
                    linked("a", Some("1"), 0.0, true, Some(Attached)),
                    linked("b", Some("2"), 0.0, true, Some(Attached)),
                    linked("c", Some("3"), 3.0, true, Some(Attached)),
                ],
                vec![(vec!["a", "b"], true, false), (vec!["c"], true, false)],
            ),
            (
                "on doors without apartment number: the units are not told apart",
                vec![
                    linked("a", None, 0.0, true, Some(Attached)),
                    linked("b", None, 5.0, true, Some(Attached)),
                ],
                vec![(vec!["a", "b"], false, true)],
            ),
            (
                "on the same door without apartment number",
                vec![
                    linked("a", None, 0.0, true, Some(Attached)),
                    linked("b", None, 0.0, true, Some(Attached)),
                ],
                vec![(vec!["a", "b"], false, false)],
            ),
            (
                "detached, not moved: a door each, on the same point",
                vec![
                    linked("a", Some("1"), 0.0, false, Some(Detached)),
                    linked("b", Some("2"), 0.0, false, Some(Detached)),
                ],
                vec![(vec!["a"], true, false), (vec!["b"], true, false)],
            ),
            (
                "detached, with several dwellings in a unit",
                vec![
                    linked("a", Some("1"), 0.0, false, Some(Detached)),
                    linked("a", Some("2"), 0.0, false, Some(Detached)),
                ],
                vec![(vec!["a"], true, false)],
            ),
            (
                "integrated, not moved",
                vec![
                    linked("a", Some("1"), 0.0, false, Some(Integrated)),
                    linked("b", Some("2"), 4.0, false, Some(Integrated)),
                ],
                vec![(vec!["a", "b"], false, false)],
            ),
            (
                "attached, not moved: doors to check",
                vec![
                    linked("a", Some("1"), 0.0, false, Some(Attached)),
                    linked("b", Some("2"), 0.0, false, Some(Attached)),
                ],
                vec![(vec!["a", "b"], false, true)],
            ),
            (
                "unknown physical link, not moved: doors to check",
                vec![
                    linked("a", Some("1"), 0.0, false, None),
                    linked("b", Some("2"), 0.0, false, None),
                ],
                vec![(vec!["a", "b"], false, true)],
            ),
            (
                "single unit: nothing to check",
                vec![linked("a", Some("1"), 0.0, false, Some(Attached))],
                vec![(vec!["a"], false, false)],
            ),
            (
                "not moved, behind the closest door of the building or in another one",
                vec![
                    linked("a", Some("1"), 0.0, true, Some(Integrated)),
                    linked("b", Some("2"), 8.0, true, Some(Integrated)),
                    linked("c", Some("3"), 6.0, false, Some(Integrated)),
                    linked("d", Some("4"), 30.0, false, Some(Integrated)),
                ],
                vec![
                    (vec!["a"], true, false),
                    (vec!["b", "c"], true, false),
                    (vec!["d"], false, false),
                ],
            ),
        ];
        for (description, addresses, expected) in cases {
            let mut merged = merge_building_units(addresses, &PrAddressDecisions::new());
            merged.sort_by(|a, b| a.id_provinc.cmp(&b.id_provinc));
            let doors: Vec<(Vec<&str>, bool, bool)> = merged
                .iter()
                .map(|address| {
                    let ids = address.unit_ids().collect();
                    (ids, address.is_door, address.doors_to_check)
                })
                .collect();
            assert_eq!(doors, expected, "{description}");
        }
    }

    #[test]
    fn test_merged_point() {
        // (description, whether the units a and b, 4 m apart, are on their door, unit with a decision, expected unit
        // of the address, its distance to the point of a, whether its point is on a door)
        let cases = [
            ("both on their door", [true, true], None, ("a", 0.0, true)),
            ("b on its door", [false, true], None, ("a", 4.0, true)),
            ("none on its door", [false, false], None, ("a", 0.0, false)),
            (
                "decision on b, a on its door",
                [true, false],
                Some("b"),
                ("b", 0.0, true),
            ),
        ];
        for (description, on_doors, decided, (id, north, on_door)) in cases {
            let mut units = vec![unit("a", None, 0.0), unit("b", None, 4.0)];
            for (unit, on_door) in units.iter_mut().zip(on_doors) {
                unit.entrance_aligned = on_door;
            }
            let decisions: PrAddressDecisions = units
                .iter()
                .filter(|unit| Some(unit.id_provinc.as_str()) == decided)
                .map(|unit| {
                    let key = (
                        unit.id_provinc.clone(),
                        unit.civic,
                        unit.street_name.clone(),
                    );
                    (key, no_action())
                })
                .collect();
            let merged = merge_building_units(units, &decisions);
            assert_eq!(merged.len(), 1, "{description}");
            let address = &merged[0];
            assert_eq!(
                (
                    address.id_provinc.as_str(),
                    address.lat,
                    is_on_door(address)
                ),
                (id, 45.0 + north * METER, on_door),
                "{description}"
            );
        }
    }

    #[test]
    fn test_closest_unit_point() {
        // The unit a is on its door, at an approximate point, not the unit b
        let mut units = vec![unit("a", None, 0.0), unit("b", None, 4.0)];
        units[0].entrance_aligned = true;
        let approximation = Some(Approximation {
            max_error_m: Some(30),
        });
        units[0].approximation = approximation;
        let address = merge_building_units(units, &PrAddressDecisions::new()).remove(0);
        let point = |north: f64| (-73.0, 45.0 + north * METER);
        // (description, OSM points, expected point, which is on its door when it is the one of a)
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
                (
                    expected,
                    expected == point(0.0),
                    approximation.filter(|_| expected == point(0.0))
                ),
                "{description}"
            );
        }
    }
}
