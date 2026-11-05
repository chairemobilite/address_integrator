//! Corrections of the RQA addresses to report, found automatically and reported by hand (see
//! `address_decisions`): a numeric civic suffix is a unit, an invalid civic suffix is validated by hand (see
//! `corrected_units`), and the units of a property registry range missing in the RQA (see `missing_rqa_units`).

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::Row;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::missing_rqa_units::get_missing_units_features;
use crate::db::get_shared_pool;
use crate::db::rqa::connection::get_full_addresses_table;
use crate::db::rqa::corrected_units::{
    civic_suffix_sql, invalid_suffix_sql, shown_suffix_sql, unit_sql,
};

/// Reported corrections of the current RQA addresses of the municipality, as a GeoJSON FeatureCollection: their id, civic number,
/// civic suffix, unit and odonym, with the kind of correction, the corrected unit and suffix, and the decision
/// taken by hand with its reason. The corrections: a numeric civic suffix (`suffixe_numerique`), moved to the unit
/// when it has none, and an invalid civic suffix (`suffixe_invalide`, e.g. B6), corrected by the `unit` or
/// `suffix` decision. With the units missing in the RQA of the reported property registry addresses
/// (`unite_manquante`).
pub async fn get_reports_geojson(municipality_code: i32) -> Result<Value> {
    let row = sqlx::query(&format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'identifiant_unique_adresse', identifiant_unique_adresse,
                'numero_municipal', numero_municipal,
                'numero_municipal_suffixe', numero_municipal_suffixe,
                'numero_unite', numero_unite,
                'odonyme_recompose_normal', odonyme_recompose_normal,
                'code_municipalite', a.municipality_code,
                'correction', CASE WHEN {invalid} THEN 'suffixe_invalide' ELSE 'suffixe_numerique' END,
                'numero_unite_corrige', {unit},
                'numero_municipal_suffixe_corrige', {suffix},
                'decision', d.action,
                'raison_decision', d.reason
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 7)::json
        ) ORDER BY odonyme_recompose_normal, numero_municipal, numero_municipal_suffixe), '[]'))::text
        FROM {rqa} a
        JOIN {decisions} d ON d.source = 'rqa' AND d.source_id = a.identifiant_unique_adresse AND d.report
        WHERE a.municipality_code = $1 AND date_fin IS NULL AND numero_municipal_suffixe IS NOT NULL
            AND ({shown} IS NULL OR {invalid})
        "#,
        rqa = get_full_addresses_table(),
        decisions = get_full_combined_address_decisions_table(),
        unit = unit_sql("a"),
        suffix = civic_suffix_sql("a"),
        shown = shown_suffix_sql("a"),
        invalid = invalid_suffix_sql("a")
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool(None).await)
    .await?;
    let mut geojson: Value =
        serde_json::from_str(row.get(0)).context("Invalid RQA reports GeoJSON")?;
    if let Some(features) = geojson["features"].as_array_mut() {
        features.extend(get_missing_units_features(municipality_code).await?);
    }
    Ok(geojson)
}
