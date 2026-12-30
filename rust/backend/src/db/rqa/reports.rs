//! Corrections of the RQA addresses to report, found automatically and reported by hand (see
//! `address_decisions`): a numeric civic suffix is a unit, an invalid civic suffix is validated by hand (see
//! `corrected_units`), the units of a property registry range missing in the RQA (see `missing_rqa_units`), and
//! the civic numbers of a property registry range missing in the RQA kept by hand (see `AddressAction::Keep`), and
//! the RQA addresses reported by hand without such a correction (e.g. their building no longer exists).

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::Row;

use crate::db::combined::address_decisions::DecidedAddress;
use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::matched_addresses::set_ignored_decisions;
use crate::db::combined::missing_rqa_units::get_missing_units_features;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::rqa::connection::get_full_addresses_table;
use crate::db::rqa::corrected_units::{
    civic_suffix_sql, invalid_suffix_sql, shown_suffix_sql, unit_sql,
};

/// Reported corrections of the current RQA addresses of the municipality, as a GeoJSON FeatureCollection: their id, civic number,
/// civic suffix, unit and odonym, with the kind of correction, the corrected unit and suffix, and the decision
/// taken by hand with its reason. The corrections: a numeric civic suffix (`suffixe_numerique`), moved to the unit
/// when it has none, and an invalid civic suffix (`suffixe_invalide`, e.g. B6), corrected by the `unit` or
/// `suffix` decision. With the units missing in the RQA of the reported property registry addresses
/// (`unite_manquante`), the kept civic numbers missing in the RQA (`adresse_manquante`, see
/// `kept_addresses_features`), and the other RQA addresses reported by hand (`adresse_signalee`, see
/// `reported_addresses_features`).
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
                'raison_decision', d.reason,
                'raison_signalement', d.report_reason
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 7)::json
        ) ORDER BY odonyme_recompose_normal, numero_municipal, numero_municipal_suffixe), '[]'))::text
        FROM {rqa} a
        JOIN {decisions} d ON d.source = 'rqa' AND d.source_id = a.identifiant_unique_adresse AND d.report
        WHERE a.municipality_code = $1 AND NOT {ended} AND numero_municipal_suffixe IS NOT NULL
            AND ({shown} IS NULL OR {invalid})
        "#,
        rqa = get_full_addresses_table(),
        ended = is_ended_sql("date_fin"),
        decisions = get_full_combined_address_decisions_table(),
        unit = unit_sql("a"),
        suffix = civic_suffix_sql("a"),
        shown = shown_suffix_sql("a"),
        invalid = invalid_suffix_sql("a")
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?;
    let mut geojson: Value =
        serde_json::from_str(row.get(0)).context("Invalid RQA reports GeoJSON")?;
    if let Some(features) = geojson["features"].as_array_mut() {
        features.extend(get_missing_units_features(municipality_code).await?);
        features.extend(kept_addresses_features(municipality_code).await?);
        features.extend(reported_addresses_features(municipality_code).await?);
        set_ignored_decisions(municipality_code, features, |report| {
            Some(DecidedAddress::Rqa {
                identifiant_unique_adresse: report["identifiant_unique_adresse"]
                    .as_str()?
                    .to_string(),
            })
        })
        .await?;
    }
    Ok(geojson)
}

/// Current RQA addresses of the municipality reported by hand without correction of their civic suffix (e.g. their
/// building no longer exists, see the reason of the report), as GeoJSON features at their RQA point, or at their
/// point moved by hand, with the same properties as the RQA reports: correction `adresse_signalee`
async fn reported_addresses_features(municipality_code: i32) -> Result<Vec<Value>> {
    let row = sqlx::query(&format!(
        r#"
        SELECT COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'identifiant_unique_adresse', identifiant_unique_adresse,
                'numero_municipal', numero_municipal,
                'numero_municipal_suffixe', numero_municipal_suffixe,
                'numero_unite', numero_unite,
                'odonyme_recompose_normal', odonyme_recompose_normal,
                'code_municipalite', a.municipality_code,
                'correction', 'adresse_signalee',
                'numero_unite_corrige', NULL,
                'numero_municipal_suffixe_corrige', NULL,
                'decision', d.action,
                'raison_decision', d.reason,
                'raison_signalement', d.report_reason
            ),
            'geometry', ST_AsGeoJSON(COALESCE(d.moved_geog, a.geog)::geometry, 7)::json
        ) ORDER BY odonyme_recompose_normal, numero_municipal, numero_municipal_suffixe, numero_unite), '[]')::text
        FROM {rqa} a
        JOIN {decisions} d ON d.source = 'rqa' AND d.source_id = a.identifiant_unique_adresse AND d.report
        WHERE a.municipality_code = $1 AND NOT {ended}
            AND NOT COALESCE(numero_municipal_suffixe IS NOT NULL AND ({shown} IS NULL OR {invalid}), false)
        "#,
        rqa = get_full_addresses_table(),
        ended = is_ended_sql("date_fin"),
        decisions = get_full_combined_address_decisions_table(),
        shown = shown_suffix_sql("a"),
        invalid = invalid_suffix_sql("a")
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?;
    serde_json::from_str(row.get(0)).context("Invalid reported addresses GeoJSON")
}

/// Civic numbers of property registry ranges missing in the RQA kept by hand (see `AddressAction::Keep`) in the
/// municipality, as GeoJSON features at the point of the property registry unit, with the same properties as the
/// RQA reports: correction `adresse_manquante`, and the property registry street name in `odonyme_recompose_normal`
async fn kept_addresses_features(municipality_code: i32) -> Result<Vec<Value>> {
    let row = sqlx::query(&format!(
        r#"
        SELECT COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'identifiant_unique_adresse', NULL,
                'numero_municipal', d.civic_number,
                'numero_municipal_suffixe', NULL,
                'numero_unite', NULL,
                'odonyme_recompose_normal', d.source_street_name,
                'code_municipalite', d.municipality_code,
                'correction', 'adresse_manquante',
                'numero_unite_corrige', NULL,
                'numero_municipal_suffixe_corrige', NULL,
                'id_provinc', d.source_id,
                'raison_decision', d.reason,
                'raison_signalement', d.report_reason
            ),
            'geometry', ST_AsGeoJSON(p.geog::geometry, 7)::json
        ) ORDER BY d.source_street_name, d.civic_number), '[]')::text
        FROM {decisions} d
        JOIN {units} p ON p.id_provinc = d.source_id
        WHERE d.source = 'pr' AND d.action = 'keep' AND d.report AND d.municipality_code = $1
        "#,
        decisions = get_full_combined_address_decisions_table(),
        units = get_full_property_registry_table(),
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?;
    serde_json::from_str(row.get(0)).context("Invalid kept addresses GeoJSON")
}
