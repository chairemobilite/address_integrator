use anyhow::Context;
use serde::{Deserialize, Serialize};
use shared::config::RQRR_VIRTUAL_CHARACTERISTIC;
use shared::types::parsed_street::ParsedStreet;
use socketioxide::extract::{AckSender, SocketRef};
use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::{NamedStreet, Payload, SelectedStreet, Status};
use crate::db::combined::combination_errors::{
    get_differences_to_correct, get_street_combinations, get_streets_with_error,
    get_unique_streets, StreetToCorrect,
};
use crate::db::rqrr::ignored_differences::{get_ignored_group_ids, is_ignored, set_ignored};
use crate::db::rqrr::osm_endpoint_gaps::{get_endpoint_gaps, street_key, EndpointGap};
use crate::db::rqrr::osm_mismatch_reason::{
    get_osm_mismatch_reasons, selected_street_names, OsmMismatchKind, OsmMismatchReason,
    StreetSource,
};
use crate::db::rqrr::osm_mismatches::{
    get_names_near_decided_street, get_osm_mismatched_streets, is_along_other_street_segments,
    MismatchedStreet, OsmMismatches,
};
use crate::db::rqrr::queries::{
    get_names_differing_by_discriminator, get_road_segment_attributes_json,
    get_road_segments_geojson, is_place_name, search_street_names, StreetNameLocation,
};
use crate::db::rqrr::reported_differences::{
    get_postponed_rqrr_names, get_report, get_report_group_ids, get_reported_missing_osm_keys,
    get_reported_rqrr_names, get_reported_street_keys, get_reports_geojson, set_report, Report,
};
use crate::db::rqrr::section_discriminators::get_section_discriminators;
use crate::db::rqrr::split_streets::{get_street_sections, StreetSection};
use crate::utils::street_names::parse_street;

/// Register the RQRR (Référentiel québécois du réseau routier) socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "rqrr.roadSegments",
        async |Payload(codes): Payload<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(road_segments(&codes).await)).ok();
        },
    );
    socket.on(
        "rqrr.roadSegment",
        async |Payload(id): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(road_segment(id).await)).ok();
        },
    );
    socket.on(
        "rqrr.streetNames",
        async |Payload(search): Payload<StreetNameSearch>, ack: AckSender| {
            ack.send(&Status::from(street_names(search).await)).ok();
        },
    );
    socket.on(
        "rqrr.streetSections",
        async |Payload(street): Payload<NamedStreet>, ack: AckSender| {
            let sections = street_sections(street).await;
            ack.send(&Status::from(sections)).ok();
        },
    );
    socket.on(
        "rqrr.osmEndpointGaps",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(osm_endpoint_gaps(street).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.osmMismatches",
        async |Payload(codes): Payload<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(osm_mismatches(&codes).await)).ok();
        },
    );
    socket.on(
        "rqrr.differingKeys",
        async |Payload(codes): Payload<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(differing_keys(&codes).await)).ok();
        },
    );
    socket.on(
        "rqrr.mismatchedStreets",
        async |Payload(street): Payload<NamedStreet>, ack: AckSender| {
            ack.send(&Status::from(mismatched_streets(street).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.streetDifferences",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(street_differences(street).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.osmMismatch",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(osm_mismatch(street).await)).ok();
        },
    );
    socket.on(
        "rqrr.ignoredDifference",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(is_ignored(street.source, street.id).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.setDifferenceIgnored",
        async |Payload(change): Payload<IgnoredDifference>, ack: AckSender| {
            ack.send(&Status::from(
                set_ignored(change.source, change.id, change.ignored).await,
            ))
            .ok();
        },
    );
    socket.on(
        "rqrr.differenceGroup",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(difference_group(street).await)).ok();
        },
    );
    socket.on(
        "rqrr.report",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(get_report(street.source, street.id).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.setReport",
        async |Payload(change): Payload<ReportChange>, ack: AckSender| {
            ack.send(&Status::from(
                set_report(change.source, change.id, change.report).await,
            ))
            .ok();
        },
    );
    socket.on(
        "rqrr.reportedNames",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_reported_rqrr_names(code).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.postponedNames",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_postponed_rqrr_names(code).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.reportedStreetKeys",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_reported_street_keys(code).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.reportedMissingOsmKeys",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_reported_missing_osm_keys(code).await))
                .ok();
        },
    );
    socket.on(
        "rqrr.reportsGeojson",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(reports_geojson(code).await)).ok();
        },
    );
}

/// Correction of a RQRR road segment or OSM street to report to the ministry, `None` to delete its report
#[derive(Deserialize)]
struct ReportChange {
    source: StreetSource,
    id: i32,
    report: Option<Report>,
}

/// Reported RQRR road segments of the municipality, as a GeoJSON FeatureCollection
async fn reports_geojson(code: i32) -> anyhow::Result<serde_json::Value> {
    let geojson = get_reports_geojson(code).await?;
    serde_json::from_str(&geojson).context("Invalid reported segments GeoJSON")
}

/// RQRR road segment or OSM street whose difference with the other source is ignored or no longer
/// ignored
#[derive(Deserialize)]
struct IgnoredDifference {
    source: StreetSource,
    id: i32,
    ignored: bool,
}

/// Ids of the other RQRR road segments or OSM streets reported with the selected one as one correction (see
/// `get_report_group_ids`), otherwise of those ignored with it (see `get_ignored_group_ids`)
async fn difference_group(street: SelectedStreet) -> anyhow::Result<Vec<i32>> {
    let reported = get_report_group_ids(street.source, street.id).await?;
    if !reported.is_empty() {
        return Ok(reported);
    }
    get_ignored_group_ids(street.source, street.id).await
}

/// Differences of the selected street with the other source, none when they are ignored, for a RQRR road
/// segment reported for having the name of another street or for an OSM street along such segments. Nor
/// those of a name near an ignored or reported road segment or street of the same street (see
/// `get_names_near_decided_street`): a road segment keeps the difference of the name of its other side, by
/// which it differs on the map.
async fn osm_mismatch(street: SelectedStreet) -> anyhow::Result<Vec<OsmMismatchReason>> {
    let names_other_street = match street.source {
        StreetSource::Osm => is_along_other_street_segments(street.id).await?,
        StreetSource::Rqrr => get_report(street.source, street.id)
            .await?
            .is_some_and(|report| report.kind == "other_street"),
    };
    if names_other_street {
        return Ok(Vec::new());
    }
    let reasons = get_osm_mismatch_reasons(street.source, street.id).await?;
    // An OSM street missing the discriminator cannot be ignored (see `get_osm_mismatches`)
    let misses_discriminator = street.source == StreetSource::Osm
        && reasons
            .iter()
            .any(|reason| reason.kind == OsmMismatchKind::OsmMissingDiscriminator);
    if misses_discriminator {
        return Ok(reasons);
    }
    if is_ignored(street.source, street.id).await? {
        return Ok(Vec::new());
    }
    let decided_names = get_names_near_decided_street(street.source, street.id).await?;
    Ok(reasons
        .into_iter()
        .filter(|reason| !decided_names.contains(&reason.name))
        .collect())
}

/// RQRR road segments and OSM streets of the municipalities to correct, and those with nothing to correct
/// whose street is combined
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct StreetStates {
    /// Those differing from the other source, or whose street is not combined or combined with an error
    #[serde(flatten)]
    mismatches: OsmMismatches,
    /// RQRR road segments differing from OSM themselves, sorted: the ones to correct in a street not combined
    differing_rqrr_ids: Vec<i32>,
    /// OSM streets differing from the RQRR themselves, sorted
    differing_osm_ids: Vec<i32>,
    /// RQRR road segments of a combined street which is not ignored, without mismatch
    combined_rqrr_ids: Vec<i32>,
    /// OSM streets of a combined street which is not ignored, without mismatch
    combined_osm_ids: Vec<i32>,
    /// What to correct, to go from one to the next, by step (see `CorrectionStep`): each road segment and OSM
    /// street differing from the other source, and each street not combined or combined with an error (see
    /// `get_streets_with_error`)
    to_correct: Vec<StreetToCorrect>,
    /// Keys (see `street_key`) of the street names having a road segment or an OSM street differing from the
    /// other source, sorted, by municipality code: the streets of a municipality are to combine again (see
    /// `streetValidation.refresh`) only when its keys change, a street being combined once it has no
    /// difference left
    differing_keys: BTreeMap<i32, BTreeSet<String>>,
}

/// Keys of the street names of the municipalities differing between RQRR and OSM (see
/// `StreetStates::differing_keys`), without the combinations of `osm_mismatches`: read after a decision, to
/// combine the streets again before the map is computed again
async fn differing_keys(codes: &[i32]) -> anyhow::Result<BTreeMap<i32, BTreeSet<String>>> {
    let mut keys = BTreeMap::new();
    for &code in codes {
        let differences = get_osm_mismatched_streets(code).await?;
        keys.insert(
            code,
            differences.into_iter().map(|street| street.key).collect(),
        );
    }
    Ok(keys)
}

/// RQRR road segments and OSM streets of the municipalities differing from the other source, or whose
/// street is not combined or combined with an error, and those of a combined street without any of these
/// (see `get_street_combinations`)
async fn osm_mismatches(codes: &[i32]) -> anyhow::Result<StreetStates> {
    let mut states = StreetStates::default();
    for &code in codes {
        let differences = get_osm_mismatched_streets(code).await?;
        states
            .to_correct
            .extend(get_differences_to_correct(&differences));
        let mut differing_keys = HashSet::new();
        let mut keys_missing_official_name = HashSet::new();
        for street in differences {
            differing_keys.insert(street.key);
            keys_missing_official_name.extend(street.discriminated_key);
            if street.source == "rqrr" {
                states.differing_rqrr_ids.push(street.id);
            } else {
                states.differing_osm_ids.push(street.id);
            }
        }
        let combinations = get_street_combinations(code, Some(&differing_keys)).await?;
        states
            .differing_keys
            .insert(code, differing_keys.into_iter().collect());
        states.to_correct.extend(get_streets_with_error(
            &combinations.errors,
            &combinations.keys_to_check,
            &keys_missing_official_name,
        ));
        for error in combinations.errors {
            match error.source {
                StreetSource::Rqrr => states.mismatches.rqrr_ids.push(error.id),
                StreetSource::Osm => states.mismatches.osm_ids.push(error.id),
            }
        }
        for (source, id) in combinations.combined {
            match source {
                StreetSource::Rqrr => states.combined_rqrr_ids.push(id),
                StreetSource::Osm => states.combined_osm_ids.push(id),
            }
        }
    }
    states.to_correct = get_unique_streets(std::mem::take(&mut states.to_correct));
    states
        .mismatches
        .rqrr_ids
        .extend(&states.differing_rqrr_ids);
    states.mismatches.osm_ids.extend(&states.differing_osm_ids);
    for ids in [
        &mut states.differing_rqrr_ids,
        &mut states.differing_osm_ids,
        &mut states.mismatches.rqrr_ids,
        &mut states.mismatches.osm_ids,
    ] {
        ids.sort_unstable();
        ids.dedup();
    }
    let StreetStates {
        mismatches,
        combined_rqrr_ids,
        combined_osm_ids,
        ..
    } = &mut states;
    combined_rqrr_ids.retain(|id| mismatches.rqrr_ids.binary_search(id).is_err());
    combined_osm_ids.retain(|id| mismatches.osm_ids.binary_search(id).is_err());
    Ok(states)
}

/// Ends of the selected street differing between RQRR and OSM, largest distance first. The street is
/// compared without its RQRR discriminator, but the streets with a discriminator are skipped (see
/// `get_endpoint_gaps`).
async fn osm_endpoint_gaps(street: SelectedStreet) -> anyhow::Result<Vec<EndpointGap>> {
    let mut keys = BTreeSet::new();
    for (name, code) in selected_street_names(street.source, street.id).await? {
        keys.insert((code, street_key(&name, code)));
    }
    let mut gaps = Vec::new();
    for (code, key) in keys {
        gaps.extend(get_endpoint_gaps(code, &key).await?);
    }
    gaps.sort_by(|a, b| b.distance_meters.total_cmp(&a.distance_meters));
    Ok(gaps)
}

/// RQRR road segments and OSM streets differing from the other source whose name has the key of
/// `street.name` (see `street_key`)
async fn mismatched_streets(street: NamedStreet) -> anyhow::Result<Vec<MismatchedStreet>> {
    let key = street_key(&street.name, street.municipality_code);
    Ok(get_osm_mismatched_streets(street.municipality_code)
        .await?
        .into_iter()
        .filter(|found| found.key == key)
        .collect())
}

/// RQRR road segment or OSM street differing from the other source, with its differences
#[derive(Serialize)]
struct StreetDifference {
    #[serde(flatten)]
    street: MismatchedStreet,
    reasons: Vec<OsmMismatchReason>,
}

/// Other RQRR road segments and OSM streets of the street of the selected one (the same name key, see
/// `street_key`) differing from the other source, with their differences: one of them keeps the whole street
/// in the differences list, wherever the street is selected
async fn street_differences(selected: SelectedStreet) -> anyhow::Result<Vec<StreetDifference>> {
    let mut keys = BTreeSet::new();
    for (name, code) in selected_street_names(selected.source, selected.id).await? {
        keys.insert((code, street_key(&name, code)));
    }
    let mut differences = Vec::new();
    for code in keys.iter().map(|(code, _)| *code).collect::<BTreeSet<_>>() {
        for street in get_osm_mismatched_streets(code).await? {
            let source = match street.source.as_str() {
                "rqrr" => StreetSource::Rqrr,
                _ => StreetSource::Osm,
            };
            if !keys.contains(&(code, street.key.clone()))
                || (source == selected.source && street.id == selected.id)
            {
                continue;
            }
            differences.push(StreetDifference {
                reasons: get_osm_mismatch_reasons(source, street.id).await?,
                street,
            });
        }
    }
    Ok(differences)
}

/// Sections of a RQRR street, with their geometry as GeoJSON, the discriminators to suggest and their
/// distances to each other
async fn street_sections(street: NamedStreet) -> anyhow::Result<Vec<serde_json::Value>> {
    let mut sections = Vec::new();
    for StreetSection {
        segment_ids,
        geometry,
        distances_m,
    } in get_street_sections(street.municipality_code, &street.name).await?
    {
        let discriminators =
            get_section_discriminators(street.municipality_code, &segment_ids).await?;
        sections.push(serde_json::json!({
            "segmentIds": segment_ids,
            "geometry": serde_json::from_str::<serde_json::Value>(&geometry)?,
            "discriminators": discriminators,
            "distancesM": distances_m,
        }));
    }
    Ok(sections)
}

/// Maximum number of street names returned by a search
const STREET_NAMES_SEARCH_LIMIT: i64 = 50;

/// Search of street names in municipalities
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreetNameSearch {
    municipality_codes: Vec<i32>,
    query: String,
}

/// Street names of the municipalities containing the query, empty for a blank query
async fn street_names(search: StreetNameSearch) -> anyhow::Result<Vec<StreetNameLocation>> {
    let query = search.query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    search_street_names(&search.municipality_codes, query, STREET_NAMES_SEARCH_LIMIT).await
}

/// Road segments of the municipalities as a GeoJSON FeatureCollection
async fn road_segments(codes: &[i32]) -> anyhow::Result<serde_json::Value> {
    let geojson = get_road_segments_geojson(codes).await?;
    serde_json::from_str(&geojson).context("Invalid road segments GeoJSON")
}

/// Parsed street name with where to find it on the map
#[derive(Serialize)]
struct LocatedStreet {
    location: StreetNameLocation,
    street: ParsedStreet,
}

/// Street name of a side of a road segment
#[derive(Serialize)]
struct SideStreet {
    /// "gauche" or "droite", the first one when both sides have the same street name
    side: &'static str,
    municipality_code: i32,
    street: ParsedStreet,
    /// Other street names of the municipality only differing by their discriminator
    other_discriminators: Vec<LocatedStreet>,
    /// Whether the name names a place on a virtual segment (see `is_place_name`), not a street
    is_place: bool,
}

/// A road segment with its attributes and its parsed street names
#[derive(Serialize)]
struct RoadSegment {
    /// `[column, value]` pairs in the table column order
    attributes: Vec<(String, serde_json::Value)>,
    /// Distinct left and right street names
    streets: Vec<SideStreet>,
}

/// Road segment with its parsed street names, `None` when the id is unknown
async fn road_segment(id: i32) -> anyhow::Result<Option<RoadSegment>> {
    let Some(json) = get_road_segment_attributes_json(id).await? else {
        return Ok(None);
    };
    let attributes: Vec<(String, serde_json::Value)> =
        serde_json::from_str(&json).context("Invalid road segment JSON")?;
    let attribute = |column: String| {
        attributes
            .iter()
            .find(|(key, _)| *key == column)
            .map(|(_, value)| value)
    };
    let is_virtual = attribute("caracteristique_route".to_string()).and_then(|v| v.as_str())
        == Some(RQRR_VIRTUAL_CHARACTERISTIC);
    let mut streets: Vec<SideStreet> = Vec::new();
    for side in ["gauche", "droite"] {
        let name = attribute(format!("odonyme_recompose_normal_{side}")).and_then(|v| v.as_str());
        let code = attribute(format!("municipality_code_{side}")).and_then(|v| v.as_i64());
        let Some((name, code)) = name.zip(code.map(|code| code as i32)) else {
            continue;
        };
        if streets
            .iter()
            .any(|s| s.street.original == name && s.municipality_code == code)
        {
            continue;
        }
        let discriminator =
            attribute(format!("discriminant_odonyme_{side}")).and_then(|v| v.as_str());
        let other_discriminators = get_names_differing_by_discriminator(code, name, discriminator)
            .await?
            .into_iter()
            .map(|location| {
                Ok(LocatedStreet {
                    street: parse_street(&location.name, code)?,
                    location,
                })
            })
            .collect::<anyhow::Result<_>>()?;
        streets.push(SideStreet {
            side,
            municipality_code: code,
            street: parse_street(name, code)?,
            other_discriminators,
            is_place: is_virtual && is_place_name(name, code),
        });
    }
    Ok(Some(RoadSegment {
        attributes,
        streets,
    }))
}
