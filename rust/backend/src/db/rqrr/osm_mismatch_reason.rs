//! Why a RQRR road segment or an OSM street differs from the other source (see `osm_mismatches`), to
//! show the user what to correct.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use super::connection::get_full_road_segments_table;
use super::osm_endpoint_gaps::ENDPOINT_GAP_TOLERANCE_METERS;
use super::queries::{compared_name_sql, is_excluded_sql};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::utils::street_names::parse_street;
use shared::types::parsed_street::ParsedStreet;

/// Source of a street selected on the map
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreetSource {
    Rqrr,
    Osm,
}

/// Street names, with their municipality code, of a RQRR road segment (its named sides) or of an
/// OSM street (its `official_name` when present, otherwise its `name`)
pub(crate) async fn selected_street_names(
    source: StreetSource,
    id: i32,
) -> Result<Vec<(String, i32)>> {
    let query = match source {
        StreetSource::Rqrr => {
            let side = |side: &str| {
                format!(
                    "SELECT {}, municipality_code_{side} FROM {} \
                     WHERE id = $1 AND NOT {}",
                    compared_name_sql(side),
                    get_full_road_segments_table(),
                    is_excluded_sql(side)
                )
            };
            format!("{} UNION {}", side("gauche"), side("droite"))
        }
        StreetSource::Osm => format!(
            "SELECT COALESCE(official_name, name), municipality_code FROM {} WHERE id = $1",
            get_full_streets_table()
        ),
    };
    let pool = get_shared_pool().await;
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

/// Difference of a named side of a RQRR road segment, or of an OSM street, with the other source
#[derive(Debug, Serialize)]
pub struct OsmMismatchReason {
    /// Name compared: the RQRR odonym of the side, or the OSM `official_name` when present, otherwise `name`
    pub name: String,
    /// Name of the street of the other source that covers most of this one within the tolerance, none
    /// when no street of the other source is that close. Among the streets covering the same length,
    /// e.g. all those within the tolerance of a segment shorter than it, the one closest in shape (by
    /// Hausdorff distance), not a crossing street.
    pub other_name: Option<String>,
    /// Whether `name` is the OSM `official_name`, which a user may not see when looking for the error
    pub is_official_name: bool,
    /// Whether `other_name` is the OSM `official_name`
    pub other_is_official_name: bool,
    /// Length, in meters, of this street farther than the tolerance from the streets of the other
    /// source with exactly the same name, none when the other source has no street with this name
    pub outside_meters: Option<f64>,
    /// Components of `name`, none when it cannot be parsed
    pub street: Option<ParsedStreet>,
    /// Components of `other_name`
    pub other_street: Option<ParsedStreet>,
}

/// Differences of the RQRR road segment (one per named side differing from OSM) or of the OSM street
/// with the other source, empty when it matches. The streets of the other source are those of the
/// same municipality.
pub async fn get_osm_mismatch_reasons(
    source: StreetSource,
    id: i32,
) -> Result<Vec<OsmMismatchReason>> {
    let rqrr_side = |side: &str| {
        format!(
            "SELECT 'rqrr' AS source, id, {} AS name, false AS official, \
             municipality_code_{side} AS code, geog FROM {} WHERE NOT {}",
            compared_name_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side)
        )
    };
    let selected_source = match source {
        StreetSource::Rqrr => "rqrr",
        StreetSource::Osm => "osm",
    };
    let query = format!(
        r#"
        WITH lines AS (
            SELECT source, id, name, official, code, ST_Transform(geog::geometry, 32198) AS geom
            FROM ({gauche} UNION ALL {droite}
                UNION ALL SELECT 'osm', id, COALESCE(official_name, name), official_name IS NOT NULL,
                    municipality_code, geog FROM {osm}
            ) AS l
            WHERE code = ANY($4) AND geog IS NOT NULL
        ), selected AS (
            SELECT DISTINCT ON (name, code) * FROM lines WHERE source = $1 AND id = $2
        )
        SELECT s.name, s.code, s.official AS is_official_name, other.name AS other_name,
            COALESCE(other.official, false) AS other_is_official_name, same_name.outside_meters
        FROM selected s
        LEFT JOIN LATERAL (
            SELECT o.name, o.official FROM lines o
            WHERE o.source <> s.source AND o.code = s.code AND ST_DWithin(o.geom, s.geom, $3)
            ORDER BY ST_Length(ST_Intersection(s.geom, ST_Buffer(o.geom, $3))) DESC,
                ST_HausdorffDistance(s.geom, o.geom)
            LIMIT 1
        ) AS other ON true
        LEFT JOIN LATERAL (
            SELECT ST_Length(ST_Difference(s.geom, ST_Buffer(ST_Union(o.geom), $3))) AS outside_meters
            FROM lines o
            WHERE o.source <> s.source AND o.code = s.code AND o.name = s.name
            HAVING COUNT(*) > 0
        ) AS same_name ON true
        WHERE same_name.outside_meters IS DISTINCT FROM 0
        "#,
        gauche = rqrr_side("gauche"),
        droite = rqrr_side("droite"),
        osm = get_full_streets_table(),
    );
    let pool = get_shared_pool().await;
    let codes: Vec<i32> = sqlx::query_scalar(&format!(
        "SELECT code FROM ({} UNION ALL {} UNION ALL SELECT 'osm', id, name, false, municipality_code, geog FROM {}) AS l \
         WHERE source = $1 AND id = $2 AND code IS NOT NULL",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table()
    ))
    .bind(selected_source)
    .bind(id)
    .fetch_all(&pool)
    .await?;
    let rows = sqlx::query(&query)
        .bind(selected_source)
        .bind(id)
        .bind(ENDPOINT_GAP_TOLERANCE_METERS)
        .bind(&codes)
        .fetch_all(&pool)
        .await?;
    Ok(rows
        .iter()
        .map(|row| {
            let code: i32 = row.get("code");
            let name: String = row.get("name");
            let other_name: Option<String> = row.get("other_name");
            OsmMismatchReason {
                street: parse_street(&name, code).ok(),
                other_street: other_name
                    .as_deref()
                    .and_then(|other| parse_street(other, code).ok()),
                name,
                other_name,
                is_official_name: row.get("is_official_name"),
                other_is_official_name: row.get("other_is_official_name"),
                outside_meters: row.get("outside_meters"),
            }
        })
        .collect())
}
