//! RQRR and OSM street names near the property registry units of a street name, to match a property
//! registry name spelled differently (see `pr_name_matching`)

use anyhow::Result;
use sqlx::Row;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use super::connection::{
    get_full_pr_street_names_view, get_full_property_registry_table, remote_suffix,
};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::queries::{compared_name_sql, is_excluded_sql};

/// Search distance of the streets near a unit in the geography indexes, as a factor of the distance in
/// Québec Lambert (EPSG:32198): chosen by us, well above the scale error of this projection (under 1% in
/// Québec), so that no street within the distance is missed
const INDEX_SEARCH_MARGIN: f64 = 1.05;

/// Road segments and OSM streets near the units of property registry names (see `get_nearby_streets`), with
/// what they were searched for
struct NearbyStreets {
    /// See `get_nearby_fingerprint`
    fingerprint: String,
    /// Sorted
    pr_names: Vec<String>,
    distance_meters: f64,
    /// Property registry name and id of a RQRR road segment near one of its units
    segments: (Vec<String>, Vec<i32>),
    /// Property registry name and id of an OSM street near one of its units
    streets: (Vec<String>, Vec<i32>),
}

/// Last road segments and OSM streets found near the units of each municipality: the search takes seconds in a
/// large municipality, and is made again only when what it reads changed (see `get_nearby_fingerprint`), not
/// when a street is only renamed
static NEARBY_STREETS: LazyLock<Mutex<HashMap<i32, Arc<NearbyStreets>>>> =
    LazyLock::new(Default::default);

/// Forget the road segments and OSM streets kept near the units (see `NEARBY_STREETS`), to search them again:
/// after a unit is moved, or to follow the units changed in a property registry of another server
pub fn forget_nearby_streets() {
    NEARBY_STREETS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
}

/// Fingerprint of what the search of the streets near the units reads in the municipality: the property
/// registry street names and units (number of rows and sum of the transaction ids that wrote them), and the
/// geometry of the RQRR road segments and OSM streets. The units of a property registry of another server
/// (postgres_fdw) are not read: they have no transaction id, and reading their points takes as long as the
/// search. A unit moved there is not seen (see `forget_nearby_streets`).
async fn get_nearby_fingerprint(municipality_code: i32) -> Result<String> {
    let versions = |table: String, filter: &str| {
        format!("(SELECT COALESCE(SUM(xmin::text::bigint), 0) || ':' || COUNT(*) FROM {table} WHERE {filter})")
    };
    let geometries = |table: String, filter: &str| {
        format!(
            "(SELECT concat_ws(':', COUNT(*), SUM(id::bigint), \
             md5(string_agg(md5(ST_AsBinary(geog)), '' ORDER BY id))) FROM {table} WHERE {filter})"
        )
    };
    let units = if remote_suffix().is_empty() {
        versions(get_full_property_registry_table(), "code_int = $1")
    } else {
        "''".to_string()
    };
    Ok(sqlx::query_scalar(&format!(
        "SELECT concat_ws('|', {units}, {}, {}, {})",
        versions(get_full_pr_street_names_view(), "municipality_code = $1"),
        geometries(
            get_full_road_segments_table(),
            "municipality_code_gauche = $1 OR municipality_code_droite = $1"
        ),
        geometries(get_full_streets_table(), "municipality_code = $1"),
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool().await)
    .await?)
}

/// RQRR road segments and OSM streets within `distance_meters` of a unit of each property registry name of
/// `pr_names` in the municipality, kept until the geometries change (see `NEARBY_STREETS`). The distances are
/// in Québec Lambert (EPSG:32198), in meters.
async fn get_nearby_streets(
    municipality_code: i32,
    pr_names: &[String],
    distance_meters: f64,
) -> Result<Arc<NearbyStreets>> {
    let fingerprint = get_nearby_fingerprint(municipality_code).await?;
    // Sorted: the same names are given in any order
    let mut pr_names = pr_names.to_vec();
    pr_names.sort();
    let kept = NEARBY_STREETS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&municipality_code)
        .filter(|kept| {
            kept.fingerprint == fingerprint
                && kept.pr_names == pr_names
                && kept.distance_meters == distance_meters
        })
        .cloned();
    if let Some(kept) = kept {
        return Ok(kept);
    }
    // The streets near each unit are first searched in the geography index of their table: comparing each
    // unit with all the streets of the municipality does not end in a large city
    let is_near = |geog: &str| {
        format!(
            "ST_DWithin({geog}, p.geog, $3 * $4) \
             AND ST_DWithin(ST_Transform(p.geog::geometry, 32198), ST_Transform({geog}::geometry, 32198), $3)"
        )
    };
    // The units of the municipality are read in one query: with the property registry of another server
    // (postgres_fdw), the municipality is sent to the remote server, while a join on the unnested ids of the
    // street names asks the remote server for each unit. The units of a street name are in its municipality.
    // The nearby road segments and OSM streets are searched once per distinct point of a name, many units
    // being at the same point, and by the geography index alone: `OFFSET 0` keeps the planner from combining it
    // with the index of the municipality, read whole for each point.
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
        )
        SELECT DISTINCT p.street_name, true AS is_segment, s.id FROM points p
        CROSS JOIN LATERAL (SELECT id FROM {segments} WHERE {is_near} OFFSET 0) AS s
        UNION ALL
        SELECT DISTINCT p.street_name, false, s.id FROM points p
        CROSS JOIN LATERAL (SELECT id FROM {streets} WHERE {is_near} OFFSET 0) AS s
        "#,
        pr_names = get_full_pr_street_names_view(),
        units = get_full_property_registry_table(),
        segments = get_full_road_segments_table(),
        streets = get_full_streets_table(),
        is_near = is_near("geog"),
    ))
    .bind(municipality_code)
    .bind(&pr_names)
    .bind(distance_meters)
    .bind(INDEX_SEARCH_MARGIN)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut nearby = NearbyStreets {
        fingerprint,
        pr_names,
        distance_meters,
        segments: Default::default(),
        streets: Default::default(),
    };
    for row in rows {
        let (names, ids) = if row.get("is_segment") {
            &mut nearby.segments
        } else {
            &mut nearby.streets
        };
        names.push(row.get("street_name"));
        ids.push(row.get("id"));
    }
    let nearby = Arc::new(nearby);
    NEARBY_STREETS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(municipality_code, nearby.clone());
    Ok(nearby)
}

/// Distinct `(property registry name, RQRR or OSM name)` of the municipality where a unit of the property
/// registry name is within `distance_meters` of a RQRR road segment side or an OSM street of the other
/// name (OSM `official_name` when present, otherwise `name`), for the property registry names `pr_names`.
/// The distances are in Québec Lambert (EPSG:32198), in meters.
pub async fn get_nearby_street_names(
    municipality_code: i32,
    pr_names: &[String],
    distance_meters: f64,
) -> Result<Vec<(String, String)>> {
    let nearby = get_nearby_streets(municipality_code, pr_names, distance_meters).await?;
    // Name of a side of a nearby road segment, when the side is in the municipality and compared
    let rqrr_side = |side: &str| {
        format!(
            "SELECT {} AS name WHERE municipality_code_{side} = $1 AND NOT {}",
            compared_name_sql(side),
            is_excluded_sql(side),
        )
    };
    // The names, with subqueries for a RQRR side, are computed once per nearby segment instead of once per unit
    // near it
    let rows = sqlx::query(&format!(
        r#"
        SELECT DISTINCT n.street_name, l.name
        FROM unnest($2::text[], $3::int[]) AS n(street_name, segment_id)
        JOIN {segments} ON id = n.segment_id
        CROSS JOIN LATERAL ({left} UNION ALL {right}) AS l
        UNION
        SELECT n.street_name, COALESCE(NULLIF(official_name, ''), name)
        FROM unnest($4::text[], $5::int[]) AS n(street_name, osm_street_id)
        JOIN {streets} ON id = n.osm_street_id
        WHERE municipality_code = $1 AND name IS NOT NULL
        "#,
        segments = get_full_road_segments_table(),
        streets = get_full_streets_table(),
        left = rqrr_side("gauche"),
        right = rqrr_side("droite"),
    ))
    .bind(municipality_code)
    .bind(&nearby.segments.0)
    .bind(&nearby.segments.1)
    .bind(&nearby.streets.0)
    .bind(&nearby.streets.1)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
}
