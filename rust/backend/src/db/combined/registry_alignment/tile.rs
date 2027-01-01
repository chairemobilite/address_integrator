//! Content of a map tile: lots of the cadastre, property registry units and RQA addresses, as they are in the database

use std::collections::HashMap;

use anyhow::Result;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::utils::format_postal_code_with_space;
use sqlx::postgres::PgRow;
use sqlx::{FromRow, Row};

use super::addresses::{named_addresses, Address, SourceAddress};
use super::civics::{
    rqa_civic_sql, unit_civic_sql, unit_civics_sql, unit_number_text_sql, unit_street_sql,
};
use super::decisions::{saved_decisions, DoorDecision, Postponed, Remark};
use crate::db::cadastre::connection::former_year;
use crate::db::cadastre::lots::{listed_lot_numbers, lots_in_bounds, Bounds, Lot};
use crate::db::combined::connection::get_full_combined_separated_units_table;
use crate::db::combined::matched_addresses::{rqa_osm_tags, RqaAddress};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_used_units_view,
};
use crate::db::rqa::connection::{
    get_full_address_history_table, get_full_address_versions_table,
    get_full_addresses_table as get_full_rqa_table, get_full_moved_points_table,
};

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
    /// Whether it was separated by hand from its OSM door
    pub separated: bool,
    /// Whether its point is approximate
    pub approximate: bool,
    /// Largest distance between its approximate point and the right one, in meters, None when unknown
    pub max_error_m: Option<i32>,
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
    /// Once each
    #[sqlx(skip)]
    pub addresses: Vec<Address>,
    /// Civic number of its addresses with its suffix, ex: `12A`, None without one, or when they have several. The
    /// second street of a house on a corner often has no number: it does not count.
    pub civic: Option<String>,
    /// None when its addresses are not postponed
    #[sqlx(skip)]
    pub postponed: Option<Postponed>,
    /// Reports and notes on its addresses
    #[sqlx(skip)]
    pub remarks: Vec<Remark>,
}

/// What a RQA point was placed with
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RqaLink {
    /// Property registry unit (`id_provinc`), None for an address without unit yet, ex: a new building
    pub unit_id: Option<String>,
    /// Number of the lot, None outside any lot
    pub lot: Option<String>,
    /// Door, None without one in OSM, or when its node was not sent to OSM yet
    pub osm_node_id: Option<i64>,
}

/// Current RQA addresses with the same point, civic number and street name: the units of a building
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RqaPoint {
    /// `identifiant_unique_adresse` of the addresses, sorted
    pub ids: Vec<String>,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// Civic number with its suffix, ex: `12A`
    pub civic: Option<String>,
    pub address: Address,
    /// Most frequent category of the addresses, ex: `RESI`
    pub category: Option<String>,
    /// Number of distinct unit numbers of the addresses, without the address without unit
    pub unit_count: i64,
    /// Numbers of the lots the RQA gives to the addresses, sorted: their point can be in another lot
    pub declared_lots: Vec<String>,
    /// For a point placed by hand, None at the point of the RQA
    pub link: Option<RqaLink>,
    /// Tags of its address when it is added to OSM, None when it is not to add as it is (see `rqa_osm_tags`)
    pub osm_tags: Option<Value>,
    /// Decision postponing its addresses, None when none of them is
    pub postponed: Option<Postponed>,
    /// Reports and notes on its addresses, once each
    pub remarks: Vec<Remark>,
}

/// RQA addresses with the same point, civic number and street name whose building was destroyed. The RQA only has the
/// ones destroyed in the year before its publication.
#[derive(Debug, PartialEq, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DestroyedAddress {
    /// First `identifiant_unique_adresse` of the addresses
    pub id: String,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// Civic number and street name in the RQA
    pub text: String,
    /// End date of the last one, ex: `2026-01-31`
    pub destroyed_on: String,
}

/// RQA addresses with the same last known point, civic number and street name, missing from the latest version of the RQA
#[derive(Debug, PartialEq, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RemovedAddress {
    /// First `identifiant_unique_adresse` of the addresses
    pub id: String,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// Civic number and street name in the RQA
    pub text: String,
    /// First version with them, None for the first one of the history: they can be older
    pub first_version: Option<NaiveDate>,
    /// Last version with one of them
    pub last_version: NaiveDate,
    /// End date of the last one, None for most of them: the RQA does not tell why it removed them
    pub destroyed_on: Option<NaiveDate>,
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
    /// Without those whose civic number and street name are still in the RQA
    pub destroyed_addresses: Vec<DestroyedAddress>,
    /// Without those whose civic number and street name are still in the RQA, destroyed or not
    pub removed_addresses: Vec<RemovedAddress>,
}

/// Lots, units and RQA addresses in these bounds. A lot can be larger than the bounds; a unit or an address on the
/// east or north limit is in the next tile only.
pub async fn registry_tile(bounds: Bounds) -> Result<RegistryTile> {
    let (lots, mut units, unit_addresses, rqa_rows, destroyed_addresses, removed_addresses) = tokio::try_join!(
        lots_in_bounds(bounds),
        units_in_bounds(bounds),
        unit_addresses_in_bounds(bounds),
        rqa_points_in_bounds(bounds),
        destroyed_addresses_in_bounds(bounds),
        removed_addresses_in_bounds(bounds)
    )?;
    let rqa_addresses = (rqa_rows.iter())
        .map(SourceAddress::from_row)
        .collect::<Result<Vec<_>, _>>()?;
    let (named, rqa_named) = named_addresses(&unit_addresses, &rqa_addresses).await?;
    let mut rqa_points: Vec<RqaPoint> = (rqa_rows.iter().zip(rqa_named))
        .map(|(row, address)| rqa_point(row, address))
        .collect();
    let mut by_unit: HashMap<&str, Vec<Address>> = HashMap::new();
    for (SourceAddress { id, .. }, address) in unit_addresses.iter().zip(named) {
        let addresses = by_unit.entry(id).or_default();
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    let unit_ids = Vec::from_iter(units.iter().map(|unit| unit.id.clone()));
    let rqa_ids = Vec::from_iter(rqa_points.iter().flat_map(|point| point.ids.clone()));
    let mut decisions = saved_decisions(&unit_ids, &rqa_ids).await?;
    for unit in &mut units {
        let of_unit = decisions.units.remove(&unit.id).unwrap_or_default();
        unit.postponed = of_unit.postponed;
        unit.remarks = of_unit.remarks;
        unit.addresses = by_unit.remove(unit.id.as_str()).unwrap_or_default();
    }
    for point in &mut rqa_points {
        // Postponed together from the map editor: the same decision
        point.postponed = (point.ids.iter()).find_map(|id| decisions.rqa_postponed.remove(id));
        for remark in (point.ids.iter()).flat_map(|id| decisions.rqa.remove(id).unwrap_or_default())
        {
            if !point.remarks.contains(&remark) {
                point.remarks.push(remark);
            }
        }
    }
    set_osm_tags(&mut rqa_points, &rqa_rows).await?;
    Ok(RegistryTile {
        lots,
        former_year: former_year(),
        units,
        rqa_points,
        destroyed_addresses,
        removed_addresses,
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
///
/// * `geog` - Column, ex: `u.geog`
fn in_bounds_sql(geog: &str) -> String {
    format!(
        "{geog} && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography \
         AND ST_X({geog}::geometry) >= $1 AND ST_X({geog}::geometry) < $3 \
         AND ST_Y({geog}::geometry) >= $2 AND ST_Y({geog}::geometry) < $4"
    )
}

async fn units_in_bounds([west, south, east, north]: Bounds) -> Result<Vec<RegistryUnit>> {
    let units = sqlx::query_as(&format!(
        "SELECT id_provinc AS id, ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat, \
         geog_changed_entrance_aligned AS aligned, COALESCE(geog_approximate, false) AS approximate, \
         CASE WHEN geog_approximate THEN geog_approximate_max_error_distance_m END AS max_error_m, \
         building_flats AS flats, building_rental_rooms AS rental_rooms, building_non_flats_spaces AS other_spaces, \
         building_levels AS levels, building_start_date AS built_year, \
         building_levels_area_sq_m::float8 AS levels_area_m2, land_area_sq_m::float8 AS land_area_m2, \
         value_building AS building_value, code_utilisation AS use_code, \
         code_utilisation_description AS use_description, \
         id_provinc IN (SELECT id_provinc FROM {}) AS separated, \
         (SELECT CASE WHEN count(DISTINCT civic) = 1 AND bool_and(civic IS NOT NULL) THEN min(civic) END \
             FROM (SELECT {} AS civic FROM {} a \
                 WHERE a.id_provinc = units.id_provinc AND a.address_civic_number_start > 0) AS c) AS civic \
         FROM ({}) AS units WHERE {} ORDER BY id_provinc",
        get_full_combined_separated_units_table(),
        unit_civic_sql("a"),
        get_full_pr_addresses_table(),
        alignable_units_sql(),
        in_bounds_sql("geog")
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(units)
}

/// SQL of the `SourceAddress` of units, with their street name in the property registry
///
/// * `condition` - SQL condition on the units `u`
pub(super) fn unit_addresses_sql(condition: &str) -> String {
    let (street, street_joins) = unit_street_sql("a");
    format!(
        "SELECT a.id_provinc::text AS id, a.code_int AS municipality_code, {} AS number, {} AS civics, \
         {street} AS street \
         FROM ({}) AS u JOIN {} a ON a.id_provinc = u.id_provinc {street_joins} \
         WHERE {condition} ORDER BY a.id_provinc, a.id",
        unit_number_text_sql("a"),
        unit_civics_sql("a"),
        alignable_units_sql(),
        get_full_pr_addresses_table()
    )
}

async fn unit_addresses_in_bounds(
    [west, south, east, north]: Bounds,
) -> Result<Vec<SourceAddress>> {
    let addresses = sqlx::query_as(&unit_addresses_sql(&in_bounds_sql("u.geog")))
        .bind(west)
        .bind(south)
        .bind(east)
        .bind(north)
        .fetch_all(&get_shared_pool().await)
        .await?;
    Ok(addresses)
}

/// Rows of the RQA points in the bounds, see `rqa_point`, with the columns of the `SourceAddress` of their first
/// address
async fn rqa_points_in_bounds([west, south, east, north]: Bounds) -> Result<Vec<PgRow>> {
    let rows = sqlx::query(&format!(
        "SELECT min(id) AS id, array_agg(id ORDER BY id) AS ids, lon, lat, civic, municipality_code, street, \
         COALESCE(civic, '') AS number, array_remove(ARRAY[civic], NULL) AS civics, \
         mode() WITHIN GROUP (ORDER BY categorie) AS category, count(DISTINCT numero_unite) AS unit_count, \
         array_remove(array_agg(DISTINCT NULLIF(code_postal, '')), NULL) AS postal_codes, \
         COALESCE(string_agg(DISTINCT numero_lot, ','), '') AS lots, is_moved, unit_id, lot, osm_node_id \
         FROM (SELECT identifiant_unique_adresse::text AS id, municipality_code, \
                 ST_X(place::geometry) AS lon, ST_Y(place::geometry) AS lat, categorie, numero_unite, numero_lot, \
                 code_postal, {} AS civic, odonyme_recompose_normal::text AS street, \
                 is_moved, unit_id::text, lot::text, osm_node_id \
             FROM ({}) AS placed) AS current \
         GROUP BY lon, lat, civic, municipality_code, street, is_moved, unit_id, lot, osm_node_id",
        rqa_civic_sql("placed"),
        placed_rqa_sql("", in_bounds_sql)
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows)
}

async fn destroyed_addresses_in_bounds(
    [west, south, east, north]: Bounds,
) -> Result<Vec<DestroyedAddress>> {
    let (table, civic) = (get_full_rqa_table(), rqa_civic_sql("a"));
    let addresses = sqlx::query_as(&format!(
        "SELECT min(a.identifiant_unique_adresse)::text AS id, \
         ST_X(a.geog::geometry) AS lon, ST_Y(a.geog::geometry) AS lat, \
         concat_ws(' ', {civic}, a.odonyme_recompose_normal) AS text, \
         max(a.date_fin)::date::text AS destroyed_on \
         FROM {table} a WHERE {} AND a.etat = 'Détruite' AND {} \
         AND NOT EXISTS (SELECT 1 FROM {table} c \
             WHERE c.odonyme_recompose_normal = a.odonyme_recompose_normal \
             AND c.municipality_code IS NOT DISTINCT FROM a.municipality_code \
             AND {} = {civic} AND NOT {}) \
         GROUP BY lon, lat, text",
        in_bounds_sql("a.geog"),
        is_ended_sql("a.date_fin"),
        rqa_civic_sql("c"),
        is_ended_sql("c.date_fin")
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(addresses)
}

async fn removed_addresses_in_bounds(
    [west, south, east, north]: Bounds,
) -> Result<Vec<RemovedAddress>> {
    let civic = rqa_civic_sql("h");
    let addresses = sqlx::query_as(&format!(
        "SELECT min(h.identifiant_unique_adresse)::text AS id, \
         ST_X(h.geog::geometry) AS lon, ST_Y(h.geog::geometry) AS lat, \
         concat_ws(' ', {civic}, h.odonyme_recompose_normal) AS text, \
         NULLIF(min(h.first_version), (SELECT min(version) FROM {versions})) AS first_version, \
         max(h.last_version) AS last_version, max(h.date_fin) AS destroyed_on \
         FROM {history} h WHERE {} AND h.last_version IS NOT NULL \
         AND NOT EXISTS (SELECT 1 FROM {} c \
             WHERE c.odonyme_recompose_normal = h.odonyme_recompose_normal \
             AND c.municipality_code IS NOT DISTINCT FROM h.municipality_code \
             AND {} IS NOT DISTINCT FROM {civic}) \
         GROUP BY lon, lat, text",
        in_bounds_sql("h.geog"),
        get_full_rqa_table(),
        rqa_civic_sql("c"),
        versions = get_full_address_versions_table(),
        history = get_full_address_history_table(),
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(addresses)
}

fn rqa_point(row: &PgRow, address: Address) -> RqaPoint {
    let is_moved: bool = row.get("is_moved");
    RqaPoint {
        ids: row.get("ids"),
        lon: row.get("lon"),
        lat: row.get("lat"),
        civic: row.get("civic"),
        address,
        category: row.get("category"),
        unit_count: row.get("unit_count"),
        declared_lots: listed_lot_numbers(row.get("lots")),
        link: is_moved.then(|| RqaLink {
            unit_id: row.get("unit_id"),
            lot: row.get("lot"),
            osm_node_id: row.get("osm_node_id"),
        }),
        osm_tags: None,
        postponed: None,
        remarks: vec![],
    }
}

/// Set the OSM tags of RQA points having their decisions, from their rows, in the same order
async fn set_osm_tags(points: &mut [RqaPoint], rows: &[PgRow]) -> Result<()> {
    let mut by_municipality: HashMap<i32, Vec<usize>> = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        if let Some(code) = row.get("municipality_code") {
            by_municipality.entry(code).or_default().push(index);
        }
    }
    let postal_codes = Vec::from_iter(rows.iter().map(|row| {
        let codes: Vec<String> = row.get("postal_codes");
        Vec::from_iter((codes.iter()).map(|code| format_postal_code_with_space(code)))
    }));
    for (code, indexes) in by_municipality {
        let addresses = Vec::from_iter(indexes.iter().map(|&index| {
            RqaAddress {
                civic: points[index].civic.as_deref(),
                street: points[index].address.street.as_deref(),
                postal_codes: &postal_codes[index],
                has_no_postal_code: (points[index].remarks.iter())
                    .any(|remark| remark.kind == DoorDecision::NoPostalCode),
                point: (points[index].lon, points[index].lat),
            }
        }));
        let tags = rqa_osm_tags(code, &addresses).await?;
        for (index, tags) in indexes.into_iter().zip(tags) {
            points[index].osm_tags = tags;
        }
    }
    Ok(())
}

/// SQL of the current RQA addresses of an area, with their point in `place`: the one placed by hand (`is_moved`), with its
/// `unit_id`, `lot` and `osm_node_id` (see `RqaLink`), or the one of the RQA
///
/// * `from` - Tables of the area, ex: `parts, `, empty without any
/// * `is_in_area_sql` - SQL condition true when a column is in the area
pub(super) fn placed_rqa_sql(from: &str, is_in_area_sql: impl Fn(&str) -> String) -> String {
    let (addresses, moved) = (get_full_rqa_table(), get_full_moved_points_table());
    let is_ended = is_ended_sql("a.date_fin");
    // The addresses at the point of the RQA and the moved ones apart: each search uses the index of its points
    format!(
        "SELECT a.*, a.geog AS place, false AS is_moved, NULL AS unit_id, NULL AS lot, NULL::bigint AS osm_node_id \
             FROM {from}{addresses} a WHERE {} AND NOT {is_ended} \
             AND NOT EXISTS (SELECT 1 FROM {moved} m \
                 WHERE m.identifiant_unique_adresse = a.identifiant_unique_adresse) \
         UNION ALL \
         SELECT a.*, m.geog, true, m.id_provinc, m.no_lot, m.osm_node_id \
             FROM {from}{moved} m, {addresses} a \
             WHERE {} AND a.identifiant_unique_adresse = m.identifiant_unique_adresse AND NOT {is_ended}",
        is_in_area_sql("a.geog"),
        is_in_area_sql("m.geog")
    )
}
