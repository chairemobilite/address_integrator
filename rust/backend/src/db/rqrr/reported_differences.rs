//! Corrections reported from the map (see the `2026_005_createReportedDifferences` migration): to send to
//! the ministry, a RQRR road segment that no longer exists or whose geometry is to correct, or an OSM
//! street missing from the RQRR; to make in OSM, an OSM street to correct; or to check again later (postponed),
//! a difference of a street proposed or under construction. A reported segment or street no longer differs
//! from the other source (see `ignored_ids_sql`), until its geometry changes.

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use shared::config;
use sqlx::Row;
use std::collections::BTreeMap;

use super::connection::{get_full_road_segments_table, get_schema};
use super::ignored_differences::{ignored_ids_sql, source_table, GEOMETRY_MD5_SQL};
use super::osm_mismatch_reason::StreetSource;
use super::queries::{compared_name_sql, is_excluded_sql};
use crate::db::env_names::qualified_table;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::utils::street_names::parse_street;

/// Reported differences table
pub(crate) fn get_full_reported_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value("DB_RQRR_TABLE_REPORTED_DIFFERENCES", "reported_differences"),
    )
}

/// Correction to report for a RQRR road segment or an OSM street
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    /// For a RQRR segment, `removed` (no longer exists), `geometry` (partly gone or misplaced),
    /// `rqrr_missing_discriminator` (given in the note), `qo_discriminator` (differing from the Odonymie
    /// Québec one), `odonym` (not a standard street name, or wrong for the whole street) or `other_street`
    /// (name of another street than the one of the segment, given in the note); for an OSM street,
    /// `missing` (no RQRR segment) or `osm_fix` (to correct in OSM); for both, `postponed` (to check again
    /// later, e.g. a street proposed or under construction)
    pub kind: String,
    pub note: Option<String>,
}

/// Subquery of the ids of the reported RQRR road segments or OSM streets whose geometry did not change
pub(crate) fn reported_ids_sql(source: StreetSource) -> String {
    let (name, table, stable_id) = source_table(source);
    format!(
        "SELECT s.id FROM {table} s JOIN {} r ON r.source = '{name}' AND r.source_id = s.{stable_id}::text \
         WHERE r.geometry_md5 = {GEOMETRY_MD5_SQL}",
        get_full_reported_table()
    )
}

/// Time during which nothing else is to do for a reported street: after it, the street is to validate again,
/// its source may have been corrected since. Chosen by us: the RQRR is published every few months, and a
/// correction sent to the ministry is not in the next version.
const REPORT_VALIDITY_SQL: &str = "INTERVAL '1 year'";

/// Subquery of the ids of the RQRR road segments or OSM streets reported for less than
/// `REPORT_VALIDITY_SQL` (see `reported_ids_sql`)
pub(super) fn recently_reported_ids_sql(source: StreetSource) -> String {
    format!(
        "{} AND r.created_at > NOW() - {REPORT_VALIDITY_SQL}",
        reported_ids_sql(source)
    )
}

/// Subquery of the ids of the RQRR road segments reported for having the name of another street (see
/// `reported_ids_sql`): the OSM street along them has the right name
pub(crate) fn other_street_ids_sql() -> String {
    format!(
        "{} AND r.kind = 'other_street'",
        reported_ids_sql(StreetSource::Rqrr)
    )
}

/// Subquery of the ids of the RQRR road segments reported as no longer existing (see `reported_ids_sql`)
pub(crate) fn removed_ids_sql() -> String {
    format!(
        "{} AND r.kind = 'removed'",
        reported_ids_sql(StreetSource::Rqrr)
    )
}

/// Subquery of the ids of the RQRR road segments postponed, to check again later (see
/// `recently_reported_ids_sql`), e.g. those of a proposed street not built yet
pub(crate) fn postponed_ids_sql() -> String {
    format!(
        "{} AND r.kind = 'postponed'",
        recently_reported_ids_sql(StreetSource::Rqrr)
    )
}

/// Report of the RQRR road segment or OSM street, `None` when not reported or when its geometry changed
pub async fn get_report(source: StreetSource, id: i32) -> Result<Option<Report>> {
    let (name, table, stable_id) = source_table(source);
    let row = sqlx::query(&format!(
        "SELECT r.kind::text, r.note FROM {table} s \
         JOIN {} r ON r.source = '{name}' AND r.source_id = s.{stable_id}::text \
         WHERE s.id = $1 AND r.geometry_md5 = {GEOMETRY_MD5_SQL}",
        get_full_reported_table()
    ))
    .bind(id)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    Ok(row.map(|row| Report {
        kind: row.get(0),
        note: row.get(1),
    }))
}

/// Kinds of report of a RQRR road segment (see `Report`)
const RQRR_KINDS: [&str; 7] = [
    "removed",
    "geometry",
    "rqrr_missing_discriminator",
    "qo_discriminator",
    "odonym",
    "other_street",
    "postponed",
];
/// Kinds of report of an OSM street (see `Report`)
const OSM_KINDS: [&str; 3] = ["missing", "osm_fix", "postponed"];

/// Kinds of report that are not sent to the ministry: an OSM street to correct in OSM, and a difference to
/// check again later
pub(super) const NOT_FOR_MINISTRY_KINDS_SQL: &str = "('osm_fix', 'postponed')";

/// Report the RQRR road segment or OSM street, replacing its previous report, or delete its report when
/// `None`. An error when the kind of the report is not one of its source, or when the road segment or OSM
/// street to report no longer exists, e.g. an OSM street removed by a download.
pub async fn set_report(source: StreetSource, id: i32, report: Option<Report>) -> Result<()> {
    if let Some(report) = &report {
        let kinds: &[&str] = match source {
            StreetSource::Rqrr => &RQRR_KINDS,
            StreetSource::Osm => &OSM_KINDS,
        };
        ensure!(
            kinds.contains(&report.kind.as_str()),
            "Report kind {} not accepted for this source",
            report.kind
        );
    }
    let (name, table, stable_id) = source_table(source);
    let municipality_code = match source {
        StreetSource::Rqrr => "COALESCE(municipality_code_gauche, municipality_code_droite)",
        StreetSource::Osm => "municipality_code",
    };
    let query = match report {
        Some(_) => format!(
            "INSERT INTO {} (source, source_id, geometry_md5, municipality_code, kind, note) \
             SELECT '{name}', {stable_id}::text, {GEOMETRY_MD5_SQL}, {municipality_code}, $2, $3 \
             FROM {table} s WHERE id = $1 \
             ON CONFLICT (source, source_id) DO UPDATE SET geometry_md5 = EXCLUDED.geometry_md5, \
             kind = EXCLUDED.kind, note = EXCLUDED.note, reported_at = NULL, created_at = NOW()",
            get_full_reported_table()
        ),
        None => format!(
            "DELETE FROM {} WHERE source = '{name}' \
             AND source_id = (SELECT {stable_id}::text FROM {table} WHERE id = $1)",
            get_full_reported_table()
        ),
    };
    let is_reported = report.is_some();
    let (kind, note) = report.map_or((None, None), |r| (Some(r.kind), r.note));
    let saved = sqlx::query(&query)
        .bind(id)
        .bind(kind)
        .bind(note)
        .execute(&get_shared_pool().await)
        .await?;
    ensure!(
        !is_reported || saved.rows_affected() == 1,
        "Street to report not found"
    );
    Ok(())
}

/// Kinds of report correcting the name of the whole street: one reported segment reports the street
const STREET_NAME_KINDS_SQL: &str = "('rqrr_missing_discriminator', 'qo_discriminator', 'odonym')";

/// Query of the id and name (see `compared_name_sql`) of the RQRR road segments with a side in the
/// municipality `$1`, except the excluded sides (see `is_excluded_sql`)
/// * `side` - "gauche" or "droite"
pub(super) fn side_names_sql(side: &str) -> String {
    format!(
        "SELECT id, {} AS name FROM {} WHERE municipality_code_{side} = $1 AND NOT {}",
        compared_name_sql(side),
        get_full_road_segments_table(),
        is_excluded_sql(side)
    )
}

/// Names (see `compared_name_sql`) of the RQRR streets of the municipality whose road segments are all
/// reported to the ministry (see `recently_reported_ids_sql`, `NOT_FOR_MINISTRY_KINDS_SQL`), e.g. a street
/// that no longer exists, or with a segment reported for its name (`STREET_NAME_KINDS_SQL`): nothing else to
/// do for them
pub async fn get_reported_rqrr_names(municipality_code: i32) -> Result<Vec<String>> {
    let rows = sqlx::query(&format!(
        "SELECT name FROM ({} UNION ALL {}) AS sides GROUP BY name \
         HAVING bool_and(id IN ({reported} AND r.kind NOT IN {NOT_FOR_MINISTRY_KINDS_SQL})) OR bool_or(id IN ({reported} AND r.kind IN {STREET_NAME_KINDS_SQL}))",
        side_names_sql("gauche"),
        side_names_sql("droite"),
        reported = recently_reported_ids_sql(StreetSource::Rqrr)
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}

/// Names (see `compared_name_sql`) of the RQRR streets of the municipality whose road segments are all
/// postponed (see `postponed_ids_sql`), e.g. a proposed street not built yet: the street is not combined, and
/// is to validate once the time of its report is over
pub async fn get_postponed_rqrr_names(municipality_code: i32) -> Result<Vec<String>> {
    let rows = sqlx::query(&format!(
        "SELECT name FROM ({} UNION ALL {}) AS sides GROUP BY name HAVING bool_and(id IN ({})) ORDER BY name",
        side_names_sql("gauche"),
        side_names_sql("droite"),
        postponed_ids_sql()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}

/// Normalized names (see `parse_street`) of the streets of the municipality with a report to send to the
/// ministry (see `reported_ids_sql`): a RQRR street with a reported road segment, or an OSM street
/// reported as missing from the RQRR
pub async fn get_reported_street_keys(municipality_code: i32) -> Result<Vec<String>> {
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT name FROM ( \
            SELECT name FROM ({} UNION ALL {}) AS sides \
            WHERE id IN ({} AND r.kind NOT IN {NOT_FOR_MINISTRY_KINDS_SQL}) \
            UNION ALL \
            SELECT name FROM {} WHERE municipality_code = $1 \
            AND id IN ({} AND r.kind NOT IN {NOT_FOR_MINISTRY_KINDS_SQL}) \
         ) AS reported WHERE name IS NOT NULL ORDER BY name",
        side_names_sql("gauche"),
        side_names_sql("droite"),
        reported_ids_sql(StreetSource::Rqrr),
        get_full_streets_table(),
        reported_ids_sql(StreetSource::Osm)
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    rows.iter()
        .map(|row| Ok(parse_street(row.get(0), municipality_code)?.normalized))
        .collect()
}

/// Normalized names (see `parse_street`) of the OSM streets of the municipality reported as missing from
/// the RQRR (see `recently_reported_ids_sql`), the others of the same name being ignored (see
/// `ignored_ids_sql`): nothing else to do for them when they are not in the RQRR
pub async fn get_reported_missing_osm_keys(municipality_code: i32) -> Result<Vec<String>> {
    let rows = sqlx::query(&format!(
        "SELECT name, bool_and(id IN ({})) AND bool_or(id IN ({} AND r.kind = 'missing')) FROM {} \
         WHERE municipality_code = $1 AND name IS NOT NULL GROUP BY name",
        ignored_ids_sql(StreetSource::Osm),
        recently_reported_ids_sql(StreetSource::Osm),
        get_full_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    // Names written differently in OSM can have the same normalized name
    let mut is_reported_by_key: BTreeMap<String, bool> = BTreeMap::new();
    for row in rows {
        let key = parse_street(row.get(0), municipality_code)?.normalized;
        *is_reported_by_key.entry(key).or_insert(true) &= row.get::<bool, _>(1);
    }
    Ok(is_reported_by_key
        .into_iter()
        .filter_map(|(key, is_reported)| is_reported.then_some(key))
        .collect())
}

/// `reports` CTE of the reports of the municipality `$1` with the id, names and geometry of their RQRR road
/// segment or OSM street, and their `intervention`: the reports of the same source, kind, note and street name
/// whose geometries touch are one correction, e.g. the road segments of a street cut at each bridge. The
/// interventions are numbered from 1, apart for the reports that are not sent to the ministry
/// (`NOT_FOR_MINISTRY_KINDS_SQL`).
fn reports_cte() -> String {
    format!(
        r#"
        WITH located AS (
            SELECT r.*, s.identifiant_unique_reseau_routier, NULL::text AS osm_id,
                s.odonyme_recompose_normal_gauche AS odonyme_gauche,
                s.odonyme_recompose_normal_droite AS odonyme_droite, s.geog
            FROM {reported} r JOIN {rqrr} s ON s.identifiant_unique_reseau_routier = r.source_id
            WHERE r.source = 'rqrr' AND r.municipality_code = $1
            UNION ALL
            SELECT r.*, NULL, s.osm_id, s.name, s.name, s.geog
            FROM {reported} r JOIN {osm} s ON s.osm_id::text = r.source_id
            WHERE r.source = 'osm' AND r.municipality_code = $1
        ), clustered AS (
            SELECT *, ST_ClusterDBSCAN(geog::geometry, 0, 1) OVER same_correction AS cluster
            FROM located
            WINDOW same_correction AS (
                PARTITION BY source, kind, COALESCE(note, ''), COALESCE(odonyme_gauche, '')
            )
        ), reports AS (
            SELECT *, dense_rank() OVER (
                PARTITION BY kind IN {NOT_FOR_MINISTRY_KINDS_SQL}
                ORDER BY source, kind, COALESCE(note, ''), COALESCE(odonyme_gauche, ''), cluster
            ) AS intervention
            FROM clustered
        )
        "#,
        reported = get_full_reported_table(),
        rqrr = get_full_road_segments_table(),
        osm = get_full_streets_table()
    )
}

/// Ids of the other RQRR road segments or OSM streets of the correction of the reported one (see
/// `reports_cte`), to select them with it: none when it is not reported, or alone in its correction
pub async fn get_report_group_ids(source: StreetSource, id: i32) -> Result<Vec<i32>> {
    let pool = get_shared_pool().await;
    let (name, table, stable_id) = source_table(source);
    let municipality_code: Option<i32> = sqlx::query_scalar(&format!(
        "SELECT r.municipality_code FROM {} r JOIN {table} s ON s.{stable_id}::text = r.source_id \
         WHERE r.source = '{name}' AND s.id = $1",
        get_full_reported_table()
    ))
    .bind(id)
    .fetch_optional(&pool)
    .await?;
    let Some(municipality_code) = municipality_code else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query(&format!(
        "{} SELECT s.id FROM reports r \
         JOIN reports selected ON selected.source = r.source AND selected.intervention = r.intervention \
             AND (selected.kind IN {NOT_FOR_MINISTRY_KINDS_SQL}) = (r.kind IN {NOT_FOR_MINISTRY_KINDS_SQL}) \
         JOIN {table} selected_street ON selected_street.{stable_id}::text = selected.source_id \
         JOIN {table} s ON s.{stable_id}::text = r.source_id \
         WHERE r.source = '{name}' AND selected_street.id = $2 AND s.id <> $2 ORDER BY s.id",
        reports_cte()
    ))
    .bind(municipality_code)
    .bind(id)
    .fetch_all(&pool)
    .await?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}

/// Numbers of corrections reported in a municipality, see `get_intervention_counts`
#[derive(Debug, PartialEq, Eq)]
pub struct InterventionCounts {
    /// Corrections to send to the ministry
    pub ministry: usize,
    /// Corrections to make in OSM
    pub osm: usize,
}

/// Numbers of corrections reported in the municipality, the reports of road segments or streets following each
/// other counting once (see `reports_cte`)
pub async fn get_intervention_counts(municipality_code: i32) -> Result<InterventionCounts> {
    let row = sqlx::query(&format!(
        "{} SELECT COUNT(DISTINCT intervention) FILTER (WHERE kind NOT IN {NOT_FOR_MINISTRY_KINDS_SQL}), \
         COUNT(DISTINCT intervention) FILTER (WHERE kind = 'osm_fix') FROM reports",
        reports_cte()
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?;
    Ok(InterventionCounts {
        ministry: usize::try_from(row.get::<i64, _>(0))?,
        osm: usize::try_from(row.get::<i64, _>(1))?,
    })
}

/// Reports of the municipality to send to the ministry, as a GeoJSON FeatureCollection: the RQRR segments
/// with their RQRR id and odonyms, the OSM streets missing from the RQRR with their OSM id and name (the
/// geometry of the segment to add), and the kind, note, dates and intervention number (see `reports_cte`)
/// of each report
pub async fn get_reports_geojson(municipality_code: i32) -> Result<String> {
    let row = sqlx::query(&format!(
        r#"
        {}
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'identifiant_unique_reseau_routier', identifiant_unique_reseau_routier,
                'osm_id', osm_id,
                'odonyme_gauche', odonyme_gauche,
                'odonyme_droite', odonyme_droite,
                'code_municipalite', municipality_code,
                'correction', kind,
                'intervention', intervention,
                'note', note,
                'signale_le', created_at,
                'envoye_le', reported_at
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 7)::json
        ) ORDER BY source, source_id), '[]'))::text
        FROM reports WHERE kind NOT IN {NOT_FOR_MINISTRY_KINDS_SQL}
        "#,
        reports_cte()
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?;
    Ok(row.get(0))
}
