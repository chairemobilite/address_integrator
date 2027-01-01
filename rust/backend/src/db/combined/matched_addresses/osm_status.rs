//! Status in OSM of a combined address: whether OSM has it, on its point, with its whole address

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

use super::osm::{
    is_forced, osm_match, osm_tag_differences, OsmAddress, OsmDistance, OsmMatch,
    OsmTagDifferences, CHECK_POSTCODES, MAX_OTHER_SECTION_DISTANCE_M,
    UNMOVED_OSM_WARNING_DISTANCE_M,
};
use crate::db::combined::address_decisions::ForcedOsm;

/// A combined address and the OSM addresses it is compared with (see `compare_with_osm`)
pub(super) struct OsmComparison<'a> {
    /// `(lon, lat)` of the combined address
    pub(super) point: (f64, f64),
    /// Whether its combined street is complete. The streets are validated before the addresses: the OSM street of
    /// an incomplete combined street may lack its discriminator in its `official_name`
    pub(super) street_complete: bool,
    /// OSM addresses with its civic number on its street, those with its civic suffix in the housenumber for an
    /// address with a civic suffix
    pub(super) found: Option<&'a Vec<OsmAddress>>,
    /// The one of them accepted by hand for it, whatever its distance
    pub(super) accepted: Option<OsmDistance<'a>>,
    /// OSM addresses with its civic number on any section of its street (the street name without discriminator),
    /// none not to look for it on another section
    pub(super) on_any_section: Option<&'a Vec<OsmAddress>>,
    /// OSM addresses with its civic number on its street, whatever the hyphens of its name (see `spaced_key`): the
    /// elements having the same address as its OSM address, e.g. the points of interest behind its door
    pub(super) same_address: Option<&'a Vec<OsmAddress>>,
    /// Largest distance, in metres, of its OSM address on its point
    pub(super) tolerance: f64,
    /// A civic number of an expanded range with one of its civic numbers on the point, or an address of a unit on
    /// several streets with one of its addresses on the point: the property registry has a single point for them,
    /// the others being split on their own points in OSM
    pub(super) unit_on_point: bool,
    /// Its OSM address is at the right place, decided by hand (see `AddressAction::ConfirmOsmPlace`): accepted whatever its
    /// distance, even several times in OSM or on another section of its street
    pub(super) place_confirmed: bool,
    /// On its RQA point, not moved by hand on its door: the RQA points are not on the doors
    pub(super) on_rqa_point: bool,
    /// OSM address accepted as it is by hand for it (see `AddressAction::ForceOsm`)
    pub(super) forced_osm: Option<&'a ForcedOsm>,
    /// Its postal codes, with a space
    pub(super) postal_codes: &'a [String],
    /// Without postal code, decided by hand (see `AddressAction::NoPostalCode`): its `addr:postcode` is not checked
    pub(super) has_no_postal_code: bool,
    /// Its accepted city names (see `osm_cities`)
    pub(super) cities: &'a [String],
    /// Its former municipality, its `addr:suburb` in OSM, none outside the former municipalities
    pub(super) suburb: Option<&'a str>,
    /// Its borough, its `addr:borough` in OSM, none outside the boroughs
    pub(super) borough: Option<&'a str>,
}

/// Status in OSM of a combined address, the `osm` property of its feature: the first of these which applies
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::db::combined) enum OsmStatus {
    /// Its combined street is incomplete: the address is not compared with OSM
    #[serde(rename = "rue_a_valider")]
    StreetToValidate,
    /// Several OSM points have the address, without entrance
    #[serde(rename = "doublon_osm")]
    Duplicates,
    /// On its point (within the tolerance, accepted or confirmed by hand, or a civic number of a range or an address of a unit on
    /// several streets on the point), with the whole address
    #[serde(rename = "presente")]
    Present,
    /// On its point, with a street name to correct or differences of its address tags, or of those of
    /// another door with its address (see `osm_tag_differences`)
    #[serde(rename = "a_completer")]
    ToComplete,
    /// Farther than the tolerance
    #[serde(rename = "a_corriger")]
    ToCorrect,
    /// In OSM only on another section of its street within `MAX_OTHER_SECTION_DISTANCE_M`: its OSM street has
    /// another discriminator in its `official_name`, to check before adding the address again
    #[serde(rename = "autre_section")]
    OtherSection,
    /// Not in OSM
    #[serde(rename = "absente")]
    Absent,
}

/// A combined address compared with OSM, see `compare_with_osm`
pub(super) struct ComparedAddress<'a> {
    pub(super) status: OsmStatus,
    /// Its OSM address, none for `StreetToValidate`, `Duplicates` and `Absent`
    pub(super) address: Option<OsmDistance<'a>>,
    /// Ids of the OSM points with the address, without entrance: to correct in OSM
    duplicate_ids: Vec<&'a String>,
    /// Differences of the address tags of its OSM address
    differences: OsmTagDifferences<'a>,
    /// Whether some of the tags missing from its OSM address, or from another door with its address, have a known
    /// value (see `has_tags_to_add`)
    tags_to_add: bool,
    /// Its OSM address far from its RQA point not moved on its door: to check
    to_check: bool,
    /// Its OSM address which differs from it, or to check, accepted as it is by hand, while unchanged in OSM: in
    /// OSM whatever its differences, except the tags to add
    forced: bool,
    /// The other OSM elements with its address whose address tags differ from it, see `other_elements`
    others: Vec<OtherElement<'a>>,
}

/// OSM element with the address of a combined address, besides its OSM address
struct OtherElement<'a> {
    osm: &'a OsmAddress,
    differences: OsmTagDifferences<'a>,
    /// Its `addr:street`, when it is not the one of the OSM address: one of the two is to correct in OSM
    other_street: Option<&'a String>,
}

impl OtherElement<'_> {
    /// Its id and tag differences, with the properties of the feature of a combined address (see
    /// `ComparedAddress::set_properties`), and its `addr:street` to correct
    fn properties(&self) -> Value {
        let differences = &self.differences;
        json!({
            "osm_id": self.osm.osm_id,
            "osm_entree": self.osm.entrance,
            "osm_tags_manquants": (!differences.missing.is_empty()).then_some(&differences.missing),
            "osm_code_postal": differences.other_postcode,
            "osm_ville": differences.other_city.as_ref().map(|other| other.city),
            "osm_ancienne_municipalite": differences.other_suburb,
            "osm_arrondissement": differences.other_borough,
            "addr_street": self.other_street,
        })
    }
}

impl<'a> ComparedAddress<'a> {
    /// The OSM address when the combined address is on its point, not when it is to correct
    pub(super) fn on_point(&self) -> Option<OsmDistance<'a>> {
        address_on_point(self.status, self.address)
    }

    /// Sets the OSM properties of the feature of the combined address: `osm` (`presente` for an OSM address
    /// accepted as it is, `a_completer` when it has tags to add, its status being then in `osm_force`), the id, type,
    /// entrance, distance and tag differences of its OSM address, whether it has tags to add (`osm_tags_a_ajouter`),
    /// the duplicates (`osm_doublons`), whether it is to check (`osm_a_verifier`), the street name to correct
    /// (`osm_nom_rue_different`) and the other elements with its address to complete or correct
    /// (`osm_autres_elements`)
    ///
    /// * `feature` - GeoJSON feature of the combined address
    pub(super) fn set_properties(&self, feature: &mut Value) {
        let differences = &self.differences;
        let properties = &mut feature["properties"];
        properties["osm"] = json!(match (self.forced, self.tags_to_add) {
            (true, true) => OsmStatus::ToComplete,
            (true, false) => OsmStatus::Present,
            (false, _) => self.status,
        });
        properties["osm_force"] = json!(self.forced.then_some(self.status));
        properties["osm_id"] = json!(self.address.map(|(osm, _)| &osm.osm_id));
        properties["osm_type"] = json!(self.address.map(|(osm, _)| &osm.element_type));
        properties["osm_entree"] = json!(self.address.map(|(osm, _)| osm.entrance));
        properties["osm_doublons"] =
            json!((!self.duplicate_ids.is_empty()).then_some(&self.duplicate_ids));
        properties["distance_osm_m"] = json!(self
            .address
            .map(|(_, distance)| (distance * 10.0).round() / 10.0));
        properties["osm_tags_manquants"] =
            json!((!differences.missing.is_empty()).then_some(&differences.missing));
        properties["osm_tags_a_ajouter"] = json!(self.tags_to_add);
        properties["osm_code_postal"] = json!(differences.other_postcode);
        properties["osm_ville"] = json!(differences.other_city.as_ref().map(|other| other.city));
        properties["osm_ville_corrigee"] = json!(differences
            .other_city
            .as_ref()
            .and_then(|other| other.typo_of));
        properties["osm_ancienne_municipalite"] = json!(differences.other_suburb);
        properties["osm_arrondissement"] = json!(differences.other_borough);
        properties["osm_a_verifier"] = json!(self.to_check && !self.forced);
        properties["osm_nom_rue_different"] = street_in_other_case(self.address);
        let others: Vec<Value> = self.others.iter().map(OtherElement::properties).collect();
        properties["osm_autres_elements"] = json!((!others.is_empty()).then_some(others));
    }
}

/// The OSM address of a combined address when it is on its point
fn address_on_point(status: OsmStatus, address: Option<OsmDistance>) -> Option<OsmDistance> {
    address.filter(|_| matches!(status, OsmStatus::Present | OsmStatus::ToComplete))
}

/// `addr:street` of the OSM address of a combined address and name of the closest OSM street with this name in
/// another case, when it is closer than the streets with exactly its `addr:street` (see
/// `OsmAddress::street_in_other_case`): `{ "addr_street": ..., "rue": ... }`, null otherwise
fn street_in_other_case(in_osm: Option<OsmDistance>) -> Value {
    let names = in_osm.and_then(|(osm, _)| osm.street_in_other_case.as_ref());
    json!(names.map(|(addr_street, street)| json!({ "addr_street": addr_street, "rue": street })))
}

/// Whether some of the missing address tags of the OSM address of a combined address have a known value: a tag of
/// which the combined address has no value, e.g. without RQA postal code, cannot be added
fn has_tags_to_add(differences: &OsmTagDifferences, comparison: &OsmComparison) -> bool {
    differences.missing.iter().any(|tag| match *tag {
        "addr:postcode" => !comparison.postal_codes.is_empty(),
        "addr:city" => !comparison.cities.is_empty(),
        "addr:suburb" => comparison.suburb.is_some(),
        _ => comparison.borough.is_some(),
    })
}

/// The OSM elements with the same address as the OSM address `matched` of a combined address, whose address tags
/// differ from the combined address: `osm_match` keeps a single element, e.g. the door, not the points of interest
/// with its address. An element with several units has one OSM address per unit, with the same tags.
///
/// * `same_address` - See `OsmComparison::same_address`
/// * `tag_differences` - Differences of the address tags of an OSM address with the combined address
fn other_elements<'a>(
    matched: &'a OsmAddress,
    same_address: Option<&'a Vec<OsmAddress>>,
    tag_differences: impl Fn(&'a OsmAddress) -> OsmTagDifferences<'a>,
) -> Vec<OtherElement<'a>> {
    let mut seen = HashSet::from([&matched.osm_id]);
    same_address
        .into_iter()
        .flatten()
        .filter(|osm| seen.insert(&osm.osm_id))
        .map(|osm| OtherElement {
            osm,
            differences: tag_differences(osm),
            other_street: (osm.street != matched.street).then_some(&osm.street),
        })
        .filter(|other| !other.differences.is_empty())
        .collect()
}

/// A combined address compared with the OSM addresses with its civic number on its street: its status in OSM (see
/// `OsmStatus`), its OSM address, whether this one is to check or accepted as it is by hand, and, when it is on its
/// point or accepted, the other OSM elements with the address
pub(super) fn compare_with_osm<'a>(comparison: &OsmComparison<'a>) -> ComparedAddress<'a> {
    let matched = comparison
        .street_complete
        .then(|| {
            comparison
                .accepted
                .map(OsmMatch::Found)
                .or_else(|| osm_match(comparison.found, comparison.point))
        })
        .flatten();
    let on_other_section = || {
        osm_match(comparison.on_any_section, comparison.point)
            .map(|other| other.closest())
            .filter(|(_, distance)| *distance <= MAX_OTHER_SECTION_DISTANCE_M)
    };
    let matched = if comparison.street_complete && comparison.place_confirmed {
        matched
            .map(|found| found.closest())
            .or_else(on_other_section)
            .map(OsmMatch::Found)
    } else {
        matched
    };
    let tag_differences = |osm: &'a OsmAddress| {
        osm_tag_differences(
            osm,
            comparison.postal_codes,
            comparison.cities,
            comparison.suburb,
            comparison.borough,
            CHECK_POSTCODES && !comparison.has_no_postal_code,
        )
    };
    let is_on_point = |(_, distance): OsmDistance| {
        comparison.accepted.is_some()
            || comparison.unit_on_point
            || comparison.place_confirmed
            || distance <= comparison.tolerance
    };
    let mut duplicate_ids: Vec<&String> = Vec::new();
    let (status, address) = match matched {
        _ if !comparison.street_complete => (OsmStatus::StreetToValidate, None),
        Some(OsmMatch::Duplicates(duplicates)) => {
            duplicate_ids = duplicates.iter().map(|(osm, _)| &osm.osm_id).collect();
            (OsmStatus::Duplicates, None)
        }
        Some(OsmMatch::Found(found))
            if is_on_point(found)
                && found.0.street_in_other_case.is_none()
                && tag_differences(found.0).is_empty() =>
        {
            (OsmStatus::Present, Some(found))
        }
        Some(OsmMatch::Found(found)) if is_on_point(found) => (OsmStatus::ToComplete, Some(found)),
        Some(OsmMatch::Found(found)) => (OsmStatus::ToCorrect, Some(found)),
        None => match on_other_section() {
            Some(other) => (OsmStatus::OtherSection, Some(other)),
            None => (OsmStatus::Absent, None),
        },
    };
    let to_check = comparison.on_rqa_point
        && !comparison.place_confirmed
        && address_on_point(status, address)
            .is_some_and(|(_, distance)| distance > UNMOVED_OSM_WARNING_DISTANCE_M);
    let mut others = address
        .map(|(osm, _)| other_elements(osm, comparison.same_address, tag_differences))
        .unwrap_or_default();
    // A large building has several doors with its address: each one must have the whole address
    let status = match status {
        OsmStatus::Present if others.iter().any(|other| other.osm.entrance) => {
            OsmStatus::ToComplete
        }
        _ => status,
    };
    let forced = (status != OsmStatus::Present || to_check)
        && address.is_some_and(|(osm, _)| is_forced(osm, comparison.forced_osm));
    if !forced && address_on_point(status, address).is_none() {
        others.clear();
    }
    let differences = address
        .map(|(osm, _)| tag_differences(osm))
        .unwrap_or_default();
    ComparedAddress {
        status,
        address,
        duplicate_ids,
        tags_to_add: has_tags_to_add(&differences, comparison)
            || others
                .iter()
                .any(|other| other.osm.entrance && has_tags_to_add(&other.differences, comparison)),
        differences,
        to_check,
        forced,
        others,
    }
}

#[cfg(test)]
mod tests {
    use super::super::osm::{with_distance, MAX_OSM_DISTANCE_M, MAX_UNMOVED_OSM_DISTANCE_M};
    use super::*;

    /// `(lon, lat)` of the combined address of the tests
    const POINT: (f64, f64) = (-61.0, 47.0);
    /// Metres per degree of latitude, with the Earth radius of `distance_meters`
    const METRES_PER_DEGREE: f64 = 111_195.0;

    /// OSM address with a city, `metres` north of `POINT`
    fn osm_address(osm_id: &str, metres: f64) -> OsmAddress {
        OsmAddress {
            osm_id: osm_id.to_string(),
            element_type: "node".to_string(),
            entrance: false,
            unit: None,
            street: "Chemin du Quai".to_string(),
            postcode: Some("G4T 1A1".to_string()),
            city: Some("Fatima".to_string()),
            suburb: None,
            borough: None,
            lon: POINT.0,
            lat: POINT.1 + metres / METRES_PER_DEGREE,
            version: "v1".to_string(),
            street_in_other_case: None,
        }
    }

    /// Comparison of a combined address on a complete street with the OSM addresses `found`, within
    /// `MAX_OSM_DISTANCE_M`
    fn comparison(found: Option<&Vec<OsmAddress>>) -> OsmComparison<'_> {
        OsmComparison {
            point: POINT,
            street_complete: true,
            found,
            accepted: None,
            on_any_section: None,
            same_address: None,
            tolerance: MAX_OSM_DISTANCE_M,
            unit_on_point: false,
            place_confirmed: false,
            on_rqa_point: false,
            forced_osm: None,
            postal_codes: &[],
            has_no_postal_code: false,
            cities: &[],
            suburb: None,
            borough: None,
        }
    }

    struct Case<'a> {
        description: &'static str,
        comparison: OsmComparison<'a>,
        /// Expected `osm` property
        osm: &'static str,
        /// Expected `osm_force` property
        osm_force: Option<&'static str>,
        /// Expected `osm_id` property
        osm_id: Option<&'static str>,
        /// Whether the combined address is expected on the point of its OSM address
        on_point: bool,
        /// Expected `osm_a_verifier` property
        to_check: bool,
    }

    #[test]
    fn test_compare_with_osm() {
        let near = vec![osm_address("node/1", 1.0)];
        let far = vec![osm_address("node/1", 10.0)];
        let on_rqa_point = vec![osm_address("node/1", 60.0)];
        let other_section = vec![osm_address("node/2", 100.0)];
        let far_section = vec![osm_address("node/2", 300.0)];
        let without_city = vec![OsmAddress {
            city: None,
            ..osm_address("node/1", 1.0)
        }];
        let other_case = vec![OsmAddress {
            street_in_other_case: Some((
                "Chemin du Quai".to_string(),
                "Chemin du quai".to_string(),
            )),
            ..osm_address("node/1", 1.0)
        }];
        let forced = |version: &str| ForcedOsm {
            osm_id: "node/1".to_string(),
            version: version.to_string(),
        };
        let (unchanged, changed) = (forced("v1"), forced("v0"));
        let cases = [
            Case {
                description: "incomplete street",
                comparison: OsmComparison {
                    street_complete: false,
                    ..comparison(Some(&near))
                },
                osm: "rue_a_valider",
                osm_force: None,
                osm_id: None,
                on_point: false,
                to_check: false,
            },
            Case {
                description: "on its point, with the whole address",
                comparison: comparison(Some(&near)),
                osm: "presente",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "city missing",
                comparison: comparison(Some(&without_city)),
                osm: "a_completer",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "street name in another case",
                comparison: comparison(Some(&other_case)),
                osm: "a_completer",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "farther than the tolerance",
                comparison: comparison(Some(&far)),
                osm: "a_corriger",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: false,
                to_check: false,
            },
            Case {
                description: "farther than the tolerance, accepted by hand",
                comparison: OsmComparison {
                    accepted: Some(with_distance(&far[0], POINT)),
                    ..comparison(Some(&far))
                },
                osm: "presente",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "farther than the tolerance, civic number of a range on the point",
                comparison: OsmComparison {
                    unit_on_point: true,
                    ..comparison(Some(&far))
                },
                osm: "presente",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "farther than the tolerance, accepted as it is",
                comparison: OsmComparison {
                    forced_osm: Some(&unchanged),
                    ..comparison(Some(&far))
                },
                osm: "presente",
                osm_force: Some("a_corriger"),
                osm_id: Some("node/1"),
                on_point: false,
                to_check: false,
            },
            Case {
                description: "accepted as it is, changed in OSM since",
                comparison: OsmComparison {
                    forced_osm: Some(&changed),
                    ..comparison(Some(&far))
                },
                osm: "a_corriger",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: false,
                to_check: false,
            },
            Case {
                description: "with the whole address, accepted as it is: nothing to accept",
                comparison: OsmComparison {
                    forced_osm: Some(&unchanged),
                    ..comparison(Some(&near))
                },
                osm: "presente",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "far from its RQA point not moved on its door",
                comparison: OsmComparison {
                    tolerance: MAX_UNMOVED_OSM_DISTANCE_M,
                    on_rqa_point: true,
                    ..comparison(Some(&on_rqa_point))
                },
                osm: "presente",
                osm_force: None,
                osm_id: Some("node/1"),
                on_point: true,
                to_check: true,
            },
            Case {
                description: "far from its RQA point, accepted as it is",
                comparison: OsmComparison {
                    tolerance: MAX_UNMOVED_OSM_DISTANCE_M,
                    on_rqa_point: true,
                    forced_osm: Some(&unchanged),
                    ..comparison(Some(&on_rqa_point))
                },
                osm: "presente",
                osm_force: Some("presente"),
                osm_id: Some("node/1"),
                on_point: true,
                to_check: false,
            },
            Case {
                description: "only on another section of the street",
                comparison: OsmComparison {
                    on_any_section: Some(&other_section),
                    ..comparison(None)
                },
                osm: "autre_section",
                osm_force: None,
                osm_id: Some("node/2"),
                on_point: false,
                to_check: false,
            },
            Case {
                description: "on another section farther than MAX_OTHER_SECTION_DISTANCE_M",
                comparison: OsmComparison {
                    on_any_section: Some(&far_section),
                    ..comparison(None)
                },
                osm: "absente",
                osm_force: None,
                osm_id: None,
                on_point: false,
                to_check: false,
            },
            Case {
                description: "not in OSM",
                comparison: comparison(None),
                osm: "absente",
                osm_force: None,
                osm_id: None,
                on_point: false,
                to_check: false,
            },
        ];
        for case in cases {
            let status = compare_with_osm(&case.comparison);
            let mut feature = json!({ "properties": {} });
            status.set_properties(&mut feature);
            let properties = &feature["properties"];
            let label = case.description;
            assert_eq!(properties["osm"], json!(case.osm), "{label}");
            assert_eq!(properties["osm_force"], json!(case.osm_force), "{label}");
            assert_eq!(properties["osm_id"], json!(case.osm_id), "{label}");
            assert_eq!(
                properties["osm_a_verifier"],
                json!(case.to_check),
                "{label}"
            );
            assert_eq!(status.on_point().is_some(), case.on_point, "{label}");
        }
    }

    #[test]
    fn test_compare_with_osm_duplicates() {
        let duplicates = vec![osm_address("node/1", 1.0), osm_address("node/2", 2.0)];
        let status = compare_with_osm(&comparison(Some(&duplicates)));
        let mut feature = json!({ "properties": {} });
        status.set_properties(&mut feature);
        let properties = &feature["properties"];
        assert_eq!(properties["osm"], json!("doublon_osm"));
        assert_eq!(properties["osm_id"], json!(null));
        assert_eq!(properties["osm_doublons"], json!(["node/1", "node/2"]));
    }

    #[test]
    fn test_compare_with_osm_confirmed_place() {
        let far = vec![osm_address("node/1", 600.0)];
        let without_city = vec![OsmAddress {
            city: None,
            ..osm_address("node/1", 600.0)
        }];
        let duplicates = vec![osm_address("node/1", 600.0), osm_address("node/2", 700.0)];
        let other_section = vec![osm_address("node/1", 100.0)];
        let (none, present) = (
            (OsmStatus::Absent, None),
            (OsmStatus::Present, Some("node/1")),
        );
        let found = |found| comparison(Some(found));
        let on_other_section = OsmComparison {
            on_any_section: Some(&other_section),
            ..comparison(None)
        };
        // (description, comparison, expected status and OSM address)
        let cases = [
            ("far", found(&far), present),
            (
                "far, with tags to add",
                found(&without_city),
                (OsmStatus::ToComplete, Some("node/1")),
            ),
            ("several times in OSM", found(&duplicates), present),
            (
                "on another section of its street",
                on_other_section,
                present,
            ),
            ("not in OSM", comparison(None), none),
        ];
        for (description, comparison, expected) in cases {
            let compared = compare_with_osm(&OsmComparison {
                place_confirmed: true,
                on_rqa_point: true,
                ..comparison
            });
            let osm_id = compared.address.map(|(osm, _)| osm.osm_id.as_str());
            assert_eq!((compared.status, osm_id), expected, "{description}");
            assert!(!compared.to_check, "{description}");
        }
    }

    #[test]
    fn test_compare_with_osm_without_postal_code() {
        // (postal code in OSM, whether it is decided that the address has none, expected `osm`)
        let cases = [
            (None, false, "a_completer"),
            (None, true, "presente"),
            (Some("G4T 1A1"), true, "presente"),
        ];
        for (postcode, has_no_postal_code, expected) in cases {
            let in_osm = vec![OsmAddress {
                postcode: postcode.map(str::to_string),
                ..osm_address("node/1", 1.0)
            }];
            let status = compare_with_osm(&OsmComparison {
                has_no_postal_code,
                ..comparison(Some(&in_osm))
            });
            let mut feature = json!({ "properties": {} });
            status.set_properties(&mut feature);
            assert_eq!(
                feature["properties"]["osm"], expected,
                "{postcode:?}, {has_no_postal_code}"
            );
        }
    }

    #[test]
    fn test_forced_with_missing_tags() {
        let (codes, cities) = (["G4T 1A1".to_string()], ["Fatima".to_string()]);
        let forced = ForcedOsm {
            osm_id: "node/1".to_string(),
            version: "v1".to_string(),
        };
        let without_postcode = |metres: f64| OsmAddress {
            postcode: None,
            ..osm_address("node/1", metres)
        };
        // (description, OSM address accepted as it is, postal codes and city names of the combined address,
        // expected `osm`, `osm_force` and `osm_tags_a_ajouter`)
        type Case<'a> = (
            &'a str,
            OsmAddress,
            &'a [String],
            &'a [String],
            (&'a str, &'a str, bool),
        );
        let cases: [Case; 6] = [
            (
                "postal code missing",
                without_postcode(1.0),
                &codes,
                &cities,
                ("a_completer", "a_completer", true),
            ),
            (
                "postal code missing, too far",
                without_postcode(10.0),
                &codes,
                &cities,
                ("a_completer", "a_corriger", true),
            ),
            (
                "postal code missing, the combined address having none",
                without_postcode(1.0),
                &[],
                &cities,
                ("presente", "a_completer", false),
            ),
            (
                "city missing",
                OsmAddress {
                    city: None,
                    ..osm_address("node/1", 1.0)
                },
                &codes,
                &cities,
                ("a_completer", "a_completer", true),
            ),
            (
                "city missing, the combined address having none",
                OsmAddress {
                    city: None,
                    ..osm_address("node/1", 1.0)
                },
                &codes,
                &[],
                ("presente", "a_completer", false),
            ),
            (
                "another city, no missing tag",
                OsmAddress {
                    city: Some("Bassin".to_string()),
                    ..osm_address("node/1", 1.0)
                },
                &codes,
                &cities,
                ("presente", "a_completer", false),
            ),
        ];
        for (description, osm, postal_codes, cities, (status, osm_force, to_add)) in cases {
            let found = vec![osm];
            let compared = compare_with_osm(&OsmComparison {
                postal_codes,
                cities,
                forced_osm: Some(&forced),
                ..comparison(Some(&found))
            });
            let mut feature = json!({ "properties": {} });
            compared.set_properties(&mut feature);
            let properties = &feature["properties"];
            assert_eq!(
                (
                    &properties["osm"],
                    &properties["osm_force"],
                    &properties["osm_tags_a_ajouter"]
                ),
                (&json!(status), &json!(osm_force), &json!(to_add)),
                "{description}"
            );
        }
    }

    #[test]
    fn test_other_elements() {
        let without_postcode = |osm_id: &str, metres: f64| OsmAddress {
            postcode: None,
            ..osm_address(osm_id, metres)
        };
        let far = vec![osm_address("node/1", 10.0)];
        let near = vec![osm_address("node/1", 1.0)];
        let forced = ForcedOsm {
            osm_id: "node/1".to_string(),
            version: "v1".to_string(),
        };
        // (description, comparison, OSM addresses with the same address, expected `osm_autres_elements`)
        let cases = [
            (
                "point of interest without postal code, at any distance",
                comparison(Some(&near)),
                vec![
                    osm_address("node/1", 1.0),
                    without_postcode("node/2", 200.0),
                ],
                json!([{
                    "osm_id": "node/2",
                    "osm_entree": false,
                    "osm_tags_manquants": ["addr:postcode"],
                    "osm_code_postal": null,
                    "osm_ville": null,
                    "osm_ancienne_municipalite": null,
                    "osm_arrondissement": null,
                    "addr_street": null,
                }]),
            ),
            (
                "one element with several units, on a street written another way, in another city",
                comparison(Some(&near)),
                ["1", "2"]
                    .map(|unit| OsmAddress {
                        unit: Some(unit.to_string()),
                        street: "Chemin-du-Quai".to_string(),
                        city: Some("Bassin".to_string()),
                        ..osm_address("node/2", 1.0)
                    })
                    .to_vec(),
                json!([{
                    "osm_id": "node/2",
                    "osm_entree": false,
                    "osm_tags_manquants": null,
                    "osm_code_postal": null,
                    "osm_ville": "Bassin",
                    "osm_ancienne_municipalite": null,
                    "osm_arrondissement": null,
                    "addr_street": "Chemin-du-Quai",
                }]),
            ),
            (
                "point of interest with the whole address",
                comparison(Some(&near)),
                vec![osm_address("node/2", 1.0)],
                json!(null),
            ),
            (
                "only the OSM address itself without postal code",
                comparison(Some(&near)),
                vec![without_postcode("node/1", 1.0)],
                json!(null),
            ),
            (
                "OSM address farther than the tolerance",
                comparison(Some(&far)),
                vec![without_postcode("node/2", 1.0)],
                json!(null),
            ),
            (
                "OSM address farther than the tolerance, accepted as it is by hand",
                OsmComparison {
                    forced_osm: Some(&forced),
                    ..comparison(Some(&far))
                },
                vec![without_postcode("node/2", 1.0)],
                json!([{
                    "osm_id": "node/2",
                    "osm_entree": false,
                    "osm_tags_manquants": ["addr:postcode"],
                    "osm_code_postal": null,
                    "osm_ville": null,
                    "osm_ancienne_municipalite": null,
                    "osm_arrondissement": null,
                    "addr_street": null,
                }]),
            ),
            (
                "not in OSM",
                comparison(None),
                vec![without_postcode("node/2", 1.0)],
                json!(null),
            ),
        ];
        let cities = ["Fatima".to_string()];
        for (description, comparison, same_address, expected) in cases {
            let status = compare_with_osm(&OsmComparison {
                same_address: Some(&same_address),
                cities: &cities,
                ..comparison
            });
            let mut feature = json!({ "properties": {} });
            status.set_properties(&mut feature);
            assert_eq!(
                feature["properties"]["osm_autres_elements"], expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_doors_with_the_address() {
        let codes = ["G4T 1A1".to_string()];
        let cities = ["Fatima".to_string()];
        let forced = ForcedOsm {
            osm_id: "node/1".to_string(),
            version: "v1".to_string(),
        };
        let door = |osm_id: &str, postcode: Option<&str>, city: &str| OsmAddress {
            entrance: true,
            postcode: postcode.map(str::to_string),
            city: Some(city.to_string()),
            ..osm_address(osm_id, 60.0)
        };
        let point_of_interest = OsmAddress {
            entrance: false,
            ..door("node/2", None, "Fatima")
        };
        // (description, distance of the closest door, other element with the address, closest door accepted as it is,
        // expected `osm`, `osm_force` and `osm_tags_a_ajouter`)
        let cases = [
            (
                "each door with the whole address",
                1.0,
                door("node/2", Some("G4T 1A1"), "Fatima"),
                false,
                ("presente", None, false),
            ),
            (
                "postal code missing on the other door",
                1.0,
                door("node/2", None, "Fatima"),
                false,
                ("a_completer", None, true),
            ),
            (
                "another city on the other door",
                1.0,
                door("node/2", Some("G4T 1A1"), "Bassin"),
                false,
                ("a_completer", None, false),
            ),
            (
                "postal code missing on a point of interest",
                1.0,
                point_of_interest,
                false,
                ("presente", None, false),
            ),
            (
                "another city on the other door, accepted",
                1.0,
                door("node/2", Some("G4T 1A1"), "Bassin"),
                true,
                ("presente", Some("a_completer"), false),
            ),
            (
                "postal code missing on the other door, accepted",
                1.0,
                door("node/2", None, "Fatima"),
                true,
                ("a_completer", Some("a_completer"), true),
            ),
            (
                "closest door too far: its point first",
                10.0,
                door("node/2", None, "Fatima"),
                false,
                ("a_corriger", None, false),
            ),
        ];
        for (description, metres, other, is_accepted, (status, osm_force, to_add)) in cases {
            let closest = OsmAddress {
                entrance: true,
                ..osm_address("node/1", metres)
            };
            let found = vec![closest, other];
            let compared = compare_with_osm(&OsmComparison {
                same_address: Some(&found),
                postal_codes: &codes,
                cities: &cities,
                forced_osm: is_accepted.then_some(&forced),
                ..comparison(Some(&found))
            });
            let mut feature = json!({ "properties": {} });
            compared.set_properties(&mut feature);
            let properties = &feature["properties"];
            assert_eq!(
                (
                    &properties["osm"],
                    &properties["osm_force"],
                    &properties["osm_tags_a_ajouter"]
                ),
                (&json!(status), &json!(osm_force), &json!(to_add)),
                "{description}"
            );
        }
    }

    #[test]
    fn test_osm_status_properties() {
        let cities = ["Fatima".to_string()];
        let found = vec![OsmAddress {
            city: Some("Fatimma".to_string()),
            suburb: Some("Pont-Viau".to_string()),
            borough: Some("Verdun".to_string()),
            street_in_other_case: Some((
                "Chemin du Quai".to_string(),
                "Chemin du quai".to_string(),
            )),
            ..osm_address("node/1", 1.0)
        }];
        let status = compare_with_osm(&OsmComparison {
            cities: &cities,
            suburb: Some("Chomedey"),
            borough: Some("LaSalle"),
            ..comparison(Some(&found))
        });
        let mut feature = json!({ "properties": { "numero": 7 } });
        status.set_properties(&mut feature);
        assert_eq!(
            feature["properties"],
            json!({
                "numero": 7,
                "osm": "a_completer",
                "osm_force": null,
                "osm_id": "node/1",
                "osm_type": "node",
                "osm_entree": false,
                "osm_doublons": null,
                "distance_osm_m": 1.0,
                "osm_tags_manquants": null,
                "osm_tags_a_ajouter": false,
                "osm_code_postal": null,
                "osm_ville": "Fatimma",
                "osm_ville_corrigee": "Fatima",
                "osm_ancienne_municipalite": "Pont-Viau",
                "osm_arrondissement": "Verdun",
                "osm_a_verifier": false,
                "osm_nom_rue_different": { "addr_street": "Chemin du Quai", "rue": "Chemin du quai" },
                "osm_autres_elements": null,
            })
        );
    }
}
