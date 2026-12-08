//! Corrections of Odonymie Québec reported during the street validation, to send to the Commission de
//! toponymie (see the `2026_004_createReportedDifferences` migration), e.g. a missing discriminator.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use shared::config;
use sqlx::Row;

use super::connection::get_schema;
use crate::db::env_names::qualified_table;
use crate::db::get_shared_pool;
use crate::db::rqrr::connection::get_full_road_segments_table as get_full_rqrr_table;
use crate::db::rqrr::queries::is_ended_sql;

/// Reported differences table
fn get_full_reported_table() -> String {
    qualified_table(
        get_schema(),
        &config::get_env_value(
            "DB_QUEBEC_ODONYMS_TABLE_REPORTED_DIFFERENCES",
            "reported_differences",
        ),
    )
}

/// Correction to report for an Odonymie Québec odonym of a municipality
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QoReport {
    pub odonym: String,
    /// `missing_discriminator`: the RQRR streets `rqrr_names` of this name have a discriminator
    pub kind: String,
    pub rqrr_names: Vec<String>,
    pub note: Option<String>,
}

/// Reports of the municipality
pub async fn get_reports(municipality_code: i32) -> Result<Vec<QoReport>> {
    let rows = sqlx::query(&format!(
        "SELECT odonym, kind::text, rqrr_names, note FROM {} WHERE municipality_code = $1 ORDER BY odonym",
        get_full_reported_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| QoReport {
            odonym: row.get(0),
            kind: row.get(1),
            rqrr_names: row.get(2),
            note: row.get(3),
        })
        .collect())
}

/// Report the odonym, replacing its previous report
pub async fn set_report(municipality_code: i32, report: QoReport) -> Result<()> {
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, odonym, kind, rqrr_names, note) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (municipality_code, odonym) DO UPDATE SET kind = EXCLUDED.kind, \
         rqrr_names = EXCLUDED.rqrr_names, note = EXCLUDED.note, reported_at = NULL, created_at = NOW()",
        get_full_reported_table()
    ))
    .bind(municipality_code)
    .bind(&report.odonym)
    .bind(&report.kind)
    .bind(&report.rqrr_names)
    .bind(&report.note)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// Delete the report of the odonym
pub async fn delete_report(municipality_code: i32, odonym: &str) -> Result<()> {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1 AND odonym = $2",
        get_full_reported_table()
    ))
    .bind(municipality_code)
    .bind(odonym)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// Reports of the municipality to send to the Commission de toponymie, as a GeoJSON FeatureCollection:
/// one feature per RQRR name of each report, with the geometry of its RQRR road segments
pub async fn get_reports_geojson(municipality_code: i32) -> Result<String> {
    let row = sqlx::query(&format!(
        r#"
        WITH names AS (
            SELECT r.*, unnest(r.rqrr_names) AS rqrr_name FROM {reported} r WHERE r.municipality_code = $1
        ), features AS (
            SELECT n.odonym, n.rqrr_name, n.municipality_code, n.kind, n.note, n.created_at, n.reported_at,
                ST_Collect(s.geog::geometry) AS geom
            FROM names n JOIN {rqrr} s ON NOT {ended} AND ((s.municipality_code_gauche = $1
                AND s.odonyme_recompose_normal_gauche = n.rqrr_name)
                OR (s.municipality_code_droite = $1 AND s.odonyme_recompose_normal_droite = n.rqrr_name))
            GROUP BY 1, 2, 3, 4, 5, 6, 7
        )
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'odonyme_oq', odonym,
                'odonyme_rqrr', rqrr_name,
                'code_municipalite', municipality_code,
                'correction', kind,
                'note', note,
                'signale_le', created_at,
                'envoye_le', reported_at
            ),
            'geometry', ST_AsGeoJSON(geom, 7)::json
        ) ORDER BY odonym, rqrr_name), '[]'))::text
        FROM features
        "#,
        reported = get_full_reported_table(),
        rqrr = get_full_rqrr_table(),
        ended = is_ended_sql("s.date_fin")
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?;
    Ok(row.get(0))
}
