//! RQRR streets in several parts: the road segments with the same name form groups farther than
//! `SPLIT_STREET_DISTANCE_METERS` from each other, e.g. two streets with the same name in former
//! municipalities merged without a discriminator. They are checked by the user before being combined.

use anyhow::Result;
use sqlx::Row;
use std::collections::HashSet;

use super::connection::get_full_table_name;
use super::osm_endpoint_gaps::street_key;
use super::queries::is_excluded_sql;
use crate::db::get_shared_pool;

/// Beyond this distance, in meters, two groups of road segments with the same name are distinct parts
pub const SPLIT_STREET_DISTANCE_METERS: f64 = 100.0;

/// Matching keys (see `street_key`) of the RQRR street names of the municipality in several parts. The
/// distances are computed in Québec Lambert (EPSG:32198), in meters.
pub async fn get_split_street_keys(municipality_code: i32) -> Result<HashSet<String>> {
    let side = |side: &str| {
        format!(
            "SELECT odonyme_recompose_normal_{side} AS name, ST_Transform(geog::geometry, 32198) AS geom \
             FROM {} WHERE municipality_code_{side} = $1 AND NOT {}",
            get_full_table_name(),
            is_excluded_sql(side)
        )
    };
    let query = format!(
        r#"
        WITH parts AS (
            SELECT name, ST_ClusterDBSCAN(geom, $2, 1) OVER (PARTITION BY name) AS part
            FROM ({} UNION ALL {}) AS sides
        )
        SELECT name FROM parts GROUP BY name HAVING COUNT(DISTINCT part) > 1
        "#,
        side("gauche"),
        side("droite")
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(SPLIT_STREET_DISTANCE_METERS)
        .fetch_all(&get_shared_pool(None).await)
        .await?;
    Ok(rows
        .iter()
        .map(|row| street_key(row.get("name"), municipality_code))
        .collect())
}
