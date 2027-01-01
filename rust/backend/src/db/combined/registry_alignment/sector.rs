//! Sector whose units are aligned one after the other: a borough, a former municipality, or a whole municipality
//! without any or outside them

use anyhow::{Context, Result};
use serde::Serialize;

use super::decisions::postponed_ids_sql;
use super::ignored::ignored_units;
use super::tile::alignable_units_sql;
use crate::db::get_shared_pool;
use crate::db::quebec_municipalities::connection::get_full_municipalities_table;
use crate::db::quebec_municipalities::queries::districts_query;

/// Distance around a sector where it stays the active one, in meters. Chosen by us: a map centered on a unit near the
/// limit, or moved to look at its surroundings, does not change the sector.
const SECTOR_MARGIN_M: f64 = 200.0;

/// Most vertices of the parts of a sector in which its units are searched: with the whole shape, the search of the
/// units of Laval takes a minute instead of a fraction of a second
const MAX_PART_VERTICES: i32 = 64;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sector {
    pub municipality_code: i32,
    pub name: String,
    /// Names of the other boroughs or former municipalities of the municipality
    pub others: Vec<String>,
    /// Where the sector stays the active one: its area and `SECTOR_MARGIN_M` around it (coordinates of a GeoJSON
    /// MultiPolygon). For a municipality with divisions, only its area outside them.
    pub area: serde_json::Value,
    /// Units not aligned yet, postponed nor ignored, from south to north: `id_provinc`, longitude and latitude
    pub units: Vec<(String, f64, f64)>,
}

/// Columns identifying a sector: municipality code, kind and name
pub(super) type SectorKey = (i32, String, String);

/// Smallest sector where this location is, None outside Quebec
pub async fn sector_at(lon: f64, lat: f64) -> Result<Option<Sector>> {
    let key: Option<SectorKey> = sqlx::query_as(&format!(
        "SELECT municipality_code, kind, name FROM ({}) AS s \
         WHERE geog && ST_Point($1, $2, 4326)::geography \
         AND ST_Intersects(geog::geometry, ST_Point($1, $2, 4326)) \
         ORDER BY ST_Area(geog::geometry) LIMIT 1",
        sectors_sql()
    ))
    .bind(lon)
    .bind(lat)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    match key {
        Some(key) => sector(key).await.map(Some),
        None => Ok(None),
    }
}

/// Sector of a municipality with this name, None when it does not exist
///
/// * `municipality_code` - Municipality code (`code_int`)
/// * `name` - Name of the municipality, or of one of its boroughs or former municipalities, as in `Sector`
pub async fn sector_named(municipality_code: i32, name: &str) -> Result<Option<Sector>> {
    match sector_key(municipality_code, name).await? {
        Some(key) => sector(key).await.map(Some),
        None => Ok(None),
    }
}

/// Key of the sector of a municipality with this name (see `sector_named`)
pub(super) async fn sector_key(municipality_code: i32, name: &str) -> Result<Option<SectorKey>> {
    let key = sqlx::query_as(&format!(
        "SELECT municipality_code, kind, name FROM ({}) AS s \
         WHERE municipality_code = $1 AND name = $2 ORDER BY ST_Area(geog::geometry) LIMIT 1",
        sectors_sql()
    ))
    .bind(municipality_code)
    .bind(name)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    Ok(key)
}

/// SQL of the common table expression `parts`, with the parts (`shape`) of the area of the sector $1, $2, $3 (see
/// `SectorKey`)
pub(super) fn parts_sql() -> String {
    format!(
        "parts AS MATERIALIZED ( \
             SELECT ST_Subdivide(geog::geometry, {MAX_PART_VERTICES}) AS shape FROM ({}) AS s \
             WHERE municipality_code = $1 AND kind = $2 AND name = $3)",
        sectors_sql()
    )
}

/// SQL condition true when `geog` is in the row of `parts` (see `parts_sql`)
///
/// * `geog` - Column, ex: `u.geog`
pub(super) fn in_part_sql(geog: &str) -> String {
    // The boxes are expanded by about 10 m: the sides of a geography follow great circles, not parallels
    format!(
        "{geog} && ST_Expand(parts.shape, 0.0001)::geography AND ST_Intersects({geog}::geometry, parts.shape)"
    )
}

/// SQL of the municipalities and of their divisions, with the columns of `districts_query`, to use as a subquery
fn sectors_sql() -> String {
    format!(
        "{} UNION ALL SELECT code_int, 'municipality', name, geog FROM {} WHERE geog IS NOT NULL",
        districts_query(),
        get_full_municipalities_table()
    )
}

async fn sector(key: SectorKey) -> Result<Sector> {
    let ((area, others), units) = tokio::try_join!(area_and_others(&key), units_to_align(&key))?;
    let (municipality_code, _, name) = key;
    let mut area: serde_json::Value =
        serde_json::from_str(&area).context("Invalid GeoJSON of the area of a sector")?;
    Ok(Sector {
        municipality_code,
        name,
        others,
        area: area["coordinates"].take(),
        units,
    })
}

/// Area of a sector with its margin (GeoJSON), and names of the other divisions of its municipality
async fn area_and_others((code, kind, name): &SectorKey) -> Result<(String, Vec<String>)> {
    // The shape is simplified first, by about 10 m: the margin does not need more, and the result is lighter
    let area_and_others = sqlx::query_as(&format!(
        "SELECT ST_AsGeoJSON(ST_Multi(ST_Buffer( \
             ST_SimplifyPreserveTopology(CASE WHEN kind = 'municipality' THEN COALESCE( \
                 (SELECT ST_Difference(s.geog::geometry, ST_Union(d.geog::geometry)) FROM ({}) AS d \
                     WHERE d.municipality_code = s.municipality_code), geog::geometry) \
                 ELSE geog::geometry END, 0.0001)::geography, {SECTOR_MARGIN_M}, 2)::geometry), 5), \
         ARRAY(SELECT d.name::text FROM ({}) AS d \
             WHERE d.municipality_code = s.municipality_code AND (d.kind, d.name) <> (s.kind, s.name) \
             ORDER BY d.name) \
         FROM ({}) AS s WHERE municipality_code = $1 AND kind = $2 AND name = $3",
        districts_query(),
        districts_query(),
        sectors_sql()
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .fetch_one(&get_shared_pool().await)
    .await?;
    Ok(area_and_others)
}

/// Units of a sector not aligned yet, postponed nor ignored, from south to north: id, longitude and latitude
async fn units_to_align((code, kind, name): &SectorKey) -> Result<Vec<(String, f64, f64)>> {
    let ignored = Vec::from_iter(ignored_units(None).await?.into_keys());
    let units = sqlx::query_as(&format!(
        "WITH {} \
         SELECT DISTINCT u.id_provinc::text, ST_X(u.geog::geometry), ST_Y(u.geog::geometry) AS lat \
         FROM parts JOIN ({}) AS u ON {} \
         WHERE u.geog_changed_entrance_aligned IS DISTINCT FROM true AND u.id_provinc NOT IN ({}) \
         AND u.id_provinc NOT IN (SELECT unnest($4::text[])) \
         ORDER BY lat, id_provinc",
        parts_sql(),
        alignable_units_sql(),
        in_part_sql("u.geog"),
        postponed_ids_sql()
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .bind(ignored)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(units)
}
