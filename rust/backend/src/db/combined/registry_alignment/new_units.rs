//! Units new in the property registry whose building was already there for the RQA and OSM: the RQA addresses of such a
//! building, placed by hand without unit (see `RqaLink`), have their unit placed with them once the registry has it

use std::collections::{HashMap, HashSet};

use anyhow::{ensure, Result};
use shared::types::address_validation::distance_meters;

use super::civics::{osm_civic_sql, rqa_civic_sql, unit_civic_sql, unit_street_sql};
use super::decisions::postponed_ids_sql;
use super::ignored::ignored_units;
use super::points::{ensure_reference, save_points, MovedRqaPoint, RqaPointMove, UnitsPoint};
use super::tile::{alignable_units_sql, RqaLink};
use super::warnings::{lots_sql, MAX_DISTANCE_M};
use crate::db::cadastre::connection::get_full_lots_table;
use crate::db::combined::connection::get_full_combined_separated_units_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_table;
use crate::db::property_registry::connection::get_full_addresses_table as get_full_pr_addresses_table;
use crate::db::rqa::connection::{
    get_full_addresses_table as get_full_rqa_table, get_full_moved_points_table,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Largest distance between units at the same place, in meters: the one of iD (`STACKED_DISTANCE_M`)
const STACKED_DISTANCE_M: f64 = 1.0;

/// What was done with the RQA points placed without unit
#[derive(Debug, Default, PartialEq)]
pub struct NewUnitsReport {
    /// Addresses whose units are placed with them
    pub placed: Vec<String>,
    /// Addresses to place by hand in iD, as their lot has units, with the reason
    pub left: Vec<(String, &'static str)>,
    /// Addresses whose lot has no unit yet
    pub waiting: Vec<String>,
}

/// RQA addresses with the same point, civic number and street, placed without unit
#[derive(sqlx::FromRow)]
struct PendingPoint {
    ids: Vec<String>,
    lon: f64,
    lat: f64,
    /// Civic number with its suffix, ex: `12A`
    civic: Option<String>,
    street: Option<String>,
    municipality_code: Option<i32>,
    text: String,
    /// Several ones on their common limit
    lots: Vec<String>,
}

/// Address of a unit in the lot of a pending point
#[derive(sqlx::FromRow)]
struct LotUnit {
    id: String,
    lon: f64,
    lat: f64,
    lot: String,
    /// Whether it was already aligned, separated, postponed or ignored by hand
    is_settled: bool,
    /// None without civic number, or for several ones
    civic: Option<String>,
    street: String,
}

/// OSM node with the civic number of a pending point
#[derive(sqlx::FromRow)]
struct OsmNode {
    /// Index of the point
    point: i64,
    id: i64,
    lon: f64,
    lat: f64,
    street: String,
}

/// Place the units of the RQA points placed by hand without unit on the OSM node of their address, with these points,
/// when nothing is ambiguous: the lot of the point has a single place of units, all with only its civic number and
/// street, and a single OSM node near it has this address.
///
/// * `reference` - Whether the property registry read is the reference one (see
///   `property_registry::connection::is_reference`)
/// * `dry_run` - Only tell what would be done
///
/// # Errors
///
/// Without cadastre, or when the property registry is a copy, except for a dry run: nothing is then written
pub async fn place_new_units(reference: bool, dry_run: bool) -> Result<NewUnitsReport> {
    if !dry_run {
        ensure_reference(reference)?;
    }
    let has_lots: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(get_full_lots_table())
        .fetch_one(&get_shared_pool().await)
        .await?;
    ensure!(
        has_lots,
        "The units are found by their lot: the cadastre is missing"
    );
    let pending = pending_points().await?;
    let (units, nodes) = tokio::try_join!(units_of_lots(&pending), osm_nodes(&pending))?;
    let mut by_lot: HashMap<&str, Vec<&LotUnit>> = HashMap::new();
    for unit in &units {
        by_lot.entry(&unit.lot).or_default().push(unit);
    }
    let mut points_by_lot: HashMap<&str, usize> = HashMap::new();
    for lot in pending.iter().flat_map(|point| &point.lots) {
        *points_by_lot.entry(lot).or_default() += 1;
    }

    let mut report = NewUnitsReport::default();
    let (mut unit_points, mut rqa_points) = (Vec::new(), Vec::new());
    for (index, point) in pending.iter().enumerate() {
        let text = point.text.clone();
        let [lot] = point.lots.as_slice() else {
            report.left.push((text, "not in a single lot"));
            continue;
        };
        let Some(units) = by_lot.get(lot.as_str()) else {
            report.waiting.push(text);
            continue;
        };
        if points_by_lot[lot.as_str()] > 1 {
            report
                .left
                .push((text, "several RQA points without unit in its lot"));
            continue;
        }
        let nodes = nodes.iter().filter(|node| node.point == index as i64);
        match node_for_units(point, units, nodes) {
            Ok(node) => {
                let (units, rqa) = moves_to(node, units, point, lot);
                unit_points.push(units);
                rqa_points.push(rqa);
                report.placed.push(text);
            }
            Err(reason) => report.left.push((text, reason)),
        }
    }
    if !dry_run {
        save_points(&unit_points, &rqa_points, reference).await?;
    }
    Ok(report)
}

/// OSM node where to place the units of a lot, or why they are not placed
fn node_for_units<'a>(
    point: &PendingPoint,
    units: &[&LotUnit],
    nodes: impl Iterator<Item = &'a OsmNode>,
) -> Result<&'a OsmNode, &'static str> {
    let (Some(civic), Some(street), Some(code)) =
        (&point.civic, &point.street, point.municipality_code)
    else {
        return Err("RQA address without civic number, street or municipality");
    };
    let first = units[0];
    if units.iter().any(|unit| unit.is_settled) {
        return Err("units already aligned, separated, postponed or ignored");
    }
    if (units.iter())
        .any(|unit| distance_meters(first.lat, first.lon, unit.lat, unit.lon) > STACKED_DISTANCE_M)
    {
        return Err("units at several places in its lot");
    }
    let key = street_key(street, code);
    if (units.iter())
        .any(|unit| unit.civic.as_ref() != Some(civic) || street_key(&unit.street, code) != key)
    {
        return Err("units with another address in its lot");
    }
    let mut nodes = nodes.filter(|node| street_key(&node.street, code) == key);
    match (nodes.next(), nodes.next()) {
        (Some(node), None) => Ok(node),
        (None, _) => Err("no OSM node with its address"),
        (Some(_), Some(_)) => Err("several OSM nodes with its address"),
    }
}

/// Points to save to put units and their RQA point on an OSM node
fn moves_to(
    node: &OsmNode,
    units: &[&LotUnit],
    point: &PendingPoint,
    lot: &str,
) -> (UnitsPoint, RqaPointMove) {
    // A unit is there once by address
    let ids: HashSet<&String> = units.iter().map(|unit| &unit.id).collect();
    let mut ids: Vec<String> = ids.into_iter().cloned().collect();
    ids.sort();
    let link = RqaLink {
        unit_id: Some(ids[0].clone()),
        lot: Some(lot.to_string()),
        osm_node_id: Some(node.id),
    };
    let (lon, lat) = (node.lon, node.lat);
    (
        UnitsPoint {
            ids,
            lon,
            lat,
            aligned: Some(true),
            separated: false,
            approximate: false,
            max_error_m: None,
        },
        RqaPointMove {
            ids: point.ids.clone(),
            moved: Some(MovedRqaPoint { lon, lat, link }),
        },
    )
}

/// Current RQA addresses placed by hand without unit
async fn pending_points() -> Result<Vec<PendingPoint>> {
    let points = sqlx::query_as(&format!(
        "SELECT array_agg(id ORDER BY id) AS ids, ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat, \
         civic, street, municipality_code, concat_ws(' ', civic, street) AS text, {lots} AS lots \
         FROM (SELECT a.identifiant_unique_adresse::text AS id, m.geog, {civic} AS civic, \
                 a.odonyme_recompose_normal::text AS street, a.municipality_code \
             FROM {moved} m JOIN {rqa} a ON a.identifiant_unique_adresse = m.identifiant_unique_adresse \
             WHERE m.id_provinc IS NULL AND NOT {is_ended}) AS pending \
         GROUP BY geog, civic, street, municipality_code ORDER BY municipality_code, street, civic, ids",
        lots = lots_sql("pending.geog"),
        civic = rqa_civic_sql("a"),
        moved = get_full_moved_points_table(),
        rqa = get_full_rqa_table(),
        is_ended = is_ended_sql("a.date_fin"),
    ))
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(points)
}

/// Units in the lots of pending points, once by address
async fn units_of_lots(pending: &[PendingPoint]) -> Result<Vec<LotUnit>> {
    let lots: Vec<&String> = pending.iter().flat_map(|point| &point.lots).collect();
    let ignored = Vec::from_iter(ignored_units(None).await?.into_keys());
    let (street, street_joins) = unit_street_sql("a");
    let units = sqlx::query_as(&format!(
        "SELECT u.id_provinc::text AS id, ST_X(u.geog::geometry) AS lon, ST_Y(u.geog::geometry) AS lat, \
         l.no_lot::text AS lot, COALESCE(u.geog_changed_entrance_aligned, false) \
             OR EXISTS (SELECT 1 FROM {separated} s WHERE s.id_provinc = u.id_provinc) \
             OR u.id_provinc::text IN ({postponed}) \
             OR u.id_provinc::text IN (SELECT unnest($2::text[])) AS is_settled, \
         {civic} AS civic, {street} AS street \
         FROM {lots_table} l \
         JOIN ({alignable}) AS u ON u.geog && l.shape::geography AND ST_Intersects(l.shape, u.geog::geometry) \
         LEFT JOIN {addresses} a ON a.id_provinc = u.id_provinc {street_joins} \
         WHERE l.no_lot::text = ANY($1::text[])",
        separated = get_full_combined_separated_units_table(),
        postponed = postponed_ids_sql(),
        civic = unit_civic_sql("a"),
        lots_table = get_full_lots_table(),
        alignable = alignable_units_sql(),
        addresses = get_full_pr_addresses_table(),
    ))
    .bind(lots)
    .bind(ignored)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(units)
}

/// OSM nodes near pending points, with their civic number and a street
async fn osm_nodes(pending: &[PendingPoint]) -> Result<Vec<OsmNode>> {
    let nodes = sqlx::query_as(&format!(
        "SELECT p.index - 1 AS point, o.element_id AS id, ST_X(o.geog::geometry) AS lon, \
         ST_Y(o.geog::geometry) AS lat, o.street::text AS street \
         FROM unnest($1::float8[], $2::float8[], $3::text[]) WITH ORDINALITY AS p (lon, lat, civic, index) \
         JOIN {} o ON ST_DWithin(o.geog, ST_Point(p.lon, p.lat, 4326)::geography, {MAX_DISTANCE_M}) \
         WHERE o.element_type = 'node' AND o.street IS NOT NULL AND {} = p.civic",
        get_full_osm_table(),
        osm_civic_sql("o"),
    ))
    .bind(Vec::from_iter(pending.iter().map(|point| point.lon)))
    .bind(Vec::from_iter(pending.iter().map(|point| point.lat)))
    .bind(Vec::from_iter(pending.iter().map(|point| &point.civic)))
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(nodes)
}
