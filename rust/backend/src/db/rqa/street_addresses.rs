//! RQA address points of the street of a selected RQRR road segment or OSM street, to see where the
//! street really ends.

use anyhow::Result;
use sqlx::Row;
use std::collections::HashSet;

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::rqa::connection::get_full_addresses_table;
use crate::db::rqa::corrected_units::{civic_with_suffix_sql, unit_sql};
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::{selected_street_names, StreetSource};

/// Current RQA address points (not destroyed) of the street of a RQRR road segment or an OSM street,
/// as a GeoJSON FeatureCollection with the civic number, the odonym, the unit, the postal code and the
/// address id as properties.
///
/// The RQA names are matched by their key (see `street_key`), with or without their discriminator: a
/// RQRR name with a discriminator only gets the addresses of that discriminator, while an OSM name
/// without `official_name` gets the addresses of all the homonymous streets of the municipality. A section of a
/// split street whose discriminator the RQA has not (entered by hand) gets the RQA addresses without
/// discriminator on its RQRR road segments (`identifiant_reseau_routier` in its `rqrr_segment_ids`).
pub async fn get_street_addresses_geojson(source: StreetSource, id: i32) -> Result<String> {
    let pool = get_shared_pool().await;
    // RQA name, with the selected name when only the addresses on its RQRR segments are kept
    let (mut codes, mut names, mut sections) = (Vec::new(), Vec::new(), Vec::new());
    for (name, code) in selected_street_names(source, id).await? {
        let key = street_key(&name, code);
        let base_key = name
            .contains(" (")
            .then(|| street_key(name.split(" (").next().unwrap_or(&name), code));
        let rqa_names = sqlx::query(&format!(
            "SELECT DISTINCT odonyme_recompose_normal, \
             COALESCE(REPLACE(odonyme_recompose_normal, ' (' || discriminant_odonyme || ')', ''), \
             odonyme_recompose_normal) FROM {} WHERE municipality_code = $1 AND NOT {}",
            get_full_addresses_table(),
            is_ended_sql("date_fin")
        ))
        .bind(code)
        .fetch_all(&pool)
        .await?;
        let mut matched = HashSet::new();
        let mut on_segments = HashSet::new();
        for row in rqa_names {
            let (Some(full), Some(without_discriminator)) = (
                row.get::<Option<String>, _>(0),
                row.get::<Option<String>, _>(1),
            ) else {
                continue;
            };
            let full_key = street_key(&full, code);
            if full_key == key || street_key(&without_discriminator, code) == key {
                matched.insert(full);
            } else if base_key.as_ref() == Some(&full_key) {
                on_segments.insert(full);
            }
        }
        for (rqa_name, section) in matched
            .into_iter()
            .map(|n| (n, None))
            .chain(on_segments.into_iter().map(|n| (n, Some(name.clone()))))
        {
            codes.push(code);
            names.push(rqa_name);
            sections.push(section);
        }
    }
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', a.id,
            'properties', json_build_object(
                'numero', {civic},
                'odonyme', a.odonyme_recompose_normal,
                'unite', NULLIF(CONCAT_WS(' ', a.type_unite, {unit}), ''),
                'code_postal', a.code_postal,
                'identifiant_unique_adresse', a.identifiant_unique_adresse
            ),
            'geometry', ST_AsGeoJSON(a.geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM {rqa} a
        JOIN unnest($1::int[], $2::text[], $3::text[]) AS s(code, name, section)
            ON a.municipality_code = s.code AND a.odonyme_recompose_normal = s.name
        WHERE NOT {ended} AND a.geog IS NOT NULL AND (s.section IS NULL OR EXISTS (
            SELECT 1 FROM {combined} c
            WHERE c.municipality_code = s.code AND COALESCE(c.corrected, c.rqrr_name) = s.section
                AND a.identifiant_reseau_routier = ANY(c.rqrr_segment_ids)
        ))
        "#,
        rqa = get_full_addresses_table(),
        ended = is_ended_sql("a.date_fin"),
        civic = civic_with_suffix_sql("a"),
        unit = unit_sql("a"),
        combined = get_full_combined_streets_table()
    );
    let row = sqlx::query(&query)
        .bind(&codes)
        .bind(&names)
        .bind(&sections)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}
