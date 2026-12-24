//! Correct in OSM the name of the OSM streets differing from the RQRR by their name, e.g. a typo, a missing
//! accent, hyphen or capital letter, or a missing discriminator: the user confirms the corrections of a
//! street, sent to OSM in one changeset (see `osm_changeset`), then saved in the OSM streets table. The paths
//! along these streets carrying the same name (sidewalks, crossings, paths, cycleways), which are not in the OSM
//! streets table, are read from Overpass and corrected in the same changeset.

use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use shared::config::normalize_latin_text;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use super::connection::get_full_streets_table;
use super::osm_authorization::get_access_token;
use super::osm_changeset::{fetch_ways, get_api_url, upload_elements, Element, Way};
use super::streets_import::{fetch_overpass, get_official_names, overpass_client};
use crate::db::get_shared_pool;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::osm_endpoint_gaps::ENDPOINT_GAP_TOLERANCE_METERS;
use crate::db::rqrr::osm_mismatch_reason::{
    get_street_mismatch_reasons, OsmMismatchKind, StreetSource,
};
use crate::db::rqrr::osm_mismatches::get_osm_mismatched_streets;
use crate::db::rqrr::queries::{is_excluded_sql, osm_compared_name_sql};
use crate::utils::street_names::discriminator;

/// Tags of the changesets correcting street names
const CHANGESET_TAGS: [(&str, &str); 2] = [
    ("comment", "#ChaireMobilite fix street name"),
    ("source", "RQRR"),
];

/// Values of `highway` of the ways along a street that can carry its name: sidewalks and crossings (`footway`),
/// paths and cycleways. They are not streets (see `STREET_HIGHWAYS`).
const PATH_HIGHWAYS: &str = "footway|path|cycleway";

/// Maximum distance between a street and a path with its name for the path to be one of this street, in
/// meters. Chosen by us: a sidewalk or a cycleway is drawn a few meters from the centerline of its street, a
/// crossing ends on it, and another street with the same wrong name this close is unlikely.
const PATH_DISTANCE_METERS: u32 = 50;

/// Timeout of the Overpass request reading the paths along a street, in seconds: a few ways around a street
const PATHS_TIMEOUT_SECONDS: u64 = 30;

/// Correction of the `name` of a path along the corrected streets (see `PATH_HIGHWAYS`)
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PathNameFix {
    /// Id of its way in OSM
    pub way_id: i64,
    /// Its `highway` value
    pub highway: String,
    pub name: String,
    pub fixed_name: String,
}

/// Overpass query of the paths (see `PATH_HIGHWAYS`) with the `name` within `PATH_DISTANCE_METERS` of the ways
fn build_paths_query(way_ids: &[i64], name: &str) -> String {
    let ids: Vec<String> = way_ids.iter().map(i64::to_string).collect();
    // A string of an Overpass query escapes its backslashes and quotes
    let name = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"[out:json][timeout:{PATHS_TIMEOUT_SECONDS}];
way(id:{})->.streets;
way(around.streets:{PATH_DISTANCE_METERS})["highway"~"^({PATH_HIGHWAYS})$"]["name"="{name}"];
out tags;"#,
        ids.join(",")
    )
}

/// Ways of an Overpass answer, with their tags
#[derive(Deserialize)]
struct OverpassWays {
    elements: Vec<OverpassWay>,
}

#[derive(Deserialize)]
struct OverpassWay {
    id: i64,
    #[serde(default)]
    tags: HashMap<String, String>,
}

/// Corrections of the paths of an Overpass answer (see `build_paths_query`), sorted by way, without the ways
/// `street_way_ids` of the corrected streets
fn parse_path_fixes(
    answer: &str,
    name: &str,
    fixed_name: &str,
    street_way_ids: &[i64],
) -> Result<Vec<PathNameFix>> {
    let ways: OverpassWays = serde_json::from_str(answer).context("Overpass: invalid ways")?;
    let mut fixes: Vec<PathNameFix> = ways
        .elements
        .into_iter()
        .filter(|way| !street_way_ids.contains(&way.id))
        .filter_map(|mut way| {
            Some(PathNameFix {
                way_id: way.id,
                highway: way.tags.remove("highway")?,
                name: name.to_string(),
                fixed_name: fixed_name.to_string(),
            })
        })
        .collect();
    fixes.sort_by_key(|fix| fix.way_id);
    Ok(fixes)
}

/// Corrections of the paths along the streets of the corrections `fixes` of a street (see `get_name_fixes`)
/// carrying their `name`, read from Overpass: none when the `name` of the streets does not change, e.g. when
/// only their `official_name` is corrected.
pub async fn get_path_name_fixes(fixes: &[NameFix]) -> Result<Vec<PathNameFix>> {
    // The streets of the corrections of a street all have the same `name`, corrected the same way
    let Some((name, fixed_name)) = fixes
        .iter()
        .find_map(|fix| Some((fix.name.as_deref()?, fix.fixed_name.as_deref()?)))
    else {
        return Ok(Vec::new());
    };
    let way_ids: Vec<i64> = fixes.iter().map(|fix| fix.way_id).collect();
    let answer = fetch_overpass(
        &overpass_client(PATHS_TIMEOUT_SECONDS)?,
        &build_paths_query(&way_ids, name),
    )
    .await?;
    parse_path_fixes(&answer, name, fixed_name, &way_ids)
}

/// Correction of the name tags of an OSM street
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NameFix {
    /// Id of the street in the OSM streets table
    pub id: i32,
    /// Id of its way in OSM
    pub way_id: i64,
    pub name: Option<String>,
    pub official_name: Option<String>,
    /// `official_name:left` and `official_name:right`
    pub official_name_left: Option<String>,
    pub official_name_right: Option<String>,
    /// `name` to save, `None` when it does not change
    pub fixed_name: Option<String>,
    /// `official_name` to save, `None` when it does not change: the names of both sides as a `;` list, left side
    /// first, for a street with an official name per side
    pub fixed_official_name: Option<String>,
    /// `official_name:left` and `official_name:right` to save, `None` when they do not change
    pub fixed_official_name_left: Option<String>,
    pub fixed_official_name_right: Option<String>,
    /// Whether the way goes beyond the road segments with the names of its sides (see `get_rqrr_side_names`):
    /// it is to split in OSM where they end, the correction is not saved
    pub is_to_split: bool,
    /// Whether the corrected name only differs by its spelling (see `get_letters`) or by a discriminator
    /// added; otherwise it is another name, e.g. a usual name instead of a route number, to keep in OSM unless
    /// it is a mistake
    pub is_spelling_only: bool,
}

/// `name` and `official_name` to save in an OSM street for it to have the RQRR name, `None` for a tag that does
/// not change. The OSM `name` has no discriminator, which is in `official_name` (see
/// Methodology-StreetNames.md). A street with an `official_name` is compared by it: only this tag is corrected,
/// its `name` may be a usual name. A `name` that is another name, not the RQRR one spelled differently (see
/// `get_letters`), is kept as the usual name: the RQRR name goes to `official_name`, e.g.
/// `name=Desserte nord Laval Est (A-440)`, `official_name=Desserte nord Autoroute Laval Est`.
fn get_fixed_tags(
    name: Option<&str>,
    official_name: Option<&str>,
    rqrr_name: &str,
) -> (Option<String>, Option<String>) {
    if official_name.is_some() {
        return (None, get_changed_tag(official_name, rqrr_name));
    }
    let is_another_name =
        name.is_some_and(|name| get_letters(name) != get_letters(without_discriminator(rqrr_name)));
    if is_another_name {
        return (None, Some(rqrr_name.to_string()));
    }
    match discriminator(rqrr_name) {
        Some(_) => (
            get_changed_tag(name, without_discriminator(rqrr_name)),
            Some(rqrr_name.to_string()),
        ),
        None => (get_changed_tag(name, rqrr_name), None),
    }
}

/// Value to save in a tag, `None` when it already has it
fn get_changed_tag(tag: Option<&str>, fixed: &str) -> Option<String> {
    (tag != Some(fixed)).then(|| fixed.to_string())
}

/// RQRR name without its discriminator, as the OSM `name`
fn without_discriminator(rqrr_name: &str) -> &str {
    discriminator(rqrr_name)
        .and_then(|discriminator| rqrr_name.strip_suffix(&format!(" ({discriminator})")))
        .unwrap_or(rqrr_name)
}

/// Tags to save in an OSM street for it to have the RQRR name of each of its sides, `None` for a tag that does
/// not change: `official_name:left` and `official_name:right`, and both names in `official_name`, left side
/// first (see Methodology-StreetNames.md). Its `name`, without discriminator, is only corrected when the street
/// has no official name, as in `get_fixed_tags`.
fn get_fixed_side_tags(fix: &mut NameFix, left: &str, right: &str) {
    let has_official_name = [
        &fix.official_name,
        &fix.official_name_left,
        &fix.official_name_right,
    ]
    .iter()
    .any(|name| name.is_some());
    if !has_official_name {
        fix.fixed_name = get_changed_tag(fix.name.as_deref(), without_discriminator(left));
    }
    fix.fixed_official_name = Some(format!("{left};{right}"));
    fix.fixed_official_name_left = get_changed_tag(fix.official_name_left.as_deref(), left);
    fix.fixed_official_name_right = get_changed_tag(fix.official_name_right.as_deref(), right);
}

/// Letters and digits of a name, without accent nor case: the same for two names differing only by their
/// accents, capital letters, hyphens, apostrophes and spaces
fn get_letters(name: &str) -> String {
    normalize_latin_text(name)
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// RQRR name of the street along each OSM street differing from it by its name, by OSM street
async fn get_rqrr_names(ids: &[i32]) -> Result<HashMap<i32, String>> {
    Ok(get_street_mismatch_reasons(StreetSource::Osm, ids)
        .await?
        .into_iter()
        .filter(|(_, _, reason)| {
            matches!(
                reason.kind,
                OsmMismatchKind::DifferentName | OsmMismatchKind::OsmMissingDiscriminator
            )
        })
        .filter_map(|(id, _, reason)| Some((id, reason.other_name?)))
        .collect())
}

/// RQRR names of the sides of an OSM way
#[derive(Debug, Clone, PartialEq)]
struct SideNames {
    left: String,
    right: String,
    /// Whether the way ends more than `ENDPOINT_GAP_TOLERANCE_METERS` beyond the road segments with these names
    is_to_split: bool,
}

/// RQRR names of the left and right sides of the OSM ways along road segments with the same name and another
/// discriminator on each side, by OSM street. The sides are those of the way: the road segments drawn the
/// other way have them swapped. A way going more than `ENDPOINT_GAP_TOLERANCE_METERS` beyond these road
/// segments, e.g. not split where a former municipality ends, is to split in OSM first; it has no side names
/// when it runs along road segments with other pairs of names.
async fn get_rqrr_side_names(ids: &[i32]) -> Result<HashMap<i32, SideNames>> {
    // Geometries in Québec Lambert (EPSG:32198), in meters
    let rows: Vec<(i32, String, String, bool)> = sqlx::query_as(&format!(
        "SELECT o.id, sides.left_name, sides.right_name, \
             NOT ST_Covers(ST_Buffer(ST_Union(g.rqrr), $2), g.osm) AS is_to_split \
         FROM {osm} o \
         JOIN (SELECT geog, municipality_code_gauche, municipality_code_droite, {gauche} AS gauche, \
                   {droite} AS droite FROM {rqrr} WHERE NOT {excluded_gauche} AND NOT {excluded_droite}) AS r \
             ON r.municipality_code_gauche = o.municipality_code \
             AND r.municipality_code_droite = o.municipality_code AND r.gauche <> r.droite \
             AND ST_DWithin(r.geog, o.geog, $2) \
         CROSS JOIN LATERAL (SELECT ST_Transform(o.geog::geometry, 32198) AS osm, \
             ST_Transform(r.geog::geometry, 32198) AS rqrr) AS g \
         CROSS JOIN LATERAL (SELECT ST_LineLocatePoint(g.osm, ST_StartPoint(g.rqrr)) \
             < ST_LineLocatePoint(g.osm, ST_EndPoint(g.rqrr)) AS is_same) AS direction \
         CROSS JOIN LATERAL (SELECT CASE WHEN direction.is_same THEN r.gauche ELSE r.droite END AS left_name, \
             CASE WHEN direction.is_same THEN r.droite ELSE r.gauche END AS right_name) AS sides \
         WHERE o.id IN (SELECT unnest($1::int[])) AND GeometryType(o.geog::geometry) = 'LINESTRING' \
         GROUP BY o.id, g.osm, sides.left_name, sides.right_name",
        osm = get_full_streets_table(),
        rqrr = get_full_road_segments_table(),
        gauche = osm_compared_name_sql("gauche"),
        droite = osm_compared_name_sql("droite"),
        excluded_gauche = is_excluded_sql("gauche"),
        excluded_droite = is_excluded_sql("droite"),
    ))
    .bind(ids)
    .bind(ENDPOINT_GAP_TOLERANCE_METERS)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut side_names: HashMap<i32, Vec<SideNames>> = HashMap::new();
    for (id, left, right, is_to_split) in rows {
        if without_discriminator(&left) == without_discriminator(&right) {
            let names = SideNames {
                left,
                right,
                is_to_split,
            };
            side_names.entry(id).or_default().push(names);
        }
    }
    Ok(side_names
        .into_iter()
        .filter_map(|(id, mut names)| {
            let names = match names.iter().position(|names| !names.is_to_split) {
                Some(along) => names.swap_remove(along),
                None if names.len() == 1 => names.swap_remove(0),
                None => return None,
            };
            Some((id, names))
        })
        .collect())
}

/// Corrections of the OSM street and of the other OSM ways of its municipality with the same `name` and
/// official names that differ from the RQRR by the same RQRR name, or by the same two names along road segments
/// with another discriminator on each side (see `get_rqrr_side_names`), sorted by way. Empty when the street
/// does not differ from the RQRR by its name.
pub async fn get_name_fixes(id: i32) -> Result<Vec<NameFix>> {
    let Some(rqrr_name) = get_rqrr_names(&[id]).await?.remove(&id) else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query(&format!(
        "SELECT o.id, o.element_id, o.municipality_code, NULLIF(o.name, '') AS name, \
             NULLIF(o.official_name, '') AS official_name, \
             NULLIF(o.official_name_left, '') AS official_name_left, \
             NULLIF(o.official_name_right, '') AS official_name_right \
         FROM {streets} s JOIN {streets} o ON o.municipality_code = s.municipality_code \
             AND o.element_type = 'way' AND o.name IS NOT DISTINCT FROM s.name \
             AND NULLIF(o.official_name, '') IS NOT DISTINCT FROM NULLIF(s.official_name, '') \
             AND NULLIF(o.official_name_left, '') IS NOT DISTINCT FROM NULLIF(s.official_name_left, '') \
             AND NULLIF(o.official_name_right, '') IS NOT DISTINCT FROM NULLIF(s.official_name_right, '') \
         WHERE s.id = $1 ORDER BY o.element_id",
        streets = get_full_streets_table()
    ))
    .bind(id)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let Some(municipality_code) = rows
        .first()
        .map(|row| row.get::<i32, _>("municipality_code"))
    else {
        return Ok(Vec::new());
    };
    let differing: HashSet<i32> = get_osm_mismatched_streets(municipality_code)
        .await?
        .into_iter()
        .filter(|street| street.source == "osm")
        .map(|street| street.id)
        .collect();
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|row| differing.contains(&row.get::<i32, _>("id")))
        .collect();
    let street_ids: Vec<i32> = rows.iter().map(|row| row.get("id")).collect();
    let rqrr_names = get_rqrr_names(&street_ids).await?;
    let mut side_names = get_rqrr_side_names(&street_ids).await?;
    // A way to split has the name of the road segments: another street within the tolerance of their end,
    // e.g. crossing them, is not along them
    for row in &rows {
        let (street_id, name): (i32, Option<String>) = (row.get("id"), row.get("name"));
        let is_named = |names: &SideNames| {
            let letters = get_letters(without_discriminator(&names.left));
            name.as_deref().map(get_letters) == Some(letters)
        };
        if side_names
            .get(&street_id)
            .is_some_and(|names| names.is_to_split && !is_named(names))
        {
            side_names.remove(&street_id);
        }
    }
    // Names of both sides, whatever the direction of the way
    let both_sides = |street_id: &i32| {
        let SideNames { left, right, .. } = side_names.get(street_id)?;
        Some(if left < right {
            (left, right)
        } else {
            (right, left)
        })
    };
    let mut fixes = Vec::new();
    for row in rows {
        let street_id: i32 = row.get("id");
        let is_same_street = match both_sides(&id) {
            Some(sides) => both_sides(&street_id) == Some(sides),
            None => {
                !side_names.contains_key(&street_id)
                    && rqrr_names.get(&street_id) == Some(&rqrr_name)
            }
        };
        if !is_same_street {
            continue;
        }
        let mut fix = NameFix {
            id: street_id,
            way_id: row.get("element_id"),
            name: row.get("name"),
            official_name: row.get("official_name"),
            official_name_left: row.get("official_name_left"),
            official_name_right: row.get("official_name_right"),
            fixed_name: None,
            fixed_official_name: None,
            fixed_official_name_left: None,
            fixed_official_name_right: None,
            is_to_split: false,
            is_spelling_only: false,
        };
        if let Some(names) = side_names.get(&street_id) {
            get_fixed_side_tags(&mut fix, &names.left, &names.right);
            fix.is_to_split = names.is_to_split;
            // The discriminators are added, or are those of other sides
            let is_same_spelling =
                |current: &Option<String>, fixed: &Option<String>| match (current, fixed) {
                    (Some(current), Some(fixed)) => get_letters(current) == get_letters(fixed),
                    _ => true,
                };
            fix.is_spelling_only = is_same_spelling(&fix.name, &fix.fixed_name)
                && is_same_spelling(&fix.official_name_left, &fix.fixed_official_name_left)
                && is_same_spelling(&fix.official_name_right, &fix.fixed_official_name_right);
            fixes.push(fix);
            continue;
        }
        (fix.fixed_name, fix.fixed_official_name) = get_fixed_tags(
            fix.name.as_deref(),
            fix.official_name.as_deref(),
            &rqrr_name,
        );
        if fix.fixed_name.is_some() || fix.fixed_official_name.is_some() {
            // Compared by the same tag as the RQRR name (see `get_fixed_tags`)
            let compared = fix
                .official_name
                .as_deref()
                .or(fix.name.as_deref())
                .unwrap_or_default();
            // An added `official_name` is compared with the `name` kept, without its discriminator
            let fixed = fix
                .fixed_official_name
                .as_deref()
                .filter(|_| fix.official_name.is_some())
                .or(fix.fixed_name.as_deref())
                .or(fix
                    .fixed_official_name
                    .as_deref()
                    .map(without_discriminator))
                .unwrap_or(compared);
            fix.is_spelling_only = get_letters(compared) == get_letters(fixed);
            fixes.push(fix);
        }
    }
    Ok(fixes)
}

/// Official names of the street and of its sides once the correction is saved, as in the OSM streets table
/// (see `get_official_names`)
fn get_fixed_official_names(fix: &NameFix) -> [Option<String>; 3] {
    let fixed = |fixed: &'_ Option<String>, current: &'_ Option<String>| {
        fixed.as_deref().or(current.as_deref()).map(str::to_string)
    };
    let official_name = fixed(&fix.fixed_official_name, &fix.official_name);
    let left = fixed(&fix.fixed_official_name_left, &fix.official_name_left);
    let right = fixed(&fix.fixed_official_name_right, &fix.official_name_right);
    get_official_names(official_name.as_deref(), left.as_deref(), right.as_deref())
}

/// The way with the tags of the correction, none when it already has them in OSM, e.g. corrected there since
/// its last download; fails when its `name` or official names in OSM are otherwise no longer those of the
/// OSM streets table, the correction being computed from the table
fn get_fixed_way(mut way: Way, fix: &NameFix) -> Result<Option<Way>> {
    let tag = |key: &str| {
        way.tags
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    };
    // As in the OSM streets table
    let official_names = get_official_names(
        tag("official_name"),
        tag("official_name:left"),
        tag("official_name:right"),
    );
    let is_fixed = tag("name") == fix.fixed_name.as_deref().or(fix.name.as_deref())
        && official_names == get_fixed_official_names(fix);
    if is_fixed {
        return Ok(None);
    }
    let downloaded = [
        &fix.official_name,
        &fix.official_name_left,
        &fix.official_name_right,
    ];
    ensure!(
        tag("name") == fix.name.as_deref() && official_names.iter().eq(downloaded),
        "The way {} changed in OSM since its last download: download the OSM streets again",
        way.id
    );
    for (key, fixed) in [
        ("name", &fix.fixed_name),
        ("official_name", &fix.fixed_official_name),
        ("official_name:left", &fix.fixed_official_name_left),
        ("official_name:right", &fix.fixed_official_name_right),
    ] {
        if let Some(fixed) = fixed {
            way.tags.insert(key.to_string(), fixed.clone());
        }
    }
    Ok(Some(way))
}

/// The path with the corrected `name`; fails when the way in OSM is not a path (see `PATH_HIGHWAYS`) named
/// `name`, e.g. renamed since the paths were listed
fn get_fixed_path(mut way: Way, name: &str, fixed_name: &str) -> Result<Way> {
    let is_path = way
        .tags
        .get("highway")
        .is_some_and(|highway| PATH_HIGHWAYS.split('|').any(|path| path == highway));
    ensure!(
        is_path && way.tags.get("name").map(String::as_str) == Some(name),
        "The way {} changed in OSM since it was read: open the corrections again",
        way.id
    );
    way.tags.insert("name".to_string(), fixed_name.to_string());
    Ok(way)
}

/// Save in OSM, in one changeset, the corrections of `get_name_fixes(id)` of the streets `street_ids` and those
/// of the paths `path_way_ids` along its streets (see `get_path_name_fixes`), then those of the streets in the
/// OSM streets table. The paths are those listed by `get_path_name_fixes`: they are not read from Overpass
/// again, each one is checked in OSM instead (see `get_fixed_path`). A street already corrected in OSM is only corrected in the table. Nothing is saved when
/// a way otherwise changed in OSM since its last download, or while the corrections are sent. Returns the id of
/// the changeset, none when every correction was already in OSM.
pub async fn save_name_fixes(
    id: i32,
    street_ids: &[i32],
    path_way_ids: &[i64],
) -> Result<Option<i64>> {
    let Some(access_token) = get_access_token()? else {
        bail!("OSM edits are not authorized yet");
    };
    let all_fixes = get_name_fixes(id).await?;
    // The paths have the `name` of the streets, corrected the same way (see `get_path_name_fixes`)
    let path_names = all_fixes
        .iter()
        .find_map(|fix| Some((fix.name.clone()?, fix.fixed_name.clone()?)));
    ensure!(
        path_way_ids.is_empty() || path_names.is_some(),
        "No path name to correct"
    );
    let fixes: Vec<NameFix> = all_fixes
        .into_iter()
        .filter(|fix| street_ids.contains(&fix.id))
        .collect();
    ensure!(
        fixes.iter().all(|fix| !fix.is_to_split),
        "A way goes beyond the road segments with the names of its sides: split it in OSM first"
    );
    ensure!(
        !fixes.is_empty() || !path_way_ids.is_empty(),
        "No street name to correct"
    );
    let (client, api_url) = (Client::new(), get_api_url());
    let way_ids: Vec<i64> = fixes
        .iter()
        .map(|fix| fix.way_id)
        .chain(path_way_ids.iter().copied())
        .collect();
    let ways = fetch_ways(&client, &api_url, &way_ids).await?;
    let read_way = |way_id: i64| {
        ways.iter()
            .find(|way| way.id == way_id)
            .cloned()
            .with_context(|| format!("The way {way_id} is no longer in OSM"))
    };
    let mut fixed_ways = fixes
        .iter()
        .map(|fix| get_fixed_way(read_way(fix.way_id)?, fix))
        .collect::<Result<Vec<Option<Way>>>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<Way>>();
    if let Some((name, fixed_name)) = &path_names {
        for &way_id in path_way_ids {
            fixed_ways.push(get_fixed_path(read_way(way_id)?, name, fixed_name)?);
        }
    }
    let changeset_id = if fixed_ways.is_empty() {
        None
    } else {
        Some(
            upload_elements(
                &client,
                &api_url,
                &access_token,
                &CHANGESET_TAGS,
                &fixed_ways.into_iter().map(Element::Way).collect::<Vec<_>>(),
            )
            .await?,
        )
    };
    let pool = get_shared_pool().await;
    for fix in &fixes {
        let [official_name, left, right] = get_fixed_official_names(fix);
        sqlx::query(&format!(
            "UPDATE {} SET name = COALESCE($2, name), official_name = $3, official_name_left = $4, \
             official_name_right = $5 WHERE id = $1",
            get_full_streets_table()
        ))
        .bind(fix.id)
        .bind(&fix.fixed_name)
        .bind(official_name)
        .bind(left)
        .bind(right)
        .execute(&pool)
        .await?;
    }
    Ok(changeset_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn test_get_letters() {
        // (name, other name, whether they only differ by their spelling)
        let cases = [
            ("Rue du Pont Viau", "Rue du Pont-Viau", true),
            ("Rue de l'Eglise", "Rue De L’Église", true),
            ("Rue du Pontmain", "Rue de Pontmain", false),
            ("Boulevard Pie-IX", "Route 125", false),
        ];
        for (name, other, is_same) in cases {
            assert_eq!(get_letters(name) == get_letters(other), is_same, "{name}");
        }
    }

    #[test]
    fn test_get_fixed_tags() {
        // (name, official_name, RQRR name, name to save, official_name to save)
        let cases = [
            (
                Some("Rue de l'Eglise"),
                None,
                "Rue de l'Église",
                Some("Rue de l'Église"),
                None,
            ),
            (None, None, "Rue A", Some("Rue A"), None),
            (
                Some("Rue A"),
                None,
                "Rue A (Nord)",
                None,
                Some("Rue A (Nord)"),
            ),
            (
                Some("Rue a"),
                None,
                "Rue A (Nord)",
                Some("Rue A"),
                Some("Rue A (Nord)"),
            ),
            (
                Some("Rue B"),
                Some("Rue a (Nord)"),
                "Rue A (Nord)",
                None,
                Some("Rue A (Nord)"),
            ),
            (Some("Rue B"), Some("Rue a"), "Rue A", None, Some("Rue A")),
            (Some("Rue B"), None, "Rue A", None, Some("Rue A")),
            (
                Some("Rue B"),
                None,
                "Rue A (Nord)",
                None,
                Some("Rue A (Nord)"),
            ),
            (
                Some("Rue A"),
                Some("Rue A (Nord)"),
                "Rue A (Nord)",
                None,
                None,
            ),
        ];
        for (name, official_name, rqrr_name, fixed_name, fixed_official_name) in cases {
            assert_eq!(
                get_fixed_tags(name, official_name, rqrr_name),
                (
                    fixed_name.map(str::to_string),
                    fixed_official_name.map(str::to_string)
                ),
                "{name:?} {official_name:?} {rqrr_name}"
            );
        }
    }

    #[test]
    fn test_build_paths_query() {
        assert_eq!(
            build_paths_query(&[12, 34], r#"Rue "A""#),
            r#"[out:json][timeout:30];
way(id:12,34)->.streets;
way(around.streets:50)["highway"~"^(footway|path|cycleway)$"]["name"="Rue \"A\""];
out tags;"#
        );
    }

    #[test]
    fn test_parse_path_fixes() {
        let path = |way_id: i64, highway: &str| PathNameFix {
            way_id,
            highway: highway.to_string(),
            name: "Rue a".to_string(),
            fixed_name: "Rue A".to_string(),
        };
        let way = |id: i64, highway: &str| {
            format!(r#"{{"type":"way","id":{id},"tags":{{"highway":"{highway}","name":"Rue a"}}}}"#)
        };
        // (description, ways of the answer, expected corrections)
        let cases = [
            ("no path", vec![], vec![]),
            (
                "sorted by way",
                vec![way(40, "cycleway"), way(30, "footway")],
                vec![path(30, "footway"), path(40, "cycleway")],
            ),
            (
                "without the corrected street",
                vec![way(12, "path"), way(30, "path")],
                vec![path(30, "path")],
            ),
        ];
        for (description, ways, expected) in cases {
            let answer = format!(r#"{{"elements":[{}]}}"#, ways.join(","));
            assert_eq!(
                parse_path_fixes(&answer, "Rue a", "Rue A", &[12]).unwrap(),
                expected,
                "{description}"
            );
        }
        assert!(parse_path_fixes("<html>busy</html>", "Rue a", "Rue A", &[]).is_err());
    }

    #[test]
    fn test_get_fixed_path() {
        let way = |name: &str| Way {
            id: 30,
            version: 2,
            nodes: vec![1, 2],
            tags: BTreeMap::from([
                ("footway".to_string(), "sidewalk".to_string()),
                ("highway".to_string(), "footway".to_string()),
                ("name".to_string(), name.to_string()),
            ]),
        };
        let fixed = |way: Way| get_fixed_path(way, "Rue a", "Rue A").ok();
        assert_eq!(fixed(way("Rue a")), Some(way("Rue A")));
        // Renamed in OSM since it was read
        assert_eq!(fixed(way("Rue B")), None);
        // A street with this name is not a path
        let mut street = way("Rue a");
        street
            .tags
            .insert("highway".to_string(), "residential".to_string());
        assert_eq!(fixed(street), None);
    }

    /// Tags of a way
    type Tags<'a> = &'a [(&'a str, &'a str)];

    /// Correction of the street `Rue a` without official name
    fn fix() -> NameFix {
        NameFix {
            id: 1,
            way_id: 12,
            name: Some("Rue a".to_string()),
            official_name: None,
            official_name_left: None,
            official_name_right: None,
            fixed_name: None,
            fixed_official_name: None,
            fixed_official_name_left: None,
            fixed_official_name_right: None,
            is_to_split: false,
            is_spelling_only: true,
        }
    }

    fn way(tags: Tags) -> Way {
        Way {
            id: 12,
            version: 3,
            nodes: vec![1, 2],
            tags: tags
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    #[test]
    fn test_get_fixed_way_of_a_name_per_side() {
        let (north, south) = ("Rue A (Nord)", "Rue A (Sud)");
        let fixed = [
            ("highway", "residential"),
            ("name", "Rue A"),
            ("official_name", "Rue A (Nord);Rue A (Sud)"),
            ("official_name:left", north),
            ("official_name:right", south),
        ];
        let unnamed: Tags = &[("highway", "residential"), ("name", "Rue a")];
        // (description, tags of the way in the OSM streets table, in OSM when they differ, tags saved: no tags
        // when the way is already corrected)
        let cases: [(&str, Tags, Option<Tags>, Option<Tags>); 5] = [
            ("no official name", unnamed, None, Some(&fixed)),
            (
                "official name of one side for both",
                &[
                    ("highway", "residential"),
                    ("name", "Rue A"),
                    ("official_name", north),
                ],
                None,
                Some(&fixed),
            ),
            (
                "official names of the sides without their list",
                &[
                    ("highway", "residential"),
                    ("name", "Rue A"),
                    ("official_name:left", north),
                    ("official_name:right", south),
                ],
                None,
                Some(&fixed),
            ),
            (
                "official names of the sides in the other order",
                &[
                    ("highway", "residential"),
                    ("name", "Rue A"),
                    ("official_name", "Rue A (Sud);Rue A (Nord)"),
                    ("official_name:left", south),
                    ("official_name:right", north),
                ],
                None,
                Some(&fixed),
            ),
            ("corrected in OSM", unnamed, Some(&fixed), None),
        ];
        for (description, downloaded, in_osm, expected) in cases {
            let tag = |key: &str| {
                let value = downloaded.iter().find(|(tag, _)| *tag == key);
                value.map(|(_, value)| value.to_string())
            };
            let [official_name, official_name_left, official_name_right] = get_official_names(
                tag("official_name").as_deref(),
                tag("official_name:left").as_deref(),
                tag("official_name:right").as_deref(),
            );
            let mut fix = NameFix {
                name: tag("name"),
                official_name,
                official_name_left,
                official_name_right,
                ..fix()
            };
            get_fixed_side_tags(&mut fix, north, south);
            assert_eq!(
                get_fixed_way(way(in_osm.unwrap_or(downloaded)), &fix).unwrap(),
                expected.map(way),
                "{description}"
            );
        }
    }

    #[test]
    fn test_get_fixed_way() {
        let fix = NameFix {
            fixed_name: Some("Rue A".to_string()),
            fixed_official_name: Some("Rue A (Nord)".to_string()),
            ..fix()
        };
        let fixed = [
            ("highway", "residential"),
            ("name", "Rue A"),
            ("official_name", "Rue A (Nord)"),
        ];
        // (tags of the way in OSM, tags saved: none when the way changed since its download, no tags when it is
        // already corrected)
        let cases: [(Tags, Option<Option<Tags>>); 5] = [
            (
                &[("highway", "residential"), ("name", "Rue a")],
                Some(Some(&fixed)),
            ),
            (&fixed, Some(None)),
            (
                &[
                    ("highway", "residential"),
                    ("name", "Rue a"),
                    ("official_name", ""),
                ],
                Some(Some(&fixed)),
            ),
            (&[("highway", "residential"), ("name", "Rue A")], None),
            (&[("name", "Rue a"), ("official_name", "Rue A (Sud)")], None),
        ];
        for (tags, expected) in cases {
            let result = get_fixed_way(way(tags), &fix);
            assert_eq!(
                result.ok(),
                expected.map(|saved| saved.map(way)),
                "{tags:?}"
            );
        }
    }
}
