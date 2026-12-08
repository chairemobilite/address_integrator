//! Discriminators to suggest for a section of a RQRR street in several parts: the districts and arrondissements
//! crossed by the section, then the discriminators of the RQRR road segments and RQA address points near the
//! section, whatever their street name, nearest first.

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;

use super::connection::get_full_road_segments_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::quebec_municipalities::queries::districts_query;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Beyond this distance, in meters, from a section, the discriminators are not suggested
pub const MAX_SUGGESTION_DISTANCE_METERS: f64 = 3000.0;

/// Discriminator found near a section
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscriminatorSuggestion {
    pub discriminator: String,
    /// Source of the discriminator: `rqrr`, `rqa`, or `district` for a district or arrondissement crossed by the
    /// section (see `districts_query`)
    pub source: String,
    /// Street name, with its discriminator, of the nearest road segment or address point with it; kind of the
    /// district (ex: `former_municipality`, `arrondissement`)
    pub street_name: String,
    /// Distance, in meters, from the section to that road segment or address point
    pub distance_m: f64,
}

/// Names of the districts and arrondissements of the municipality crossed by the road segments `segment_ids`
/// (`identifiant_unique_reseau_routier`), then the discriminators of the RQRR road segments and current RQA address
/// points of the municipality within `MAX_SUGGESTION_DISTANCE_METERS` of them, nearest first
pub async fn get_section_discriminators(
    municipality_code: i32,
    segment_ids: &[String],
) -> Result<Vec<DiscriminatorSuggestion>> {
    let rqrr_side = |side: &str| {
        format!(
            "SELECT 'rqrr' AS source, discriminant_odonyme_{side} AS discriminator, \
             odonyme_recompose_normal_{side} AS street_name, geog FROM {} \
             WHERE municipality_code_{side} = $1 AND NOT {} AND discriminant_odonyme_{side} <> ''",
            get_full_road_segments_table(),
            is_ended_sql("date_fin")
        )
    };
    let query = format!(
        r#"
        WITH section AS (
            SELECT ST_Collect(geog::geometry)::geography AS geog FROM {rqrr}
            WHERE identifiant_unique_reseau_routier = ANY($2)
        ), named AS (
            {left} UNION ALL {right}
            UNION ALL
            SELECT 'rqa', discriminant_odonyme, odonyme_recompose_normal, geog FROM {rqa}
            WHERE municipality_code = $1 AND NOT {ended} AND discriminant_odonyme <> ''
            UNION ALL
            SELECT 'district', name, kind, geog FROM ({districts}) AS districts WHERE municipality_code = $1
        )
        SELECT DISTINCT ON (n.source, n.discriminator) n.source, n.discriminator, n.street_name,
            ST_Distance(n.geog, s.geog) AS distance_m
        FROM named n CROSS JOIN section s
        WHERE CASE WHEN n.source = 'district' THEN ST_Intersects(n.geog, s.geog)
            ELSE ST_DWithin(n.geog, s.geog, $3) END
        ORDER BY n.source, n.discriminator, distance_m
        "#,
        rqrr = get_full_road_segments_table(),
        left = rqrr_side("gauche"),
        right = rqrr_side("droite"),
        rqa = get_full_rqa_table(),
        ended = is_ended_sql("date_fin"),
        districts = districts_query()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(segment_ids)
        .bind(MAX_SUGGESTION_DISTANCE_METERS)
        .fetch_all(&get_shared_pool().await)
        .await?;
    let mut suggestions: Vec<DiscriminatorSuggestion> = rows
        .iter()
        .map(|row| DiscriminatorSuggestion {
            discriminator: row.get("discriminator"),
            source: row.get("source"),
            street_name: row.get("street_name"),
            distance_m: row.get("distance_m"),
        })
        .collect();
    // The districts crossed by the section first, whose distance is 0 like the segments touching the section
    suggestions.sort_by(|a, b| {
        (a.source != "district")
            .cmp(&(b.source != "district"))
            .then(a.distance_m.total_cmp(&b.distance_m))
    });
    Ok(suggestions)
}
