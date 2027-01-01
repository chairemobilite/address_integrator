//! Addresses of a whole municipality left to validate in the address validation, whatever the map view

use super::*;
use serde::Deserialize;

/// Addresses of a municipality left to validate
#[derive(Debug, PartialEq, Serialize)]
pub struct ToValidate {
    /// Number of addresses left to validate (see `is_to_validate`)
    count: usize,
    /// The one after the open address from south to north, then by street name and civic number, to open in the UI: the
    /// first one after the last, or when no address of the municipality is open
    next: Option<Value>,
}

/// Address open in the UI, identified by the properties of its feature
#[derive(Debug, Deserialize)]
pub struct OpenAddress {
    /// Property registry unit, none for a RQA address without property registry address
    id_provinc: Option<String>,
    identifiant_unique_adresse: Option<String>,
    numero: i64,
    etiquette: Option<String>,
    odonyme: Option<String>,
}

impl OpenAddress {
    /// Position of the open address among the features of its municipality, by its unit (its RQA address when it has
    /// none) and its civic number. Its label and its street name, which a decision can change, only choose between the
    /// features of its unit.
    fn position(&self, features: &[Value]) -> Option<usize> {
        let has = |feature: &Value, key: &str, value: &Option<String>| {
            feature["properties"][key].as_str() == value.as_deref()
        };
        let (id_key, id) = match self.id_provinc {
            Some(_) => ("id_provinc", &self.id_provinc),
            None => (
                "identifiant_unique_adresse",
                &self.identifiant_unique_adresse,
            ),
        };
        features
            .iter()
            .enumerate()
            .filter(|(_, feature)| {
                has(feature, id_key, id) && feature["properties"]["numero"] == self.numero
            })
            .max_by_key(|(_, feature)| {
                (
                    has(feature, "etiquette", &self.etiquette),
                    has(feature, "odonyme", &self.odonyme),
                )
            })
            .map(|(position, _)| position)
    }
}

/// OSM statuses of a combined address to correct, check or complete by hand in OSM: on several OSM points, on an
/// OSM point too far, only on another section of its street, or on an OSM address which differs from it. Same as
/// `OSM_STATUSES_TO_CORRECT` in the frontend.
const OSM_STATUSES_TO_CORRECT: [OsmStatus; 4] = [
    OsmStatus::Duplicates,
    OsmStatus::ToCorrect,
    OsmStatus::OtherSection,
    OsmStatus::ToComplete,
];

/// Addresses of the municipality left to validate (see `is_to_validate`), among its features of the address
/// validation (see `get_matched_addresses_geojson`). All the addresses of the municipality are matched: long in
/// a large one.
///
/// * `municipality_code` - Code of the municipality
/// * `open` - Address open in the UI, none when no address is open
pub async fn get_addresses_to_validate(
    municipality_code: i32,
    open: Option<&OpenAddress>,
) -> Result<ToValidate> {
    Ok(to_validate(
        matched_features(Area::Municipality(municipality_code)).await?,
        open,
    ))
}

/// Street name, civic number and label of an address feature
fn street_and_civic(feature: &Value) -> (Option<&str>, Option<i64>, Option<&str>) {
    let properties = &feature["properties"];
    (
        properties["odonyme"].as_str(),
        properties["numero"].as_i64(),
        properties["etiquette"].as_str(),
    )
}

/// Latitude of the point of an address feature
fn latitude(feature: &Value) -> Option<f64> {
    feature["geometry"]["coordinates"][1].as_f64()
}

/// Whether an address feature is left to validate: not combined, without decision and not reported to the RQA or
/// the MAMH (`signalee`, `signalee_mamh`), an address ignored automatically being decided; or combined with an
/// OSM address to correct by hand (see `OSM_STATUSES_TO_CORRECT`) or to check (`osm_a_verifier`)
fn is_to_validate(feature: &Value) -> bool {
    let properties = &feature["properties"];
    if properties["combinee"] == true {
        return properties["osm_a_verifier"] == true
            || OsmStatus::deserialize(&properties["osm"])
                .is_ok_and(|status| OSM_STATUSES_TO_CORRECT.contains(&status));
    }
    properties["decision"].is_null()
        && properties["signalee"] != true
        && properties["signalee_mamh"] != true
}

/// Whether an address feature is combined and missing from OSM, without being reported to the RQA or the MAMH
fn is_to_add_to_osm(feature: &Value) -> bool {
    let properties = &feature["properties"];
    OsmStatus::deserialize(&properties["osm"]).is_ok_and(|status| status == OsmStatus::Absent)
        && properties["signalee"] != true
        && properties["signalee_mamh"] != true
}

/// Sort features from south to north, then by street name and civic number
fn sort_from_south(features: &mut [Value]) {
    features.sort_by(|a, b| {
        latitude(a)
            .partial_cmp(&latitude(b))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| street_and_civic(a).cmp(&street_and_civic(b)))
    });
}

/// Why an address is left to process
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddressProblem {
    /// See `is_to_add_to_osm`
    NotInOsm,
    /// In OSM without some address tags (see `OsmStatus::ToComplete`)
    ToComplete,
    /// Postponed, and still in OSM (see `registry_alignment::postponed_in_osm`)
    ToRemove,
    /// To correct or check in OSM, e.g. several times there or too far (see `OSM_STATUSES_TO_CORRECT`)
    ToCorrectInOsm,
    /// Not combined, and without decision (see `is_to_validate`)
    ToValidate,
}

impl AddressProblem {
    /// None when nothing is left to do
    fn of_feature(feature: &Value) -> Option<Self> {
        if is_to_add_to_osm(feature) {
            return Some(Self::NotInOsm);
        }
        let properties = &feature["properties"];
        let is_to_complete = properties["osm_a_verifier"] != true
            && OsmStatus::deserialize(&properties["osm"])
                .is_ok_and(|status| status == OsmStatus::ToComplete);
        is_to_validate(feature).then_some(if is_to_complete {
            Self::ToComplete
        } else if properties["combinee"] == true {
            Self::ToCorrectInOsm
        } else {
            Self::ToValidate
        })
    }
}

/// Address left to validate, to add to OSM or to remove from it
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressToProcess {
    /// Property registry unit (`id_provinc`), None for a RQA address without property registry address
    pub unit_id: Option<String>,
    /// `identifiant_unique_adresse`, when the feature has it
    pub rqa_id: Option<String>,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    pub problem: AddressProblem,
}

impl AddressToProcess {
    /// None when nothing is left to do, or for a feature without point
    fn from_feature(feature: &Value) -> Option<Self> {
        let properties = &feature["properties"];
        let text_of = |key: &str| properties[key].as_str().map(str::to_string);
        let coordinates = &feature["geometry"]["coordinates"];
        Some(Self {
            unit_id: text_of("id_provinc"),
            rqa_id: text_of("identifiant_unique_adresse"),
            lon: coordinates[0].as_f64()?,
            lat: coordinates[1].as_f64()?,
            problem: AddressProblem::of_feature(feature)?,
        })
    }
}

/// Addresses of a municipality left to validate (see `is_to_validate`) or to add to OSM (see `is_to_add_to_osm`) in
/// these bounds, from south to north. All its addresses there are matched: long in a large sector.
pub(in crate::db::combined) async fn addresses_to_process(
    code: i32,
    bounds: [f64; 4],
) -> Result<Vec<AddressToProcess>> {
    Ok(to_process(
        matched_features(Area::Bounds(bounds, Some(code))).await?,
    ))
}

fn to_process(mut features: Vec<Value>) -> Vec<AddressToProcess> {
    sort_from_south(&mut features);
    features
        .iter()
        .filter_map(AddressToProcess::from_feature)
        .collect()
}

/// The features left to validate (see `is_to_validate`), and the one after the open address
fn to_validate(mut features: Vec<Value>, open: Option<&OpenAddress>) -> ToValidate {
    sort_from_south(&mut features);
    if let Some(position) = open.and_then(|open| open.position(&features)) {
        features.rotate_left(position + 1);
    }
    ToValidate {
        count: features.iter().filter(|f| is_to_validate(f)).count(),
        next: features.into_iter().find(is_to_validate),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(
        combined: bool,
        decision: Option<&str>,
        street: &str,
        civic: i32,
        latitude: f64,
    ) -> Value {
        json!({
            "type": "Feature",
            "geometry": { "type": "Point", "coordinates": [-61.5, latitude] },
            "properties": {
                "combinee": combined,
                "decision": decision,
                "odonyme": street,
                "numero": civic,
            },
        })
    }

    #[test]
    fn test_to_validate() {
        let combined = feature(true, None, "Rue A", 1, 47.1);
        let ignored = feature(false, Some("ignore"), "Rue A", 2, 47.1);
        let postponed = feature(false, Some("postpone"), "Rue A", 3, 47.1);
        let on_b = feature(false, None, "Rue B", 4, 47.5);
        let on_a_10 = feature(false, None, "Rue A", 10, 47.5);
        let on_a_9 = feature(false, None, "Rue A", 9, 47.5);
        // Combined, with its OSM status
        let combined_with = |status: OsmStatus| {
            let mut feature = feature(true, None, "Rue A", 6, 47.1);
            feature["properties"]["osm"] = json!(status);
            feature
        };
        let (in_osm, to_add) = (
            combined_with(OsmStatus::Present),
            combined_with(OsmStatus::Absent),
        );
        // In OSM, far from its RQA point not moved on its door
        let mut osm_to_check = combined_with(OsmStatus::Present);
        osm_to_check["properties"]["osm_a_verifier"] = json!(true);
        let osm_to_correct: Vec<Value> = OSM_STATUSES_TO_CORRECT
            .iter()
            .map(|&status| combined_with(status))
            .collect();
        let north_on_a = feature(false, None, "Rue A", 1, 47.6);
        let south_on_c = feature(false, None, "Rue C", 20, 47.4);
        // Reported only, to the RQA or the MAMH
        let reported = |flag: &str| {
            let mut feature = feature(false, None, "Rue A", 5, 47.1);
            feature["properties"][flag] = json!(true);
            feature
        };
        let (reported_rqa, reported_mamh) = (reported("signalee"), reported("signalee_mamh"));
        // (description, features, expected count, expected first)
        let cases: Vec<(&str, Vec<&Value>, usize, Option<&Value>)> = vec![
            ("no address", vec![], 0, None),
            (
                "combined or decided only",
                vec![&combined, &ignored, &postponed],
                0,
                None,
            ),
            (
                "reported only",
                vec![&reported_rqa, &reported_mamh],
                0,
                None,
            ),
            (
                "combined, in OSM or to add in OSM",
                vec![&in_osm, &to_add],
                0,
                None,
            ),
            (
                "combined, to correct in OSM",
                osm_to_correct.iter().collect(),
                OSM_STATUSES_TO_CORRECT.len(),
                osm_to_correct.first(),
            ),
            (
                "combined, OSM address to check",
                vec![&in_osm, &osm_to_check],
                1,
                Some(&osm_to_check),
            ),
            (
                "one not combined without decision",
                vec![&combined, &on_b, &ignored],
                1,
                Some(&on_b),
            ),
            (
                "at the same latitude, first by street, then by civic number as a number",
                vec![&on_b, &on_a_10, &postponed, &on_a_9],
                3,
                Some(&on_a_9),
            ),
            (
                "first from south to north, whatever the street and the civic number",
                vec![&north_on_a, &on_a_9, &south_on_c],
                3,
                Some(&south_on_c),
            ),
        ];
        for (description, features, count, first) in cases {
            assert_eq!(
                to_validate(features.into_iter().cloned().collect(), None),
                ToValidate {
                    count,
                    next: first.cloned(),
                },
                "{description}"
            );
        }
    }

    #[test]
    fn test_to_process() {
        let with = |street: &str, latitude: f64, properties: Value| {
            let mut feature = feature(true, None, street, 12, latitude);
            for (key, value) in properties.as_object().unwrap() {
                feature["properties"][key] = value.clone();
            }
            feature
        };
        let features = vec![
            with(
                "To Add",
                47.5,
                json!({ "osm": "absente", "id_provinc": "1" }),
            ),
            with("In OSM", 47.1, json!({ "osm": "presente" })),
            with(
                "Without tags",
                47.4,
                json!({ "osm": "a_completer", "id_provinc": "2" }),
            ),
            with(
                "Reported",
                47.1,
                json!({ "osm": "absente", "signalee": true }),
            ),
            with(
                "Reported",
                47.1,
                json!({ "osm": "absente", "signalee_mamh": true }),
            ),
            with(
                "Too far in OSM",
                47.2,
                json!({ "osm": "a_corriger", "id_provinc": "3" }),
            ),
            with(
                "To check in OSM",
                47.25,
                json!({ "osm": "a_completer", "osm_a_verifier": true, "id_provinc": "4" }),
            ),
            with("Not compared", 47.1, json!({ "osm": "rue_a_valider" })),
            with("Unit on its own point", 47.1, json!({})),
            with(
                "Without unit",
                47.3,
                json!({ "combinee": false, "identifiant_unique_adresse": "rqa-1" }),
            ),
            with(
                "Ignored",
                47.1,
                json!({ "combinee": false, "decision": "ignore" }),
            ),
        ];
        let address =
            |unit_id: Option<&str>, rqa_id: Option<&str>, lat, problem| AddressToProcess {
                unit_id: unit_id.map(str::to_string),
                rqa_id: rqa_id.map(str::to_string),
                lon: -61.5,
                lat,
                problem,
            };
        assert_eq!(
            to_process(features),
            vec![
                address(Some("3"), None, 47.2, AddressProblem::ToCorrectInOsm),
                address(Some("4"), None, 47.25, AddressProblem::ToCorrectInOsm),
                address(None, Some("rqa-1"), 47.3, AddressProblem::ToValidate),
                address(Some("2"), None, 47.4, AddressProblem::ToComplete),
                address(Some("1"), None, 47.5, AddressProblem::NotInOsm),
            ]
        );
    }

    #[test]
    fn test_to_validate_after_the_open_address() {
        // (unit, RQA address, civic number, label, street name, latitude, decision)
        let address =
            |unit: Option<&str>, rqa: Option<&str>, civic, label, street, latitude, decision| {
                let mut feature = feature(false, decision, street, civic, latitude);
                feature["properties"]["id_provinc"] = json!(unit);
                feature["properties"]["identifiant_unique_adresse"] = json!(rqa);
                feature["properties"]["etiquette"] = json!(label);
                feature
            };
        let south = address(Some("1"), None, 1, "1", "Rue A", 47.1, None);
        let apartment_1 = address(Some("2"), None, 3, "1-3", "Rue A", 47.2, None);
        let apartment_2 = address(Some("2"), None, 3, "2-3", "Rue A", 47.2, None);
        let ignored = address(Some("3"), None, 5, "5", "Rue A", 47.3, Some("ignore"));
        let rqa_only = address(None, Some("rqa-7"), 7, "7", "Rue A", 47.4, None);
        let features = [&rqa_only, &ignored, &apartment_2, &apartment_1, &south];
        let renamed = address(Some("2"), None, 3, "2-3", "Rue B", 47.2, None);
        let other_municipality = address(Some("4"), None, 1, "1", "Rue A", 47.1, None);
        // (description, open address, expected next)
        let cases = [
            ("none open", None, &south),
            ("the first one", Some(&south), &apartment_1),
            (
                "another unit of the civic number",
                Some(&apartment_1),
                &apartment_2,
            ),
            ("decided since", Some(&ignored), &rqa_only),
            ("street name corrected since", Some(&renamed), &rqa_only),
            ("the last one, a RQA address alone", Some(&rqa_only), &south),
            ("not in the municipality", Some(&other_municipality), &south),
        ];
        for (description, open, next) in cases {
            let open = open.map(|feature| {
                OpenAddress::deserialize(&feature["properties"]).expect("open address")
            });
            assert_eq!(
                to_validate(features.into_iter().cloned().collect(), open.as_ref()),
                ToValidate {
                    count: 4,
                    next: Some(next.clone()),
                },
                "{description}"
            );
        }
    }
}
