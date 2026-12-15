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

/// SQL of the OSM streets table with one row per name compared with the other sources: the columns of the
/// table, with `compared_name`, `is_official` (whether it comes from an `official_name` tag) and `version` (of
/// the row). The name of a side is its `official_name:<side>`, else its `name:<side>`, else the `official_name`,
/// else the `name`: a street whose sides have another name, or the same name with another discriminator, has
/// two rows, as a RQRR road segment has a name per side. The sides are not told apart: the OSM way may be drawn
/// in the other direction than the road segment.
pub fn compared_streets_sql() -> String {
    let side = |side: &str| {
        format!(
            "COALESCE(NULLIF(o.official_name_{side}, ''), NULLIF(o.name_{side}, ''), \
             NULLIF(o.official_name, ''), o.name)"
        )
    };
    format!(
        "(SELECT o.*, o.xmin::text AS version, n.name AS compared_name, \
             COALESCE(n.name IN (o.official_name_left, o.official_name_right, o.official_name), false) AS is_official \
         FROM {} o LEFT JOIN LATERAL (SELECT DISTINCT name FROM (VALUES ({}), ({})) AS sides(name)) AS n ON true)",
        get_full_streets_table(),
        side("left"),
        side("right")
    )
}

/// OSM streets of the municipality with a compared name (see `compared_streets_sql`) having the key (see
/// `street_key`)
pub async fn get_osm_streets_by_key(
    municipality_code: i32,
    key: &str,
) -> Result<Vec<NamedOsmStreet>> {
    let pool = get_shared_pool().await;
    let table = compared_streets_sql();
    let names: Vec<String> = sqlx::query(&format!(
        "SELECT DISTINCT compared_name FROM {table} AS s \
         WHERE municipality_code = $1 AND compared_name IS NOT NULL"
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
         FROM (SELECT DISTINCT id, ST_Envelope(geog::geometry) AS b FROM {table} AS s \
               WHERE municipality_code = $1 AND compared_name = ANY($2)) AS streets \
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
