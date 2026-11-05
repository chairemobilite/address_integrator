//! Discriminators to suggest for a section of a RQRR street in several parts: the discriminators of the
//! RQRR road segments and RQA address points near the section, whatever their street name, nearest first.

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;

use super::connection::get_full_road_segments_table;
use crate::db::get_shared_pool;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Beyond this distance, in meters, from a section, the discriminators are not suggested
pub const MAX_SUGGESTION_DISTANCE_METERS: f64 = 3000.0;

/// Discriminator found near a section
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscriminatorSuggestion {
    pub discriminator: String,
    /// Source of the discriminator: `rqrr` or `rqa`
    pub source: String,
    /// Street name, with its discriminator, of the nearest road segment or address point with it
    pub street_name: String,
    /// Distance, in meters, from the section to that road segment or address point
    pub distance_m: f64,
}

/// Discriminators of the RQRR road segments and current RQA address points of the municipality within
/// `MAX_SUGGESTION_DISTANCE_METERS` of the road segments `segment_ids` (`identifiant_unique_reseau_routier`),
/// nearest first
pub async fn get_section_discriminators(
    municipality_code: i32,
    segment_ids: &[String],
) -> Result<Vec<DiscriminatorSuggestion>> {
    let rqrr_side = |side: &str| {
        format!(
            "SELECT 'rqrr' AS source, discriminant_odonyme_{side} AS discriminator, \
             odonyme_recompose_normal_{side} AS street_name, geog FROM {} \
             WHERE municipality_code_{side} = $1 AND discriminant_odonyme_{side} <> ''",
            get_full_road_segments_table()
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
            WHERE municipality_code = $1 AND date_fin IS NULL AND discriminant_odonyme <> ''
        )
        SELECT DISTINCT ON (n.source, n.discriminator) n.source, n.discriminator, n.street_name,
            ST_Distance(n.geog, s.geog) AS distance_m
        FROM named n CROSS JOIN section s
        WHERE ST_DWithin(n.geog, s.geog, $3)
        ORDER BY n.source, n.discriminator, distance_m
        "#,
        rqrr = get_full_road_segments_table(),
        left = rqrr_side("gauche"),
        right = rqrr_side("droite"),
        rqa = get_full_rqa_table()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(segment_ids)
        .bind(MAX_SUGGESTION_DISTANCE_METERS)
        .fetch_all(&get_shared_pool(None).await)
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
    suggestions.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m));
    Ok(suggestions)
}
