//! Content of a map tile: lots of the cadastre, property registry units and RQA addresses, as they are in the database

use anyhow::Result;
use serde::Serialize;

use crate::db::cadastre::connection::former_year;
use crate::db::cadastre::lots::{lots_in_bounds, Bounds, Lot};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_pr_used_units_view;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Property registry unit
#[derive(Debug, PartialEq, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RegistryUnit {
    /// `id_provinc`
    pub id: String,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// `geog_changed_entrance_aligned` as it is, null included: an undone move puts it back
    pub aligned: Option<bool>,
    /// Whether its original point is approximate
    pub approximate: bool,
    pub flats: Option<i16>,
    pub rental_rooms: Option<i16>,
    /// Spaces which are not flats, ex: shops
    pub other_spaces: Option<i16>,
    pub levels: Option<i16>,
    pub built_year: Option<i16>,
    /// Area of all the levels of the building, in square meters
    pub levels_area_m2: Option<f64>,
    /// Area of the land, in square meters
    pub land_area_m2: Option<f64>,
    /// In dollars
    pub building_value: Option<i64>,
    pub use_code: Option<i16>,
    pub use_description: Option<String>,
    /// Ex: `3095 - 3105 Rue EDOUARD-MONTPETIT`
    pub addresses: Vec<String>,
}

/// Current RQA addresses with the same point, civic number and street name: the units of a building
#[derive(Debug, PartialEq, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RqaPoint {
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// Civic number, its suffix and street name
    pub text: String,
    /// Most frequent category of the addresses, ex: `RESI`
    pub category: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryTile {
    /// None without cadastre in the database
    pub lots: Option<Vec<Lot>>,
    /// Year of the owners of the lots
    pub former_year: Option<i32>,
    /// By id
    pub units: Vec<RegistryUnit>,
    pub rqa_points: Vec<RqaPoint>,
}

/// Lots, units and RQA addresses in these bounds. A lot can be larger than the bounds; a unit or an address on the
/// east or north limit is in the next tile only.
pub async fn registry_tile(bounds: Bounds) -> Result<RegistryTile> {
    let (lots, units, rqa_points) = tokio::try_join!(
        lots_in_bounds(bounds),
        units_in_bounds(bounds),
        rqa_points_in_bounds(bounds)
    )?;
    Ok(RegistryTile {
        lots,
        former_year: former_year(),
        units,
        rqa_points,
    })
}

/// SQL of the units which have a door to be placed on, already aligned on it or not, to use as a subquery: the units
/// used by the address validation, except the vacant lands (9100, 9900) and the roads and streets (4500 to 4599)
pub(super) fn alignable_units_sql() -> String {
    format!(
        "SELECT * FROM {} WHERE code_utilisation NOT IN (9100, 9900) \
         AND code_utilisation NOT BETWEEN 4500 AND 4599",
        get_full_pr_used_units_view()
    )
}

/// SQL condition true when `geog` is in the bounds $1 to $4 (west, south, east, north), without the east and north
/// limits
const IN_BOUNDS_SQL: &str = "geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography \
     AND ST_X(geog::geometry) >= $1 AND ST_X(geog::geometry) < $3 \
     AND ST_Y(geog::geometry) >= $2 AND ST_Y(geog::geometry) < $4";

async fn units_in_bounds([west, south, east, north]: Bounds) -> Result<Vec<RegistryUnit>> {
    let units = sqlx::query_as(&format!(
        "SELECT id_provinc AS id, ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat, \
         geog_changed_entrance_aligned AS aligned, COALESCE(geog_approximate, false) AS approximate, \
         building_flats AS flats, building_rental_rooms AS rental_rooms, building_non_flats_spaces AS other_spaces, \
         building_levels AS levels, building_start_date AS built_year, \
         building_levels_area_sq_m::float8 AS levels_area_m2, land_area_sq_m::float8 AS land_area_m2, \
         value_building AS building_value, code_utilisation AS use_code, \
         code_utilisation_description AS use_description, \
         COALESCE(string_to_array(addresses_text, '|'), ARRAY[]::text[]) AS addresses \
         FROM ({}) AS units WHERE {IN_BOUNDS_SQL} ORDER BY id_provinc",
        alignable_units_sql()
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(units)
}

async fn rqa_points_in_bounds([west, south, east, north]: Bounds) -> Result<Vec<RqaPoint>> {
    let points = sqlx::query_as(&format!(
        "SELECT lon, lat, text, mode() WITHIN GROUP (ORDER BY categorie) AS category \
         FROM (SELECT ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat, categorie, \
             concat_ws(' ', numero_municipal, numero_municipal_suffixe, odonyme_recompose_normal) AS text \
             FROM {} WHERE {IN_BOUNDS_SQL} AND NOT {}) AS addresses \
         GROUP BY lon, lat, text",
        get_full_rqa_table(),
        is_ended_sql("date_fin")
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(points)
}
