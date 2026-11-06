//! RQRR road segments and OSM streets whose difference with the other source is accepted (see the
//! `2026_004_createIgnoredDifferences` migration): they no longer differ from the other source, and
//! the street ends lying on them are no longer endpoint gaps. A segment or street whose geometry
//! changed since it was ignored is compared again.

use anyhow::Result;
use shared::config;

use super::connection::{get_full_road_segments_table, get_schema};
use super::osm_mismatch_reason::StreetSource;
use super::reported_differences::reported_ids_sql;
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
    let pool = get_shared_pool(None).await;
    Ok(sqlx::query_scalar(&format!(
        "SELECT EXISTS ({} AND s.id = $1)",
        ignored_only_ids_sql(source)
    ))
    .bind(id)
    .fetch_one(&pool)
    .await?)
}

/// Ignore, or stop ignoring, the difference of the RQRR road segment or OSM street with the other source
pub async fn set_ignored(source: StreetSource, id: i32, ignored: bool) -> Result<()> {
    let pool = get_shared_pool(None).await;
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
    sqlx::query(&query).bind(id).execute(&pool).await?;
    Ok(())
}
