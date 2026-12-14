//! RQRR streets in several parts: the road segments with the same name form groups farther than
//! `SPLIT_STREET_DISTANCE_METERS` from each other, e.g. two streets with the same name in former
//! municipalities merged without a discriminator. They are checked by the user before being combined.

use anyhow::Result;
use sqlx::Row;
use std::collections::HashSet;

use super::connection::get_full_road_segments_table;
use super::osm_endpoint_gaps::{street_key, ENDPOINT_GAP_TOLERANCE_METERS};
use super::queries::is_excluded_sql;
use super::reported_differences::{other_street_ids_sql, removed_ids_sql};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table as get_full_osm_streets_table;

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

/// `identifiant_unique_reseau_routier` of the road segments named `rqrr_name` on a side in the municipality
/// that lie entirely within `ENDPOINT_GAP_TOLERANCE_METERS` of its OSM streets whose `official_name` has the
/// matching key `official_key` (see `street_key`), sorted: the part of the RQRR street that OSM names with
/// another discriminator. A road segment only crossing or touching these OSM streets is not along them.
pub async fn get_segment_ids_along_osm_street(
    municipality_code: i32,
    rqrr_name: &str,
    official_key: &str,
) -> Result<Vec<String>> {
    let pool = get_shared_pool().await;
    let osm_streets = get_full_osm_streets_table();
    let official_names: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT DISTINCT official_name FROM {osm_streets} \
         WHERE municipality_code = $1 AND official_name IS NOT NULL"
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?
    .into_iter()
    .filter(|name: &String| street_key(name, municipality_code) == official_key)
    .collect();
    let query = format!(
        "SELECT DISTINCT p.id FROM ({}) AS p WHERE p.name = $3 AND ST_Covers((\
             SELECT ST_Buffer(ST_Union(ST_Transform(o.geog::geometry, 32198)), $5) FROM {osm_streets} o \
             WHERE o.municipality_code = $1 AND o.official_name = ANY($4)\
         ), ST_Transform(p.geog::geometry, 32198)) ORDER BY p.id",
        parts_sql()
    );
    Ok(sqlx::query_scalar(&query)
        .bind(municipality_code)
        .bind(SPLIT_STREET_DISTANCE_METERS)
        .bind(rqrr_name)
        .bind(&official_names)
        .bind(ENDPOINT_GAP_TOLERANCE_METERS)
        .fetch_all(&pool)
        .await?)
}
