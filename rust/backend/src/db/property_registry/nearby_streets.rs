//! RQRR and OSM street names near the property registry units of a street name, to match a property
//! registry name spelled differently (see `pr_name_matching`)

use anyhow::Result;
use sqlx::Row;

use super::connection::{get_full_pr_street_names_view, get_full_property_registry_table};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::queries::{compared_name_sql, is_excluded_sql};

/// Search distance of the streets near a unit in the geography indexes, as a factor of the distance in
/// Québec Lambert (EPSG:32198): chosen by us, well above the scale error of this projection (under 1% in
/// Québec), so that no street within the distance is missed
const INDEX_SEARCH_MARGIN: f64 = 1.05;

/// Distinct `(property registry name, RQRR or OSM name)` of the municipality where a unit of the property
/// registry name is within `distance_meters` of a RQRR road segment side or an OSM street of the other
/// name (OSM `official_name` when present, otherwise `name`), for the property registry names `pr_names`.
/// The distances are in Québec Lambert (EPSG:32198), in meters.
pub async fn get_nearby_street_names(
    municipality_code: i32,
    pr_names: &[String],
    distance_meters: f64,
) -> Result<Vec<(String, String)>> {
    // The streets near each unit are first searched in the geography index of their table: comparing each
    // unit with all the streets of the municipality does not end in a large city
    let is_near = |geog: &str| {
        format!(
            "ST_DWithin({geog}, p.geog, $3 * $4) \
             AND ST_DWithin(ST_Transform(p.geog::geometry, 32198), ST_Transform({geog}::geometry, 32198), $3)"
        )
    };
    let rqrr_side = |side: &str| {
        format!(
            "SELECT {} AS name FROM {} \
             WHERE municipality_code_{side} = $1 AND NOT {} AND {}",
            compared_name_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side),
            is_near("geog")
        )
    };
    // The units of the municipality are read in one query: with the property registry of another server
    // (postgres_fdw), the municipality is sent to the remote server, while a join on the unnested ids of the
    // street names asks the remote server for each unit. The units of a street name are in its municipality.
    let rows = sqlx::query(&format!(
        r#"
        WITH names AS MATERIALIZED (
            SELECT v.street_name, u.id_provinc FROM {} v
            CROSS JOIN LATERAL unnest(v.id_provincs) AS u(id_provinc)
            WHERE v.municipality_code = $1 AND v.street_name = ANY($2)
        ), units AS MATERIALIZED (
            SELECT id_provinc, geog FROM {} WHERE code_int = $1 AND geog IS NOT NULL
        )
        SELECT DISTINCT n.street_name, l.name
        FROM names n
        JOIN units p ON p.id_provinc = n.id_provinc
        CROSS JOIN LATERAL (
            {} UNION ALL {}
            UNION ALL
            SELECT COALESCE(NULLIF(official_name, ''), name) FROM {}
            WHERE municipality_code = $1 AND name IS NOT NULL AND {}
        ) AS l
        "#,
        get_full_pr_street_names_view(),
        get_full_property_registry_table(),
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table(),
        is_near("geog"),
    ))
    .bind(municipality_code)
    .bind(pr_names)
    .bind(distance_meters)
    .bind(INDEX_SEARCH_MARGIN)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
}
