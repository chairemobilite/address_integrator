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
    // Name of a side of a nearby road segment, when the side is in the municipality and compared
    let rqrr_side = |side: &str| {
        format!(
            "SELECT {} AS name WHERE municipality_code_{side} = $1 AND NOT {}",
            compared_name_sql(side),
            is_excluded_sql(side),
        )
    };
    // The units of the municipality are read in one query: with the property registry of another server
    // (postgres_fdw), the municipality is sent to the remote server, while a join on the unnested ids of the
    // street names asks the remote server for each unit. The units of a street name are in its municipality.
    // The nearby road segments and OSM streets are searched once per distinct point of a name, many units
    // being at the same point, and by the geography index alone: `OFFSET 0` keeps the planner from combining it
    // with the index of the municipality, read whole for each point. Their names, with subqueries for a
    // RQRR side, are then computed once per nearby segment instead of once per unit near it.
    let rows = sqlx::query(&format!(
        r#"
        WITH names AS MATERIALIZED (
            SELECT v.street_name, u.id_provinc FROM {pr_names} v
            CROSS JOIN LATERAL unnest(v.id_provincs) AS u(id_provinc)
            WHERE v.municipality_code = $1 AND v.street_name = ANY($2)
        ), units AS MATERIALIZED (
            SELECT id_provinc, geog FROM {units} WHERE code_int = $1 AND geog IS NOT NULL
        ), points AS MATERIALIZED (
            SELECT DISTINCT n.street_name, p.geog FROM names n JOIN units p ON p.id_provinc = n.id_provinc
        ), near_segments AS (
            SELECT DISTINCT p.street_name, s.id AS segment_id FROM points p
            CROSS JOIN LATERAL (SELECT id FROM {segments} WHERE {is_near} OFFSET 0) AS s
        ), near_streets AS (
            SELECT DISTINCT p.street_name, s.id AS osm_street_id FROM points p
            CROSS JOIN LATERAL (SELECT id FROM {streets} WHERE {is_near} OFFSET 0) AS s
        )
        SELECT DISTINCT n.street_name, l.name
        FROM near_segments n
        JOIN {segments} ON id = n.segment_id
        CROSS JOIN LATERAL ({left} UNION ALL {right}) AS l
        UNION
        SELECT n.street_name, COALESCE(NULLIF(official_name, ''), name)
        FROM near_streets n
        JOIN {streets} ON id = n.osm_street_id
        WHERE municipality_code = $1 AND name IS NOT NULL
        "#,
        pr_names = get_full_pr_street_names_view(),
        units = get_full_property_registry_table(),
        segments = get_full_road_segments_table(),
        streets = get_full_streets_table(),
        is_near = is_near("geog"),
        left = rqrr_side("gauche"),
        right = rqrr_side("droite"),
    ))
    .bind(municipality_code)
    .bind(pr_names)
    .bind(distance_meters)
    .bind(INDEX_SEARCH_MARGIN)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
}
