//! Status in OSM of a combined address: whether OSM has it, on its point, with its whole address

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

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
    /// Largest distance, in metres, of its OSM address on its point
    pub(super) tolerance: f64,
    /// A civic number of an expanded range with one of its civic numbers on the point: the property registry has
    /// a single point for the range, the others being split on their own points in OSM
    pub(super) range_on_point: bool,
    /// Whether none of the OSM addresses has some of its units, or its address without unit
    pub(super) units_missing: bool,
    /// On its RQA point, not moved by hand on its door: the RQA points are not on the doors
    pub(super) on_rqa_point: bool,
    /// OSM address accepted as it is by hand for it (see `AddressAction::ForceOsm`)
    pub(super) forced_osm: Option<&'a ForcedOsm>,
    /// Its postal codes, with a space
    pub(super) postal_codes: &'a [String],
    /// Its accepted city names (see `osm_cities`)
    pub(super) cities: &'a [String],
    /// Its former municipality, its `addr:suburb` in OSM, none outside the former municipalities
    pub(super) suburb: Option<&'a str>,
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
    /// On its point (within the tolerance, accepted by hand, or a civic number of a range on the point), with the
    /// whole address
    #[serde(rename = "presente")]
    Present,
    /// On its point, with units missing, a street name to correct or differences of its address tags (see
    /// `osm_tag_differences`)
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
    /// Its OSM address far from its RQA point not moved on its door: to check
    to_check: bool,
    /// Its OSM address which differs from it, or to check, accepted as it is by hand, while unchanged in OSM: in
    /// OSM whatever its differences
    forced: bool,
}

impl<'a> ComparedAddress<'a> {
    /// The OSM address when the combined address is on its point, not when it is to correct
    pub(super) fn on_point(&self) -> Option<OsmDistance<'a>> {
        address_on_point(self.status, self.address)
    }

    /// Sets the OSM properties of the feature of the combined address: `osm` (`presente` for an OSM address
    /// accepted as it is, its status being then in `osm_force`), the id, type, entrance, distance and tag
    /// differences of its OSM address, the duplicates (`osm_doublons`), whether it is to check (`osm_a_verifier`)
    /// and the street name to correct (`osm_nom_rue_different`)
    ///
    /// * `feature` - GeoJSON feature of the combined address
    pub(super) fn set_properties(&self, feature: &mut Value) {
        let differences = &self.differences;
        let properties = &mut feature["properties"];
        properties["osm"] = json!(if self.forced {
            OsmStatus::Present
        } else {
            self.status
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
        properties["osm_code_postal"] = json!(differences.other_postcode);
        properties["osm_ville"] = json!(differences.other_city.as_ref().map(|other| other.city));
        properties["osm_ville_corrigee"] = json!(differences
            .other_city
            .as_ref()
            .and_then(|other| other.typo_of));
        properties["osm_ancienne_municipalite"] = json!(differences.other_suburb);
        properties["osm_a_verifier"] = json!(self.to_check && !self.forced);
        properties["osm_nom_rue_different"] = street_in_other_case(self.address);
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

/// A combined address compared with the OSM addresses with its civic number on its street: its status in OSM (see
/// `OsmStatus`), its OSM address, and whether this one is to check or accepted as it is by hand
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
    let tag_differences = |osm: &'a OsmAddress| {
        osm_tag_differences(
            osm,
            comparison.postal_codes,
            comparison.cities,
            comparison.suburb,
            CHECK_POSTCODES,
        )
    };
    let is_on_point = |(_, distance): OsmDistance| {
        comparison.accepted.is_some()
            || comparison.range_on_point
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
                && !comparison.units_missing
                && found.0.street_in_other_case.is_none()
                && tag_differences(found.0).is_empty() =>
        {
            (OsmStatus::Present, Some(found))
        }
        Some(OsmMatch::Found(found)) if is_on_point(found) => (OsmStatus::ToComplete, Some(found)),
        Some(OsmMatch::Found(found)) => (OsmStatus::ToCorrect, Some(found)),
        None => {
            let on_other_section = osm_match(comparison.on_any_section, comparison.point)
                .map(|other| other.closest())
                .filter(|(_, distance)| *distance <= MAX_OTHER_SECTION_DISTANCE_M);
            match on_other_section {
                Some(other) => (OsmStatus::OtherSection, Some(other)),
                None => (OsmStatus::Absent, None),
            }
        }
    };
    let to_check = comparison.on_rqa_point
        && address_on_point(status, address)
            .is_some_and(|(_, distance)| distance > UNMOVED_OSM_WARNING_DISTANCE_M);
    ComparedAddress {
        status,
        address,
        duplicate_ids,
        differences: address
            .map(|(osm, _)| tag_differences(osm))
            .unwrap_or_default(),
        to_check,
        forced: (status != OsmStatus::Present || to_check)
            && address.is_some_and(|(osm, _)| is_forced(osm, comparison.forced_osm)),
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
            postcode: Some("G4T 1A1".to_string()),
            city: Some("Fatima".to_string()),
            suburb: None,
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
            tolerance: MAX_OSM_DISTANCE_M,
            range_on_point: false,
            units_missing: false,
            on_rqa_point: false,
            forced_osm: None,
            postal_codes: &[],
            cities: &[],
            suburb: None,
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
                description: "units missing",
                comparison: OsmComparison {
                    units_missing: true,
                    ..comparison(Some(&near))
                },
                osm: "a_completer",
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
                    range_on_point: true,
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
    fn test_osm_status_properties() {
        let cities = ["Fatima".to_string()];
        let found = vec![OsmAddress {
            city: Some("Fatimma".to_string()),
            suburb: Some("Pont-Viau".to_string()),
            street_in_other_case: Some((
                "Chemin du Quai".to_string(),
                "Chemin du quai".to_string(),
            )),
            ..osm_address("node/1", 1.0)
        }];
        let status = compare_with_osm(&OsmComparison {
            cities: &cities,
            suburb: Some("Chomedey"),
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
                "osm_code_postal": null,
                "osm_ville": "Fatimma",
                "osm_ville_corrigee": "Fatima",
                "osm_ancienne_municipalite": "Pont-Viau",
                "osm_a_verifier": false,
                "osm_nom_rue_different": { "addr_street": "Chemin du Quai", "rue": "Chemin du quai" },
            })
        );
    }
}
