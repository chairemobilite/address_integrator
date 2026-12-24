//! RQRR road segments and OSM streets whose difference with the other source is accepted (see the
//! `2026_004_createIgnoredDifferences` migration): they no longer differ from the other source, and
//! the street ends lying on them are no longer endpoint gaps. A segment or street whose geometry
//! changed since it was ignored is compared again.

use anyhow::{ensure, Result};
use chrono::{DateTime, TimeZone};
use shared::config;
use std::collections::HashMap;

use super::connection::{get_full_road_segments_table, get_schema};
use super::osm_endpoint_gaps::street_key;
use super::osm_mismatch_reason::StreetSource;
use super::reported_differences::{
    recently_reported_ids_sql, reported_ids_sql, side_names_sql, NOT_FOR_MINISTRY_KINDS_SQL,
};
use crate::db::env_names::qualified_table;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;

/// Ignored differences table
pub(crate) fn get_full_ignored_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value("DB_RQRR_TABLE_IGNORED_DIFFERENCES", "ignored_differences"),
    )
}

/// Fingerprint of a geometry, rounded to about 10 cm so a reimport of the same geometry keeps it
pub(crate) const GEOMETRY_MD5_SQL: &str =
    "md5(ST_AsBinary(ST_SnapToGrid(s.geog::geometry, 0.000001)))";

/// `source` value of the ignored table, table and stable id column of a source
pub(crate) fn source_table(source: StreetSource) -> (&'static str, String, &'static str) {
    match source {
        StreetSource::Rqrr => (
            "rqrr",
            get_full_road_segments_table(),
            "identifiant_unique_reseau_routier",
        ),
        StreetSource::Osm => ("osm", get_full_streets_table(), "osm_id"),
    }
}

/// Subquery of the ids of the ignored RQRR road segments or OSM streets whose geometry did not change
fn ignored_only_ids_sql(source: StreetSource) -> String {
    let (name, table, stable_id) = source_table(source);
    format!(
        "SELECT s.id FROM {table} s JOIN {} i ON i.source = '{name}' AND i.source_id = s.{stable_id} \
         WHERE i.geometry_md5 = {GEOMETRY_MD5_SQL}",
        get_full_ignored_table()
    )
}

/// Subquery of the ids of the RQRR road segments or OSM streets not compared with the other source: the
/// ignored ones, and those reported to the ministry (see `reported_differences`)
pub(crate) fn ignored_ids_sql(source: StreetSource) -> String {
    format!(
        "{} UNION {}",
        ignored_only_ids_sql(source),
        reported_ids_sql(source)
    )
}

/// Whether the difference of the RQRR road segment or OSM street with the other source is ignored
pub async fn is_ignored(source: StreetSource, id: i32) -> Result<bool> {
    let pool = get_shared_pool().await;
    Ok(sqlx::query_scalar(&format!(
        "SELECT EXISTS ({} AND s.id = $1)",
        ignored_only_ids_sql(source)
    ))
    .bind(id)
    .fetch_one(&pool)
    .await?)
}

/// Matching keys (see `street_key`) of the streets of the municipality whose RQRR road segments, or OSM
/// streets, all have their difference with the other source ignored (see `ignored_only_ids_sql`) or
/// reported to the ministry (see `recently_reported_ids_sql`): the absence of the street from the other
/// source is accepted, until the geometry of one of them changes, another one has its name or its report
/// is too old. A street to correct in OSM or to check again later (`NOT_FOR_MINISTRY_KINDS_SQL`) is not
/// accepted. The excluded RQRR sides (see `is_excluded_sql`) and the unnamed OSM streets are not streets of
/// the municipality. The RQRR sides are
/// materialized: their name is a subquery (see `compared_name_sql`), otherwise computed twice for each side,
/// to filter it and to group by it.
pub async fn get_accepted_street_keys(
    source: StreetSource,
    municipality_code: i32,
) -> Result<Vec<String>> {
    let names = match source {
        StreetSource::Rqrr => format!(
            "{} UNION ALL {}",
            side_names_sql("gauche"),
            side_names_sql("droite")
        ),
        StreetSource::Osm => format!(
            "SELECT id, name FROM {} WHERE municipality_code = $1",
            get_full_streets_table()
        ),
    };
    let rows: Vec<(String, bool)> = sqlx::query_as(&format!(
        "WITH names AS MATERIALIZED ({names}) \
         SELECT name, bool_and(id IN ({} UNION {} AND r.kind NOT IN {NOT_FOR_MINISTRY_KINDS_SQL})) FROM names \
         WHERE name IS NOT NULL GROUP BY name",
        ignored_only_ids_sql(source),
        recently_reported_ids_sql(source)
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    // Names written differently in a source can have the same key
    let mut is_accepted_by_key: HashMap<String, bool> = HashMap::new();
    for (name, is_accepted) in rows {
        *is_accepted_by_key
            .entry(street_key(&name, municipality_code))
            .or_insert(true) &= is_accepted;
    }
    Ok(is_accepted_by_key
        .into_iter()
        .filter_map(|(key, is_accepted)| is_accepted.then_some(key))
        .collect())
}

/// Ignore, or stop ignoring, the difference of the RQRR road segment or OSM street with the other source. An
/// error when the road segment or OSM street to ignore no longer exists, e.g. an OSM street removed by a
/// download.
pub async fn set_ignored(source: StreetSource, id: i32, ignored: bool) -> Result<()> {
    let pool = get_shared_pool().await;
    let (name, table, stable_id) = source_table(source);
    let municipality_code = match source {
        StreetSource::Rqrr => "COALESCE(municipality_code_gauche, municipality_code_droite)",
        StreetSource::Osm => "municipality_code",
    };
    let query = if ignored {
        format!(
            "INSERT INTO {} (source, source_id, geometry_md5, municipality_code) \
             SELECT '{name}', {stable_id}, {GEOMETRY_MD5_SQL}, {municipality_code} \
             FROM {table} s WHERE id = $1 \
             ON CONFLICT (source, source_id) \
             DO UPDATE SET geometry_md5 = EXCLUDED.geometry_md5, created_at = NOW()",
            get_full_ignored_table()
        )
    } else {
        format!(
            "DELETE FROM {} WHERE source = '{name}' \
             AND source_id = (SELECT {stable_id} FROM {table} WHERE id = $1)",
            get_full_ignored_table()
        )
    };
    let saved = sqlx::query(&query).bind(id).execute(&pool).await?;
    ensure!(
        !ignored || saved.rows_affected() == 1,
        "Street to ignore not found"
    );
    Ok(())
}

/// Ignored difference that no longer applies: its RQRR road segment or OSM street no longer exists, e.g. an OSM
/// street split or removed in OSM, or its geometry changed since it was ignored
#[derive(Debug, PartialEq)]
pub struct LapsedIgnoredDifference {
    /// `rqrr` or `osm`
    pub source: String,
    /// `identifiant_unique_reseau_routier` of the road segment or `osm_id` of the OSM street
    pub source_id: String,
    /// Local date it was ignored, `YYYY-MM-DD`
    pub ignored_on: String,
}

/// Date, `YYYY-MM-DD`, of a time in the time zone: the one the user of this zone saw it at, which the day of
/// the database session, in UTC, is not in the evening
/// * `epoch_seconds` - Seconds since 1970-01-01 UTC
fn date_in(epoch_seconds: i64, time_zone: &impl TimeZone) -> String {
    DateTime::from_timestamp(epoch_seconds, 0)
        .unwrap_or_default()
        .with_timezone(time_zone)
        .date_naive()
        .to_string()
}

/// Ignored differences of the municipality that no longer apply (see `LapsedIgnoredDifference`), by source and
/// id: what they ignored is compared again, and is to decide again when it still differs
pub async fn get_lapsed_ignored_differences(
    municipality_code: i32,
) -> Result<Vec<LapsedIgnoredDifference>> {
    let lapsed_sql = |source: StreetSource| {
        let (name, table, stable_id) = source_table(source);
        format!(
            "SELECT i.source, i.source_id, EXTRACT(EPOCH FROM i.created_at)::bigint AS ignored_at FROM {} i \
             WHERE i.municipality_code = $1 AND i.source = '{name}' AND NOT EXISTS (\
                 SELECT 1 FROM {table} s WHERE s.{stable_id} = i.source_id AND i.geometry_md5 = {GEOMETRY_MD5_SQL})",
            get_full_ignored_table()
        )
    };
    let rows: Vec<(String, String, i64)> = sqlx::query_as(&format!(
        "{} UNION ALL {} ORDER BY source, source_id",
        lapsed_sql(StreetSource::Rqrr),
        lapsed_sql(StreetSource::Osm)
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(source, source_id, ignored_at)| LapsedIgnoredDifference {
            source,
            source_id,
            ignored_on: date_in(ignored_at, &chrono::Local),
        })
        .collect())
}

/// Ids of the other RQRR road segments or OSM streets ignored with the ignored one, to select them with it:
/// those of the same street name whose geometries touch, e.g. the pieces of a street cut where its number of
/// lanes changes. None when it is not ignored, or alone.
pub async fn get_ignored_group_ids(source: StreetSource, id: i32) -> Result<Vec<i32>> {
    let (name, table, stable_id) = source_table(source);
    let street_name = match source {
        StreetSource::Rqrr => "odonyme_recompose_normal_gauche",
        StreetSource::Osm => "name",
    };
    let rows: Vec<i32> = sqlx::query_scalar(&format!(
        r#"
        WITH located AS (
            SELECT s.id, COALESCE(s.{street_name}, '') AS name, s.geog
            FROM {ignored} i JOIN {table} s ON s.{stable_id} = i.source_id
            WHERE i.source = '{name}' AND i.municipality_code = (
                SELECT other.municipality_code FROM {ignored} other
                JOIN {table} selected ON selected.{stable_id} = other.source_id
                WHERE other.source = '{name}' AND selected.id = $1
            )
        ), clustered AS (
            SELECT id, name, ST_ClusterDBSCAN(geog::geometry, 0, 1) OVER (PARTITION BY name) AS cluster
            FROM located
        )
        SELECT c.id FROM clustered c
        JOIN clustered selected ON selected.name = c.name AND selected.cluster = c.cluster
        WHERE selected.id = $1 AND c.id <> $1 ORDER BY c.id
        "#,
        ignored = get_full_ignored_table()
    ))
    .bind(id)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn test_date_in() {
        // 2026-12-24 00:41:18 UTC
        let epoch_seconds = 1_798_072_878;
        // (name, hours east of UTC, expected date)
        let cases = [
            ("UTC", 0, "2026-12-24"),
            ("evening west of UTC", -5, "2026-12-23"),
            ("east of UTC", 9, "2026-12-24"),
        ];
        for (name, hours, expected) in cases {
            let time_zone = FixedOffset::east_opt(hours * 3600).unwrap();
            assert_eq!(date_in(epoch_seconds, &time_zone), expected, "{name}");
        }
    }
}
