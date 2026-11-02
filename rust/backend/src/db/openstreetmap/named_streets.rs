//! OSM streets of a municipality by the key of their name, e.g. to show on the map a street of OSM only

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;

use super::connection::get_full_streets_table;
use crate::db::get_shared_pool;
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// OSM street with its extent
#[derive(Debug, Serialize)]
pub struct NamedOsmStreet {
    pub id: i32,
    /// `[west, south, east, north]` in WGS84
    pub bounds: [f64; 4],
}

/// OSM streets of the municipality whose name (`official_name` when present, otherwise `name`) has the key
/// (see `street_key`)
pub async fn get_osm_streets_by_key(
    municipality_code: i32,
    key: &str,
) -> Result<Vec<NamedOsmStreet>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_streets_table();
    let names: Vec<String> = sqlx::query(&format!(
        "SELECT DISTINCT COALESCE(NULLIF(official_name, ''), name) FROM {table} \
         WHERE municipality_code = $1 AND name IS NOT NULL"
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?
    .iter()
    .map(|row| row.get::<String, _>(0))
    .filter(|name| street_key(name, municipality_code) == key)
    .collect();
    let rows = sqlx::query(&format!(
        "SELECT id, ST_XMin(b) AS w, ST_YMin(b) AS s, ST_XMax(b) AS e, ST_YMax(b) AS n \
         FROM (SELECT id, ST_Envelope(geog::geometry) AS b FROM {table} \
               WHERE municipality_code = $1 AND COALESCE(NULLIF(official_name, ''), name) = ANY($2)) AS streets \
         ORDER BY id"
    ))
    .bind(municipality_code)
    .bind(&names)
    .fetch_all(&pool)
    .await?;
    Ok(rows
        .iter()
        .map(|row| NamedOsmStreet {
            id: row.get("id"),
            bounds: [row.get("w"), row.get("s"), row.get("e"), row.get("n")],
        })
        .collect())
}
