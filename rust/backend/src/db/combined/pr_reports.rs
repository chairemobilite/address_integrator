//! Corrections of the points of the property registry units to report to the corrected property registry of the
//! Chaire Mobilité, where the points were moved to the building entrances. Not for the official MAMH property
//! registry, which has its points at the centroid of the lot.

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::Row;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::matched_addresses::{MAX_OSM_DISTANCE_M, MIN_WRONG_LOT_DISTANCE_M};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Title of the reports, in the FeatureCollection
const REPORTS_NAME: &str = "Signalements du rôle foncier corrigé de la Chaire Mobilité \
    (pas pour le rôle foncier du MAMH, aux centroïdes des terrains)";

/// Property registry units of the municipality whose OSM address is accepted (see `AddressAction::AcceptOsmButUpdatePr`)
/// farther than `MAX_OSM_DISTANCE_M` from their point, or whose RQA address is accepted (see
/// `AddressAction::AcceptRqa`) at least `MIN_WRONG_LOT_DISTANCE_M` from their point, or whose point was moved by
/// hand on a copy of the property registry (see `move_pr_address`), as a GeoJSON FeatureCollection
/// named for the Chaire Mobilité: each feature is the moved point, or the point of the accepted OSM or RQA address, with the
/// `id_provinc`, civic number and street name of the property registry address, the OSM id or the RQA id
/// (`rqa_id`), the current point of the unit (`pr_lon`, `pr_lat`), the distance in metres and the reason of the
/// accepted OSM point when the feature is on it, of the action of the decision otherwise. The accepted addresses no longer in the OSM or current RQA addresses are left out.
///
/// * `municipality_code` - Municipality of the property registry units
pub async fn get_pr_reports_geojson(municipality_code: i32) -> Result<Value> {
    let row = sqlx::query(&format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'name', $3::text,
            'features', COALESCE(json_agg(json_build_object(
                'type', 'Feature',
                'properties', json_build_object(
                    'id_provinc', d.source_id,
                    'numero', d.civic_number,
                    'odonyme', d.source_street_name,
                    'code_municipalite', d.municipality_code,
                    'osm_id', d.accepted_osm_id,
                    'rqa_id', d.accepted_rqa_id,
                    'pr_lon', ST_X(p.geog::geometry),
                    'pr_lat', ST_Y(p.geog::geometry),
                    'distance_m', round(ST_Distance(p.geog, t.geog)::numeric, 1),
                    'raison_decision',
                        CASE WHEN d.moved_geog IS NULL AND o.geog IS NOT NULL THEN d.accepted_osm_reason
                            ELSE d.reason END
                ),
                'geometry', ST_AsGeoJSON(t.geog::geometry, 7)::json
            ) ORDER BY d.source_street_name, d.civic_number), '[]'))::text
        FROM {decisions} d
        JOIN {units} p ON p.id_provinc = d.source_id
        LEFT JOIN LATERAL (SELECT geog FROM {osm} WHERE osm_id = d.accepted_osm_id LIMIT 1) o ON true
        LEFT JOIN LATERAL (SELECT geog FROM {rqa} WHERE identifiant_unique_adresse = d.accepted_rqa_id
            AND NOT {ended} LIMIT 1) r ON true
        -- The point moved by hand, else the one of the accepted address, and the distance from it within which
        -- the unit is on it
        CROSS JOIN LATERAL (SELECT COALESCE(d.moved_geog, o.geog, r.geog) AS geog,
            CASE WHEN d.moved_geog IS NOT NULL THEN 0 WHEN o.geog IS NOT NULL THEN $2 ELSE $4 END
                AS tolerance) t
        WHERE d.source = 'pr'
            AND (d.accepted_osm_id IS NOT NULL OR d.action = 'accept_rqa' OR d.moved_geog IS NOT NULL)
            AND d.municipality_code = $1
            AND t.geog IS NOT NULL AND NOT ST_DWithin(p.geog, t.geog, t.tolerance)
        "#,
        decisions = get_full_combined_address_decisions_table(),
        units = get_full_property_registry_table(),
        osm = get_full_osm_addresses_table(),
        rqa = get_full_rqa_table(),
        ended = is_ended_sql("date_fin"),
    ))
    .bind(municipality_code)
    .bind(MAX_OSM_DISTANCE_M)
    .bind(REPORTS_NAME)
    .bind(MIN_WRONG_LOT_DISTANCE_M)
    .fetch_one(&get_shared_pool().await)
    .await?;
    serde_json::from_str(row.get(0)).context("Invalid property registry reports GeoJSON")
}
