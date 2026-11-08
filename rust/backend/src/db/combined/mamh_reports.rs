//! Errors of the property registry addresses to report to the MAMH, which produces the property registry (see
//! `AddressAction::ReportMamh`): street name, civic number or point, e.g. a civic number out of the sequence of its
//! street (see `matched_addresses::sequence`).

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::Row;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;

/// Title of the reports, in the FeatureCollection
const REPORTS_NAME: &str = "Signalements au MAMH du rôle foncier";

/// Property registry addresses of the municipality reported to the MAMH, as a GeoJSON FeatureCollection: each
/// feature is the point of the unit, with the `id_provinc`, civic number and street name of the property registry
/// address, the other decision on it and the reason of the decision (e.g. the right street name).
///
/// * `municipality_code` - Municipality of the property registry units
pub async fn get_mamh_reports_geojson(municipality_code: i32) -> Result<Value> {
    let row = sqlx::query(&format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'name', $2::text,
            'features', COALESCE(json_agg(json_build_object(
                'type', 'Feature',
                'properties', json_build_object(
                    'id_provinc', d.source_id,
                    'numero', d.civic_number,
                    'odonyme', d.source_street_name,
                    'code_municipalite', d.municipality_code,
                    'decision', d.action,
                    'raison_decision', d.reason
                ),
                'geometry', ST_AsGeoJSON(p.geog::geometry, 7)::json
            ) ORDER BY d.source_street_name, d.civic_number), '[]'))::text
        FROM {decisions} d
        LEFT JOIN {units} p ON p.id_provinc = d.source_id
        WHERE d.source = 'pr' AND d.report_mamh AND d.municipality_code = $1
        "#,
        decisions = get_full_combined_address_decisions_table(),
        units = get_full_property_registry_table(),
    ))
    .bind(municipality_code)
    .bind(REPORTS_NAME)
    .fetch_one(&get_shared_pool(None).await)
    .await?;
    serde_json::from_str(row.get(0)).context("Invalid MAMH reports GeoJSON")
}
