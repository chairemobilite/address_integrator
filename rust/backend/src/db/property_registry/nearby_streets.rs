//! RQRR and OSM street names near the property registry units of a street name, to match a property
//! registry name spelled differently (see `pr_name_matching`)

use anyhow::Result;
use sqlx::Row;

use super::connection::{get_full_pr_street_names_view, get_full_property_registry_table};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::queries::{compared_name_sql, is_excluded_sql};

/// Distinct `(property registry name, RQRR or OSM name)` of the municipality where a unit of the property
/// registry name is within `distance_meters` of a RQRR road segment side or an OSM street of the other
/// name (OSM `official_name` when present, otherwise `name`), for the property registry names `pr_names`
pub async fn get_nearby_street_names(
    municipality_code: i32,
    pr_names: &[String],
    distance_meters: f64,
) -> Result<Vec<(String, String)>> {
    let rqrr_side = |side: &str| {
        format!(
            "SELECT {} AS name, geog FROM {} WHERE municipality_code_{side} = $1 AND NOT {}",
            compared_name_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side)
        )
    };
    // The units are joined on the unnested ids of the street names: with the property registry of another server
    // (postgres_fdw), an equality is sent to the remote server, while `= ANY(id_provincs)` reads all its units
    let rows = sqlx::query(&format!(
        r#"
        WITH lines AS (
            SELECT name, ST_Transform(geog::geometry, 32198) AS geom
            FROM ({} UNION ALL {}) AS sides
            UNION ALL
            SELECT COALESCE(NULLIF(official_name, ''), name), ST_Transform(geog::geometry, 32198)
            FROM {} WHERE municipality_code = $1 AND name IS NOT NULL
        )
        SELECT DISTINCT v.street_name, l.name
        FROM {} v
        CROSS JOIN LATERAL unnest(v.id_provincs) AS u(id_provinc)
        JOIN {} p ON p.id_provinc = u.id_provinc AND p.geog IS NOT NULL
        JOIN lines l ON ST_DWithin(ST_Transform(p.geog::geometry, 32198), l.geom, $3)
        WHERE v.municipality_code = $1 AND v.street_name = ANY($2)
        "#,
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table(),
        get_full_pr_street_names_view(),
        get_full_property_registry_table(),
    ))
    .bind(municipality_code)
    .bind(pr_names)
    .bind(distance_meters)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
}
