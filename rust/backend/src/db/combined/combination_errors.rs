//! RQRR road segments and OSM streets of a municipality whose street is not combined, or combined with an
//! error, once the street names of the municipality are validated (see `validation_summaries`): every street
//! of these sources is to combine before its addresses can be validated. These errors are not differences
//! between RQRR and OSM (see `osm_mismatches`): they do not keep a street from being combined.

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::db::combined::address_counts::AddressCountSources;
use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_street_validations_table,
    get_full_combined_streets_table,
};
use crate::db::combined::validation_summaries::get_validation_summary;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table as get_full_osm_streets_table;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::StreetSource;
use crate::db::rqrr::osm_mismatches::MismatchedStreet;
use crate::db::rqrr::queries::{is_excluded_sql, is_place_name, is_virtual_sql};
use crate::db::rqrr::reported_differences::{
    get_reported_missing_osm_keys, other_street_ids_sql, postponed_ids_sql, removed_ids_sql,
    reported_ids_sql,
};
use crate::db::rqrr::split_streets::get_split_street_keys;

/// Why a RQRR road segment side or an OSM street is not combined, or combined with an error
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombinationError {
    /// Not combined, and its RQRR name has road segments in several parts of the municipality (see
    /// `get_split_street_keys`): a discriminator is to give to each part, by splitting the street
    SameNameElsewhere,
    /// Not combined: the street is still to validate
    NotCombined,
    /// Combined as errored or missing a discriminator
    Errored,
    /// RQRR road segment of a combined street without OSM street, whose absence from OSM is not accepted (see
    /// `Completeness`)
    NotInOsm,
    /// OSM street of a combined street without RQRR road segment, not reported as missing from the RQRR and
    /// whose absence from the RQRR is not accepted
    NotInRqrrNotReported,
    /// Combined as ignored, but with addresses in the RQA, the property registry or DGEQ
    IgnoredWithAddresses,
    /// RQRR road segment reported for having the name of another street (see `other_street_ids_sql`), whose
    /// RQRR name is not combined: the name is to replace by the one of the street it is
    ReportedNameNotCombined,
}

/// Combination error of a RQRR road segment (the first of its sides with an error) or of an OSM street
#[derive(Debug)]
pub struct StreetCombinationError {
    pub source: StreetSource,
    pub id: i32,
    pub error: CombinationError,
    /// Matching key of its street name (see `street_key`)
    pub key: String,
    /// Extent: `[west, south, east, north]` in WGS84
    pub bounds: [f64; 4],
}

/// Step at which a street is corrected, in their order: the `official_name` to add in OSM is known only once
/// the streets of the same name are split, and the other differences are easier to read then
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionStep {
    /// Not combined and to split or to check: its name is in several parts of the municipality (see
    /// `CombinationError::SameNameElsewhere`) or its discriminator is ambiguous (see `get_keys_to_check`)
    Split,
    /// Street whose OSM streets miss the discriminator of the RQRR (see `get_differences_to_correct`): to
    /// correct in OSM, no decision can be made on it
    OfficialName,
    /// Any other difference or combination error
    Other,
}

/// Street to correct on the map: a RQRR road segment or an OSM street to select, and the extent to show
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreetToCorrect {
    pub source: StreetSource,
    pub id: i32,
    /// Extent: `[west, south, east, north]` in WGS84
    pub bounds: [f64; 4],
    pub step: CorrectionStep,
}

/// RQRR road segments and OSM streets differing from the other source, as streets to correct: each one once,
/// except those of a street whose OSM streets miss the discriminator of the RQRR (their `official_name` is to
/// add in OSM, which cannot be ignored). These make one stop per RQRR street with the discriminator, located by
/// the first of its OSM streets: its RQRR road segments, which differ for the same reason, are left out. The
/// extent is the one of the road segment or OSM street of the stop, the one selected: the extent of a long
/// street would show the whole municipality.
pub fn get_differences_to_correct(differences: &[MismatchedStreet]) -> Vec<StreetToCorrect> {
    let discriminated_keys: HashSet<&str> = differences
        .iter()
        .filter_map(|difference| difference.discriminated_key.as_deref())
        .collect();
    let mut streets: Vec<StreetToCorrect> = Vec::new();
    let mut listed_discriminated_keys: HashSet<&str> = HashSet::new();
    let mut listed = HashSet::new();
    for difference in differences {
        let source = if difference.source == "rqrr" {
            StreetSource::Rqrr
        } else {
            StreetSource::Osm
        };
        // A road segment comes once per name of its sides
        if !listed.insert((source, difference.id)) {
            continue;
        }
        if source == StreetSource::Rqrr && discriminated_keys.contains(difference.key.as_str()) {
            continue;
        }
        let discriminated_key = difference.discriminated_key.as_deref();
        if discriminated_key.is_some_and(|key| !listed_discriminated_keys.insert(key)) {
            continue;
        }
        streets.push(StreetToCorrect {
            source,
            id: difference.id,
            bounds: difference.bounds,
            step: match difference.discriminated_key {
                Some(_) => CorrectionStep::OfficialName,
                None => CorrectionStep::Other,
            },
        });
    }
    streets
}

/// Streets with a combination error, once each: the error is the one of the whole street, whose road segments
/// and OSM streets all have it. Each street is located by the first of them in `errors`, a RQRR road segment
/// when it has one, and by its extent (see `get_differences_to_correct`).
/// A street to check whose OSM streets miss the discriminator of the RQRR is left out: its discriminator is
/// ambiguous because of them, and they are its stop (see `get_differences_to_correct`).
/// * `keys_to_check` - Keys of the streets to check before being combined (see `StreetCombinations`)
/// * `keys_missing_official_name` - Keys of the RQRR streets with a discriminator that OSM streets miss (see
///   `MismatchedStreet::discriminated_key`)
pub fn get_streets_with_error(
    errors: &[StreetCombinationError],
    keys_to_check: &HashSet<String>,
    keys_missing_official_name: &HashSet<String>,
) -> Vec<StreetToCorrect> {
    let mut streets: Vec<StreetToCorrect> = Vec::new();
    let mut listed_keys: HashSet<&str> = HashSet::new();
    for error in errors {
        if keys_to_check.contains(&error.key) && keys_missing_official_name.contains(&error.key) {
            continue;
        }
        if listed_keys.insert(&error.key) {
            streets.push(StreetToCorrect {
                source: error.source,
                id: error.id,
                bounds: error.bounds,
                step: if error.error == CombinationError::SameNameElsewhere
                    || keys_to_check.contains(&error.key)
                {
                    CorrectionStep::Split
                } else {
                    CorrectionStep::Other
                },
            });
        }
    }
    streets
}

/// Streets to correct with each RQRR road segment and OSM street once, at its first step (see
/// `CorrectionStep`): a road segment differing from OSM is also the one locating its street when it has a
/// combination error, and a road segment on the boundary of two municipalities comes with each of them
pub fn get_unique_streets(mut streets: Vec<StreetToCorrect>) -> Vec<StreetToCorrect> {
    streets.sort_by_key(|street| street.step);
    let mut listed = HashSet::new();
    streets
        .into_iter()
        .filter(|street| listed.insert((street.source, street.id)))
        .collect()
}

/// Why a RQRR road segment side or an OSM street has neither a combined street nor a combination error
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOutReason {
    /// Its street is ignored, without address in the RQA, the property registry or DGEQ
    Ignored,
    /// Its street is combined once its RQRR / OSM differences are fixed (see `get_keys_waiting_for_differences`)
    WaitingForDifferences,
    /// RQRR road segment postponed, whose street is not combined (see `postponed_ids_sql`)
    Postponed,
    /// RQRR road segment reported for having the name of another street (see `other_street_ids_sql`)
    OtherStreetName,
    /// Side of a virtual RQRR road segment naming a place (see `is_place_name`)
    PlaceName,
    /// OSM street not combined and reported as missing from the RQRR (see `get_reported_missing_osm_keys`)
    ReportedMissing,
}

/// RQRR road segment side or OSM street without combined street nor combination error
#[derive(Debug, PartialEq)]
pub struct LeftOutStreet {
    pub source: StreetSource,
    pub id: i32,
    pub reason: LeftOutReason,
    /// Name of the side or of the OSM street
    pub name: String,
}

/// RQRR road segments and OSM streets of a municipality by the state of their combined street
#[derive(Debug, Default)]
pub struct StreetCombinations {
    /// Those whose street is not combined, or combined with an error
    pub errors: Vec<StreetCombinationError>,
    /// RQRR road segments reported for having the name of another street whose RQRR name is not combined (see
    /// `CombinationError::ReportedNameNotCombined`)
    pub reported_names: Vec<StreetCombinationError>,
    /// Those whose street is combined without error and not ignored, by source and id
    pub combined: Vec<(StreetSource, i32)>,
    /// Those with neither a combined street nor an error, once per RQRR road segment side: a road segment
    /// can also be among the errors or the combined ones for its other side
    pub left_out: Vec<LeftOutStreet>,
    /// Keys of the streets to check by the user before being combined (the `to_check` streets of the
    /// validation summary, see `get_keys_to_check`)
    pub keys_to_check: HashSet<String>,
}

/// What a combined street tells of the RQRR road segments and OSM streets of its name
#[derive(Debug, Clone, Copy, Default)]
struct CombinedStatus {
    is_ignored: bool,
    /// Errored or missing a discriminator
    is_errored: bool,
    is_in_rqrr: bool,
    is_in_osm: bool,
    /// Complete (see `is_complete` of `completeness`): in the RQRR and OSM, or its absence from one of them is
    /// accepted
    is_complete: bool,
    /// Ignored with addresses (see `CombinationError::IgnoredWithAddresses`)
    has_addresses: bool,
}

/// Error of a RQRR road segment side or of an OSM street from its combined street, `None` when it is
/// combined without error
/// * `status` - Its combined street, `None` when not combined
/// * `is_split` - Whether its name has RQRR road segments in several parts of the municipality
/// * `waits_for_differences` - Whether its street is combined once its RQRR / OSM differences are fixed (see
///   `get_keys_waiting_for_differences`): only its road segments and streets that differ are then to correct
/// * `source` - Its source
/// * `is_reported_missing` - Whether the OSM street is reported as missing from the RQRR, or all the OSM
///   streets of its name are, the others being ignored (see `get_reported_missing_osm_keys`): nothing else is
///   to do for it, combined or not
fn combination_error(
    status: Option<CombinedStatus>,
    is_split: bool,
    waits_for_differences: bool,
    source: StreetSource,
    is_reported_missing: bool,
) -> Option<CombinationError> {
    let Some(status) = status else {
        if is_split {
            return Some(CombinationError::SameNameElsewhere);
        }
        return (!waits_for_differences && !is_reported_missing)
            .then_some(CombinationError::NotCombined);
    };
    if status.is_ignored {
        return status
            .has_addresses
            .then_some(CombinationError::IgnoredWithAddresses);
    }
    if status.is_errored {
        return Some(CombinationError::Errored);
    }
    if status.is_complete {
        return None;
    }
    match source {
        StreetSource::Rqrr => (!status.is_in_osm).then_some(CombinationError::NotInOsm),
        StreetSource::Osm => (!status.is_in_rqrr && !is_reported_missing)
            .then_some(CombinationError::NotInRqrrNotReported),
    }
}

/// Combined streets of the municipality, and those ignored in all the municipalities
struct CombinedStreets {
    /// Status by street key (see `street_key`): of the normalized name, the RQRR and OSM names, and the
    /// names replaced by the street (see `combined_street_validations`). The streets are read after the
    /// sections: the RQRR name of a section of road segments attached to another street (see
    /// `ValidationData::attach`) is the name of the street they come from, whose status its key gets.
    by_key: HashMap<String, CombinedStatus>,
    /// Status of the sections of a street in several parts, by RQRR road segment
    /// (`identifiant_unique_reseau_routier`)
    by_segment: HashMap<String, CombinedStatus>,
    /// Status by OSM street linked to a section (`osm_id`, see `source_links`)
    by_osm_id: HashMap<String, CombinedStatus>,
}

impl CombinedStreets {
    async fn load(municipality_code: i32) -> Result<Self> {
        let pool = get_shared_pool().await;
        let rows = sqlx::query(&format!(
            "SELECT c.id, c.normalized, c.rqrr_name, c.osm_name, c.is_ignored, \
             c.is_errored OR c.is_missing_discriminator AS is_errored, c.is_in_rqrr, c.is_in_osm, c.is_in_pr, \
             c.is_in_dgeq, c.is_in_rqa, c.is_complete, c.rqrr_segment_ids, \
             ARRAY(SELECT v.old_normalized FROM {validations} v \
                   WHERE v.combined_street_id = c.id AND v.old_normalized IS NOT NULL) AS replaced \
             FROM {streets} c WHERE c.municipality_code = $1 OR (c.municipality_code IS NULL AND c.is_ignored) \
             ORDER BY c.rqrr_segment_ids IS NULL",
            validations = get_full_combined_street_validations_table(),
            streets = get_full_combined_streets_table()
        ))
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;
        let mut streets = Self {
            by_key: HashMap::new(),
            by_segment: HashMap::new(),
            by_osm_id: HashMap::new(),
        };
        let mut by_id = HashMap::new();
        // Read for the first ignored street in a source with addresses only: most municipalities have none, and
        // the others are mostly names of the RQRR alone (e.g. a service road), without any address to count
        let mut address_counts = None;
        for row in rows {
            let normalized: String = row.get("normalized");
            let is_ignored: bool = row.get("is_ignored");
            let is_in_address_source = ["is_in_pr", "is_in_dgeq", "is_in_rqa"]
                .iter()
                .any(|source| row.get::<bool, _>(*source));
            let has_addresses = is_ignored && is_in_address_source && {
                let sources = match &address_counts {
                    Some(sources) => sources,
                    None => {
                        address_counts.insert(AddressCountSources::load(municipality_code).await?)
                    }
                };
                let counts = sources
                    .count(&normalized, row.get("is_in_pr"), row.get("is_in_dgeq"))
                    .await?;
                counts.rqa + counts.pr_civic + counts.dgeq > 0
            };
            let status = CombinedStatus {
                is_ignored,
                is_errored: row.get("is_errored"),
                is_in_rqrr: row.get("is_in_rqrr"),
                is_in_osm: row.get("is_in_osm"),
                is_complete: row.get("is_complete"),
                has_addresses,
            };
            by_id.insert(row.get::<i32, _>("id"), status);
            if let Some(segment_ids) = row.get::<Option<Vec<String>>, _>("rqrr_segment_ids") {
                for segment_id in segment_ids {
                    streets.by_segment.insert(segment_id, status);
                }
            }
            let names: [Option<String>; 2] = [row.get("rqrr_name"), row.get("osm_name")];
            let keys = names
                .into_iter()
                .flatten()
                .map(|name: String| street_key(&name, municipality_code))
                .chain(row.get::<Vec<String>, _>("replaced"))
                .chain([normalized]);
            for key in keys {
                streets.by_key.insert(key, status);
            }
        }
        let links = sqlx::query(&format!(
            "SELECT l.source_id, l.combined_street_id FROM {} l JOIN {} c ON c.id = l.combined_street_id \
             WHERE c.municipality_code = $1 AND l.source = 'osm_street'",
            get_full_combined_street_source_links_table(),
            get_full_combined_streets_table()
        ))
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;
        for row in links {
            if let Some(status) = by_id.get(&row.get::<i32, _>("combined_street_id")) {
                streets.by_osm_id.insert(row.get("source_id"), *status);
            }
        }
        Ok(streets)
    }
}

/// Columns of the extent of a road segment or street in WGS84, read by `bounds`
const BOUNDS_SQL: &str = "ST_XMin(geog::geometry) AS west, ST_YMin(geog::geometry) AS south, \
     ST_XMax(geog::geometry) AS east, ST_YMax(geog::geometry) AS north";

/// Extent of the road segment or street of a row selected with `BOUNDS_SQL`
fn bounds(row: &sqlx::postgres::PgRow) -> [f64; 4] {
    ["west", "south", "east", "north"].map(|column| row.get(column))
}

/// Street keys (see `street_key`) of the last validation of the municipality that are in all the required
/// sources but not combined until their RQRR / OSM differences are corrected, ignored or reported (the
/// `osm_mismatched` streets of its summary, see `ValidationSession::summary`)
/// * `differing_keys` - Keys of the streets with a difference now (see `get_osm_mismatched_keys`), when known:
///   a street of the summary without any is no longer waiting. It stays in the summary when its last
///   difference was decided and the combination that follows failed or did not run.
fn get_keys_waiting_for_differences<'a>(
    summary: &'a serde_json::Value,
    differing_keys: Option<&HashSet<String>>,
) -> HashSet<&'a str> {
    summary["osm_mismatched"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|street| street["normalized"].as_str())
        .filter(|key| differing_keys.is_none_or(|keys| keys.contains(*key)))
        .collect()
}

/// RQRR road segments with a side in the municipality, except the excluded sides (see `is_excluded_sql`), the
/// virtual sides naming a place (see `is_place_name`) and the segments reported as no longer existing or as
/// having the name of another street (see `reported_differences`), and OSM streets of the municipality whose street
/// is not combined or is combined with an error (see `CombinationError`), and those whose street is
/// combined without error. A postponed segment whose street is not combined is in neither list. The segments reported as having the name of another street are apart, when their
/// RQRR name is not combined. None until the street names of the municipality are validated. Those of a street
/// waiting for its RQRR / OSM differences are in neither list: the ones that differ are to correct (see
/// `get_osm_mismatches`), not the whole street.
/// * `differing_keys` - Keys of the streets of the municipality with a difference now, when the caller has
///   them (see `get_keys_waiting_for_differences`); comparing the sources takes seconds in a large municipality
pub async fn get_street_combinations(
    municipality_code: i32,
    differing_keys: Option<&HashSet<String>>,
) -> Result<StreetCombinations> {
    let Some(summary) = get_validation_summary(municipality_code).await? else {
        return Ok(StreetCombinations::default());
    };
    let waiting_keys = get_keys_waiting_for_differences(&summary, differing_keys);
    let combined = CombinedStreets::load(municipality_code).await?;
    let split_keys = get_split_street_keys(municipality_code).await?;
    let reported_missing_keys: HashSet<String> =
        HashSet::from_iter(get_reported_missing_osm_keys(municipality_code).await?);
    let pool = get_shared_pool().await;
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut key = |name: &str| {
        keys.entry(name.to_string())
            .or_insert_with(|| street_key(name, municipality_code))
            .clone()
    };
    let mut errors = Vec::new();

    let side = |side: &str| {
        format!(
            "SELECT id, identifiant_unique_reseau_routier::text AS segment_id, \
             odonyme_recompose_normal_{side} AS name, {} AS is_virtual, id IN ({}) AS has_other_name, \
             id IN ({}) AS is_postponed, {BOUNDS_SQL} FROM {} WHERE municipality_code_{side} = $1 AND NOT {} AND id NOT IN ({})",
            is_virtual_sql(),
            other_street_ids_sql(),
            postponed_ids_sql(),
            get_full_road_segments_table(),
            is_excluded_sql(side),
            removed_ids_sql()
        )
    };
    let sides = sqlx::query(&format!(
        "{} UNION ALL {} ORDER BY id",
        side("gauche"),
        side("droite")
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?;
    let mut with_error = HashSet::new();
    let mut reported_names = Vec::new();
    let mut left_out = Vec::new();
    // A road segment is combined when none of its sides has an error
    let mut combined_segment_ids = BTreeSet::new();
    for row in sides {
        let id: i32 = row.get("id");
        let Some(name) = row.get::<Option<String>, _>("name") else {
            continue;
        };
        if with_error.contains(&id) {
            continue;
        }
        let mut leave_out = |reason: LeftOutReason, name: String| {
            left_out.push(LeftOutStreet {
                source: StreetSource::Rqrr,
                id,
                reason,
                name,
            })
        };
        if row.get("is_virtual") && is_place_name(&name, municipality_code) {
            leave_out(LeftOutReason::PlaceName, name);
            continue;
        }
        let name_key = key(&name);
        let status = combined
            .by_segment
            .get(row.get::<&str, _>("segment_id"))
            .or_else(|| combined.by_key.get(&name_key))
            .copied();
        let is_split = split_keys.contains(&name_key);
        let error = combination_error(
            status,
            is_split,
            waiting_keys.contains(name_key.as_str()),
            StreetSource::Rqrr,
            false,
        );
        if row.get("has_other_name") {
            // Once for a road segment, whose sides follow each other
            let is_listed = reported_names
                .last()
                .is_some_and(|last: &StreetCombinationError| last.id == id);
            if error == Some(CombinationError::NotCombined) && !is_listed {
                reported_names.push(StreetCombinationError {
                    source: StreetSource::Rqrr,
                    id,
                    error: CombinationError::ReportedNameNotCombined,
                    key: name_key,
                    bounds: bounds(&row),
                });
            }
            leave_out(LeftOutReason::OtherStreetName, name);
            continue;
        }
        // A postponed road segment of a street not combined is to check again later, e.g. a proposed street
        if row.get("is_postponed") && error == Some(CombinationError::NotCombined) {
            leave_out(LeftOutReason::Postponed, name);
            continue;
        }
        if let Some(error) = error {
            with_error.insert(id);
            combined_segment_ids.remove(&id);
            errors.push(StreetCombinationError {
                source: StreetSource::Rqrr,
                id,
                error,
                key: name_key,
                bounds: bounds(&row),
            });
        } else if status.is_some_and(|status| !status.is_ignored) {
            combined_segment_ids.insert(id);
        } else if status.is_some() {
            leave_out(LeftOutReason::Ignored, name);
        } else {
            leave_out(LeftOutReason::WaitingForDifferences, name);
        }
    }
    let mut combined_ids: Vec<(StreetSource, i32)> = combined_segment_ids
        .into_iter()
        .map(|id| (StreetSource::Rqrr, id))
        .collect();

    let osm_streets = sqlx::query(&format!(
        "SELECT id, osm_id, name, official_name, official_name_left, official_name_right, \
         id IN ({} AND r.kind = 'missing') AS is_reported_missing, \
         {BOUNDS_SQL} FROM {} WHERE municipality_code = $1 AND name IS NOT NULL ORDER BY id",
        reported_ids_sql(StreetSource::Osm),
        get_full_osm_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?;
    for row in osm_streets {
        let name_key = key(row.get::<&str, _>("name"));
        // A street whose sides have another discriminator has an official name per side
        let official_keys: Vec<String> =
            ["official_name", "official_name_left", "official_name_right"]
                .into_iter()
                .filter_map(|column| row.get::<Option<String>, _>(column))
                .filter(|name| !name.is_empty())
                .map(|name| key(&name))
                .collect();
        let waits_for_differences = official_keys
            .iter()
            .chain([&name_key])
            .any(|key| waiting_keys.contains(key.as_str()));
        let status = combined
            .by_osm_id
            .get(row.get::<&str, _>("osm_id"))
            .or_else(|| official_keys.iter().find_map(|k| combined.by_key.get(k)))
            .or_else(|| combined.by_key.get(&name_key))
            .copied();
        let is_split = split_keys.contains(&name_key);
        let is_reported_missing =
            row.get("is_reported_missing") || reported_missing_keys.contains(&name_key);
        let error = combination_error(
            status,
            is_split,
            waits_for_differences,
            StreetSource::Osm,
            is_reported_missing,
        );
        if let Some(error) = error {
            errors.push(StreetCombinationError {
                source: StreetSource::Osm,
                id: row.get("id"),
                error,
                key: official_keys.into_iter().next().unwrap_or(name_key),
                bounds: bounds(&row),
            });
        } else if status.is_some_and(|status| !status.is_ignored) {
            combined_ids.push((StreetSource::Osm, row.get("id")));
        } else {
            left_out.push(LeftOutStreet {
                source: StreetSource::Osm,
                id: row.get("id"),
                reason: match status {
                    Some(_) => LeftOutReason::Ignored,
                    None if is_reported_missing => LeftOutReason::ReportedMissing,
                    None => LeftOutReason::WaitingForDifferences,
                },
                name: row.get("name"),
            });
        }
    }
    let keys_to_check = summary["to_check"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|street| street["normalized"].as_str())
        .map(String::from)
        .collect();
    Ok(StreetCombinations {
        errors,
        reported_names,
        combined: combined_ids,
        left_out,
        keys_to_check,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMBINED: CombinedStatus = CombinedStatus {
        is_ignored: false,
        is_errored: false,
        is_in_rqrr: true,
        is_in_osm: true,
        is_complete: false,
        has_addresses: false,
    };

    #[test]
    fn test_get_differences_to_correct() {
        let difference = |source: &str, id, key: &str, discriminated_key: Option<&str>, bounds| {
            MismatchedStreet {
                source: source.to_string(),
                id,
                key: key.to_string(),
                discriminated_key: discriminated_key.map(str::to_string),
                bounds,
            }
        };
        let north = Some("rue a (nord)");
        let differences = [
            // Road segment of the street whose OSM streets miss the discriminator: left out
            difference("rqrr", 1, "rue a (nord)", None, [-73.5, 45.5, -73.4, 45.6]),
            // Road segment with a name on each side: once
            difference("rqrr", 2, "rue b", None, [-73.9, 45.1, -73.8, 45.2]),
            difference("rqrr", 2, "rue c", None, [-73.9, 45.1, -73.8, 45.2]),
            // OSM streets missing the same discriminator: one stop
            difference("osm", 3, "rue a", north, [-73.5, 45.5, -73.45, 45.55]),
            difference("osm", 4, "rue a", north, [-73.45, 45.55, -73.3, 45.7]),
            // OSM street of the same name elsewhere, differing for another reason
            difference("osm", 5, "rue a", None, [-73.2, 45.8, -73.1, 45.9]),
        ];
        let street = |source, id, bounds, step| StreetToCorrect {
            source,
            id,
            bounds,
            step,
        };
        assert_eq!(
            get_differences_to_correct(&differences),
            vec![
                street(
                    StreetSource::Rqrr,
                    2,
                    [-73.9, 45.1, -73.8, 45.2],
                    CorrectionStep::Other
                ),
                street(
                    StreetSource::Osm,
                    3,
                    [-73.5, 45.5, -73.45, 45.55],
                    CorrectionStep::OfficialName
                ),
                street(
                    StreetSource::Osm,
                    5,
                    [-73.2, 45.8, -73.1, 45.9],
                    CorrectionStep::Other
                ),
            ]
        );
        assert_eq!(get_differences_to_correct(&[]), vec![]);
    }

    #[test]
    fn test_get_streets_with_error() {
        let error = |source, id, key: &str, bounds| StreetCombinationError {
            source,
            id,
            error: if key == "rue c" {
                CombinationError::SameNameElsewhere
            } else {
                CombinationError::NotCombined
            },
            key: key.to_string(),
            bounds,
        };
        let errors = [
            error(StreetSource::Rqrr, 1, "rue a", [-73.5, 45.5, -73.4, 45.6]),
            error(StreetSource::Rqrr, 2, "rue b", [-73.9, 45.1, -73.8, 45.2]),
            error(StreetSource::Rqrr, 3, "rue a", [-73.6, 45.4, -73.5, 45.5]),
            error(StreetSource::Osm, 4, "rue a", [-73.45, 45.55, -73.3, 45.7]),
            error(StreetSource::Osm, 5, "rue c", [-73.2, 45.8, -73.1, 45.9]),
            error(
                StreetSource::Rqrr,
                6,
                "rue d (x)",
                [-73.3, 45.7, -73.2, 45.8],
            ),
        ];
        // "rue b" is to check, "rue c" has its name in several parts: both are to split first. "rue d (x)" is
        // to check because of its OSM streets missing the discriminator, "rue a" misses it without being to check
        let keys_to_check = HashSet::from(["rue b".to_string(), "rue d (x)".to_string()]);
        let keys_missing_official_name =
            HashSet::from(["rue a".to_string(), "rue d (x)".to_string()]);
        assert_eq!(
            get_streets_with_error(&errors, &keys_to_check, &keys_missing_official_name),
            vec![
                StreetToCorrect {
                    source: StreetSource::Rqrr,
                    id: 1,
                    bounds: [-73.5, 45.5, -73.4, 45.6],
                    step: CorrectionStep::Other,
                },
                StreetToCorrect {
                    source: StreetSource::Rqrr,
                    id: 2,
                    bounds: [-73.9, 45.1, -73.8, 45.2],
                    step: CorrectionStep::Split,
                },
                StreetToCorrect {
                    source: StreetSource::Osm,
                    id: 5,
                    bounds: [-73.2, 45.8, -73.1, 45.9],
                    step: CorrectionStep::Split,
                },
            ]
        );
        assert_eq!(
            get_streets_with_error(&[], &keys_to_check, &keys_missing_official_name),
            vec![]
        );
    }

    #[test]
    fn test_get_unique_streets_by_step() {
        let street = |source, id, step| StreetToCorrect {
            source,
            id,
            bounds: [-73.5, 45.5, -73.4, 45.6],
            step,
        };
        let streets = vec![
            street(StreetSource::Rqrr, 1, CorrectionStep::Other),
            street(StreetSource::Osm, 1, CorrectionStep::OfficialName),
            street(StreetSource::Rqrr, 2, CorrectionStep::Other),
            // Road segment differing from OSM which also locates its street to split
            street(StreetSource::Rqrr, 1, CorrectionStep::Split),
        ];
        assert_eq!(
            get_unique_streets(streets),
            vec![
                street(StreetSource::Rqrr, 1, CorrectionStep::Split),
                street(StreetSource::Osm, 1, CorrectionStep::OfficialName),
                street(StreetSource::Rqrr, 2, CorrectionStep::Other),
            ]
        );
    }

    #[test]
    fn test_get_keys_waiting_for_differences() {
        let summary = serde_json::json!({
            "osm_mismatched": [{ "normalized": "rue a" }, { "normalized": "rue b" }],
            "to_check": [{ "normalized": "rue c" }],
        });
        let differing: HashSet<String> = ["rue b", "rue c"].map(String::from).into();
        // (description, keys differing now, expected)
        let cases = [
            ("differences not known", None, vec!["rue a", "rue b"]),
            (
                "one street without difference left",
                Some(&differing),
                vec!["rue b"],
            ),
        ];
        for (description, differing_keys, expected) in cases {
            let mut keys: Vec<&str> = get_keys_waiting_for_differences(&summary, differing_keys)
                .into_iter()
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, expected, "{description}");
        }
        let never_validated = serde_json::json!({});
        assert!(get_keys_waiting_for_differences(&never_validated, None).is_empty());
    }

    #[test]
    fn test_get_unique_streets() {
        let street = |source, id, south| StreetToCorrect {
            source,
            id,
            bounds: [-73.6, south, -73.5, 45.9],
            step: CorrectionStep::Other,
        };
        assert_eq!(
            get_unique_streets(vec![
                street(StreetSource::Rqrr, 1, 45.1),
                street(StreetSource::Osm, 1, 45.2),
                street(StreetSource::Rqrr, 2, 45.3),
                street(StreetSource::Rqrr, 1, 45.0),
                street(StreetSource::Osm, 1, 45.2),
            ]),
            vec![
                street(StreetSource::Rqrr, 1, 45.1),
                street(StreetSource::Osm, 1, 45.2),
                street(StreetSource::Rqrr, 2, 45.3),
            ]
        );
        assert_eq!(get_unique_streets(vec![]), vec![]);
    }

    #[test]
    fn test_combination_error() {
        struct Case {
            description: &'static str,
            status: Option<CombinedStatus>,
            is_split: bool,
            waits_for_differences: bool,
            source: StreetSource,
            is_reported_missing: bool,
            expected: Option<CombinationError>,
        }
        let cases = [
            Case {
                description: "combined in RQRR and OSM",
                status: Some(COMBINED),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: None,
            },
            Case {
                description: "not combined",
                status: None,
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Osm,
                is_reported_missing: false,
                expected: Some(CombinationError::NotCombined),
            },
            Case {
                description: "not combined, OSM street reported as missing from the RQRR",
                status: None,
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Osm,
                is_reported_missing: true,
                expected: None,
            },
            Case {
                description: "not combined until its RQRR / OSM differences are fixed",
                status: None,
                is_split: false,
                waits_for_differences: true,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: None,
            },
            Case {
                description: "not combined, name in several parts",
                status: None,
                is_split: true,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: Some(CombinationError::SameNameElsewhere),
            },
            Case {
                description: "combined in several parts as one street",
                status: Some(COMBINED),
                is_split: true,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: None,
            },
            Case {
                description: "errored",
                status: Some(CombinedStatus {
                    is_errored: true,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: Some(CombinationError::Errored),
            },
            Case {
                description: "ignored without address",
                status: Some(CombinedStatus {
                    is_ignored: true,
                    is_in_osm: false,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: None,
            },
            Case {
                description: "ignored with addresses",
                status: Some(CombinedStatus {
                    is_ignored: true,
                    has_addresses: true,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Osm,
                is_reported_missing: false,
                expected: Some(CombinationError::IgnoredWithAddresses),
            },
            Case {
                description: "RQRR segment of a street not in OSM",
                status: Some(CombinedStatus {
                    is_in_osm: false,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: Some(CombinationError::NotInOsm),
            },
            Case {
                description: "RQRR segment of a street not in OSM, its absence accepted",
                status: Some(CombinedStatus {
                    is_in_osm: false,
                    is_complete: true,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Rqrr,
                is_reported_missing: false,
                expected: None,
            },
            Case {
                description: "OSM street of a street not in RQRR, its absence accepted",
                status: Some(CombinedStatus {
                    is_in_rqrr: false,
                    is_complete: true,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Osm,
                is_reported_missing: false,
                expected: None,
            },
            Case {
                description: "OSM street of a street not in RQRR, not reported",
                status: Some(CombinedStatus {
                    is_in_rqrr: false,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Osm,
                is_reported_missing: false,
                expected: Some(CombinationError::NotInRqrrNotReported),
            },
            Case {
                description: "OSM street of a street not in RQRR, reported missing",
                status: Some(CombinedStatus {
                    is_in_rqrr: false,
                    ..COMBINED
                }),
                is_split: false,
                waits_for_differences: false,
                source: StreetSource::Osm,
                is_reported_missing: true,
                expected: None,
            },
        ];
        for case in cases {
            assert_eq!(
                combination_error(
                    case.status,
                    case.is_split,
                    case.waits_for_differences,
                    case.source,
                    case.is_reported_missing
                ),
                case.expected,
                "{}",
                case.description
            );
        }
    }
}
