//! Errors of the property registry addresses to report to the MAMH, which produces the property registry (see
//! `AddressAction::ReportMamh`): street name, civic number or point, e.g. a civic number out of the sequence of its
//! street (see `matched_addresses::sequence`), or address of the RQA which the property registry lacks.

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;

use crate::db::combined::address_decisions::DecidedAddress;
use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::matched_addresses::set_ignored_decisions;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use shared::types::address_validation::MATRICULE_LENGTH;

/// Title of the reports, in the FeatureCollection
const REPORTS_NAME: &str = "Signalements au MAMH du rôle foncier";

/// Addresses of the municipality reported to the MAMH, as a GeoJSON FeatureCollection, each feature with its
/// `source`, the other decision on it with its reason, and the reason of the report (e.g. the right street name):
/// - `pr`: property registry address, at the point of its unit, with its `id_provinc`, civic number and street name
///   in the property registry
/// - `rqa`: RQA address which the property registry lacks, at its RQA point or at the point moved by hand on its
///   door, with its `identifiant_unique_adresse`, civic number and street name in the RQA, and the `id_provinc`
///   of the property registry unit of its matricule, if any: the unit lacking the address
///
/// * `municipality_code` - Municipality of the addresses
pub async fn get_mamh_reports_geojson(municipality_code: i32) -> Result<Value> {
    let row = sqlx::query(&format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'name', $2::text,
            'features', COALESCE(json_agg(json_build_object(
                'type', 'Feature',
                'properties', json_build_object(
                    'source', s.source,
                    'id_provinc', s.id_provinc,
                    'identifiant_unique_adresse', s.rqa_id,
                    'numero', s.civic_number,
                    'odonyme', s.source_street_name,
                    'code_municipalite', s.municipality_code,
                    'decision', s.action,
                    'raison_decision', s.reason,
                    'raison_signalement', s.report_mamh_reason
                ),
                'geometry', ST_AsGeoJSON(s.geog::geometry, 7)::json
            ) ORDER BY s.source_street_name, s.civic_number, s.source), '[]'))::text
        FROM (
            SELECT d.source, d.source_id AS id_provinc, NULL AS rqa_id, d.civic_number, d.source_street_name,
                d.municipality_code, d.action, d.reason, d.report_mamh_reason, p.geog
            FROM {decisions} d
            LEFT JOIN {units} p ON p.id_provinc = d.source_id
            WHERE d.source = 'pr' AND d.report_mamh AND d.municipality_code = $1
            UNION ALL
            SELECT d.source, (SELECT min(p.id_provinc) FROM {units} p WHERE p.code_int = d.municipality_code
                    AND right(p.id_provinc, {MATRICULE_LENGTH}) = r.matricule_unite_evaluation),
                d.source_id, d.civic_number, d.source_street_name, d.municipality_code, d.action, d.reason,
                d.report_mamh_reason, COALESCE(d.moved_geog, r.geog)
            FROM {decisions} d
            LEFT JOIN {rqa} r ON r.identifiant_unique_adresse = d.source_id AND NOT {ended}
            WHERE d.source = 'rqa' AND d.report_mamh AND d.municipality_code = $1
        ) s
        "#,
        decisions = get_full_combined_address_decisions_table(),
        units = get_full_property_registry_table(),
        rqa = get_full_rqa_table(),
        ended = is_ended_sql("r.date_fin"),
    ))
    .bind(municipality_code)
    .bind(REPORTS_NAME)
    .fetch_one(&get_shared_pool().await)
    .await?;
    let mut geojson: Value =
        serde_json::from_str(row.get(0)).context("Invalid MAMH reports GeoJSON")?;
    if let Some(features) = geojson["features"].as_array_mut() {
        set_ignored_decisions(municipality_code, features, |report| {
            DecidedAddress::deserialize(report).ok()
        })
        .await?;
    }
    Ok(geojson)
}
