//! RQRR streets in several parts: the road segments with the same name form groups farther than
//! `SPLIT_STREET_DISTANCE_METERS` from each other, e.g. two streets with the same name in former
//! municipalities merged without a discriminator. They are checked by the user before being combined.

use anyhow::Result;
use sqlx::Row;
use std::collections::HashSet;

use super::connection::get_full_road_segments_table;
use super::osm_endpoint_gaps::street_key;
use super::queries::is_excluded_sql;
use super::reported_differences::{other_street_ids_sql, removed_ids_sql};
use crate::db::get_shared_pool;

/// Beyond this distance, in meters, two groups of road segments with the same name are distinct parts
pub const SPLIT_STREET_DISTANCE_METERS: f64 = 100.0;

/// One part of a RQRR street in several parts
#[derive(Debug, Clone)]
pub struct StreetSection {
    /// `identifiant_unique_reseau_routier` of the road segments of the section
    pub segment_ids: Vec<String>,
    /// Geometry of the section, as a GeoJSON MultiLineString
    pub geometry: String,
    /// Distance, in meters, from the section to each section of the street, in the sections order (0 to itself)
    pub distances_m: Vec<f64>,
}

/// SQL of the parts of the RQRR street names of the municipality `$1`: rows (id, name, geog, part),
/// `part` being the DBSCAN cluster of the segment within its name, at `$2` meters. The segments reported as no
/// longer existing or as having the name of another street are left out: they do not make a part of the street
/// of their name. The distances are computed in Québec Lambert (EPSG:32198).
fn parts_sql() -> String {
    let side = |side: &str| {
        format!(
            "SELECT identifiant_unique_reseau_routier AS id, odonyme_recompose_normal_{side} AS name, geog \
             FROM {} WHERE municipality_code_{side} = $1 AND NOT {} AND id NOT IN ({}) AND id NOT IN ({})",
            get_full_road_segments_table(),
            is_excluded_sql(side),
            removed_ids_sql(),
            other_street_ids_sql()
        )
    };
    format!(
        "SELECT id, name, geog, ST_ClusterDBSCAN(ST_Transform(geog::geometry, 32198), $2, 1) \
         OVER (PARTITION BY name) AS part FROM ({} UNION ALL {}) AS sides",
        side("gauche"),
        side("droite")
    )
}

/// Matching keys (see `street_key`) of the RQRR street names of the municipality in several parts.
/// The names with a discriminator are kept together: their parts are only breaks of the same street.
pub async fn get_split_street_keys(municipality_code: i32) -> Result<HashSet<String>> {
    let query = format!(
        "SELECT name FROM ({}) AS parts WHERE name NOT LIKE '% (%' \
         GROUP BY name HAVING COUNT(DISTINCT part) > 1",
        parts_sql()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(SPLIT_STREET_DISTANCE_METERS)
        .fetch_all(&get_shared_pool().await)
        .await?;
    Ok(rows
        .iter()
        .map(|row| street_key(row.get("name"), municipality_code))
        .collect())
}

/// Sections of the RQRR street `rqrr_name` of the municipality, from west to east
pub async fn get_street_sections(
    municipality_code: i32,
    rqrr_name: &str,
) -> Result<Vec<StreetSection>> {
    let query = format!(
        r#"
        WITH sections AS (
            SELECT array_agg(DISTINCT id ORDER BY id) AS segment_ids,
                ST_Multi(ST_Union(geog::geometry)) AS geom, MIN(ST_XMin(geog::geometry)) AS west
            FROM ({}) AS parts WHERE name = $3
            GROUP BY part
        )
        SELECT s.segment_ids, ST_AsGeoJSON(s.geom, 7) AS geometry,
            ARRAY(SELECT ST_Distance(s.geom::geography, o.geom::geography) FROM sections o ORDER BY o.west)
                AS distances_m
        FROM sections s ORDER BY s.west
        "#,
        parts_sql()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(SPLIT_STREET_DISTANCE_METERS)
        .bind(rqrr_name)
        .fetch_all(&get_shared_pool().await)
        .await?;
    Ok(rows
        .iter()
        .map(|row| StreetSection {
            segment_ids: row.get("segment_ids"),
            geometry: row.get("geometry"),
            distances_m: row.get("distances_m"),
        })
        .collect())
}
