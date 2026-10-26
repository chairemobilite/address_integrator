//! RQA address points of the street of a selected RQRR road segment or OSM street, to see where the
//! street really ends.

use anyhow::Result;
use sqlx::Row;
use std::collections::HashSet;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::db::rqa::connection::get_full_table_name;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::StreetSource;
use crate::db::rqrr::queries::is_unnamed_sql;

/// Street names, with their municipality code, of a RQRR road segment (its named sides) or of an
/// OSM street (its `ref_name` when present, otherwise its `name`)
async fn selected_street_names(source: StreetSource, id: i32) -> Result<Vec<(String, i32)>> {
    let query = match source {
        StreetSource::Rqrr => {
            let side = |side: &str| {
                format!(
                    "SELECT odonyme_recompose_normal_{side}, municipality_code_{side} FROM {} \
                     WHERE id = $1 AND NOT {}",
                    crate::db::rqrr::connection::get_full_table_name(),
                    is_unnamed_sql(side)
                )
            };
            format!("{} UNION {}", side("gauche"), side("droite"))
        }
        StreetSource::Osm => format!(
            "SELECT COALESCE(ref_name, name), municipality_code FROM {} WHERE id = $1",
            get_full_streets_table()
        ),
    };
    let pool = get_shared_pool(None).await;
    let rows = sqlx::query(&query).bind(id).fetch_all(&pool).await?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some((
                row.get::<Option<String>, _>(0)?,
                row.get::<Option<i32>, _>(1)?,
            ))
        })
        .collect())
}

/// Current RQA address points (not destroyed) of the street of a RQRR road segment or an OSM street,
/// as a GeoJSON FeatureCollection with the civic number as property.
///
/// The RQA names are matched by their key (see `street_key`), with or without their discriminator: a
/// RQRR name with a discriminator only gets the addresses of that discriminator, while an OSM name
/// without `ref_name` gets the addresses of all the homonymous streets of the municipality.
pub async fn get_street_addresses_geojson(source: StreetSource, id: i32) -> Result<String> {
    let pool = get_shared_pool(None).await;
    let (mut codes, mut names) = (Vec::new(), Vec::new());
    for (name, code) in selected_street_names(source, id).await? {
        let key = street_key(&name, code);
        let rqa_names = sqlx::query(&format!(
            "SELECT DISTINCT odonyme_recompose_normal, \
             COALESCE(REPLACE(odonyme_recompose_normal, ' (' || discriminant_odonyme || ')', ''), \
             odonyme_recompose_normal) FROM {} WHERE municipality_code = $1 AND date_fin IS NULL",
            get_full_table_name()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await?;
        let mut matched = HashSet::new();
        for row in rqa_names {
            let (Some(full), Some(without_discriminator)) = (
                row.get::<Option<String>, _>(0),
                row.get::<Option<String>, _>(1),
            ) else {
                continue;
            };
            if street_key(&full, code) == key || street_key(&without_discriminator, code) == key {
                matched.insert(full);
            }
        }
        for name in matched {
            codes.push(code);
            names.push(name);
        }
    }
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', a.id,
            'properties', json_build_object(
                'numero', CONCAT(a.numero_municipal, a.numero_municipal_suffixe),
                'odonyme', a.odonyme_recompose_normal
            ),
            'geometry', ST_AsGeoJSON(a.geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM {} a
        JOIN unnest($1::int[], $2::text[]) AS s(code, name)
            ON a.municipality_code = s.code AND a.odonyme_recompose_normal = s.name
        WHERE a.date_fin IS NULL AND a.geog IS NOT NULL
        "#,
        get_full_table_name()
    );
    let row = sqlx::query(&query)
        .bind(&codes)
        .bind(&names)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}
