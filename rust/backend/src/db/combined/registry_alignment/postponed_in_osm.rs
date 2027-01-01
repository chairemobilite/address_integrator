//! Postponed addresses of a sector which are still in OSM, where iD removes them once they are postponed

use std::collections::BTreeMap;

use anyhow::Result;

use super::civics::{
    osm_civic_sql, rqa_civic_sql, unit_numbers_columns, unit_street_sql, UnitNumbers,
};
use super::decisions::postponed_source_ids_sql;
use super::sector::{in_part_sql, parts_sql, SectorKey};
use super::tile::{alignable_units_sql, placed_rqa_sql};
use crate::db::combined::matched_addresses::{
    AddressProblem, AddressToProcess, MAX_UNMOVED_OSM_DISTANCE_M,
};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_table;
use crate::db::property_registry::connection::get_full_addresses_table as get_full_pr_addresses_table;
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Postponed address with one of the OSM addresses around it
#[derive(sqlx::FromRow)]
struct PostponedNearOsm {
    /// One of these two ids only, as in `AddressToProcess`
    unit_id: Option<String>,
    rqa_id: Option<String>,
    lon: f64,
    lat: f64,
    #[sqlx(flatten)]
    numbers: UnitNumbers,
    street: String,
    osm_civic: String,
    osm_street: String,
}

/// Postponed addresses of a sector, without those to validate again, whose number and street are in OSM within
/// `MAX_UNMOVED_OSM_DISTANCE_M`. iD, which has the OSM data as it is now and the other units with the same address, has
/// the last word.
pub(super) async fn postponed_in_osm(key: &SectorKey) -> Result<Vec<AddressToProcess>> {
    let (code, kind, name) = key;
    let (street, street_joins) = unit_street_sql("a");
    let rows: Vec<PostponedNearOsm> = sqlx::query_as(&format!(
        "WITH {parts}, postponed AS MATERIALIZED ( \
             SELECT DISTINCT u.id_provinc::text AS unit_id, NULL AS rqa_id, u.geog AS place, {numbers}, {street} AS street \
             FROM parts, ({alignable}) AS u JOIN {pr} a ON a.id_provinc = u.id_provinc {street_joins} \
             WHERE u.id_provinc::text IN ({postponed_units}) AND {unit_in_part} AND a.address_civic_number_start > 0 \
             UNION ALL \
             SELECT DISTINCT NULL, r.identifiant_unique_adresse::text, r.place, {rqa_civic}, \
                 r.numero_municipal::int, r.numero_municipal::int, r.odonyme_recompose_normal::text \
             FROM ({placed_rqa}) AS r \
             WHERE r.identifiant_unique_adresse::text IN ({postponed_rqa}) AND r.numero_municipal IS NOT NULL) \
         SELECT p.unit_id, p.rqa_id, ST_X(p.place::geometry) AS lon, ST_Y(p.place::geometry) AS lat, \
             p.civic, p.first_number, p.last_number, p.street, {osm_civic} AS osm_civic, o.street::text AS osm_street \
         FROM postponed p JOIN {osm} o ON ST_DWithin(o.geog, p.place, {MAX_UNMOVED_OSM_DISTANCE_M}) \
         WHERE p.street IS NOT NULL AND o.housenumber IS NOT NULL AND o.street IS NOT NULL",
        parts = parts_sql(),
        numbers = unit_numbers_columns("a"),
        alignable = alignable_units_sql(),
        pr = get_full_pr_addresses_table(),
        postponed_units = postponed_source_ids_sql("pr"),
        unit_in_part = in_part_sql("u.geog"),
        rqa_civic = rqa_civic_sql("r"),
        placed_rqa = placed_rqa_sql("parts, ", in_part_sql),
        postponed_rqa = postponed_source_ids_sql("rqa"),
        osm_civic = osm_civic_sql("o"),
        osm = get_full_osm_table(),
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let found = rows.into_iter().filter(|row| {
        row.numbers.has(&row.osm_civic)
            && street_key(&row.street, *code) == street_key(&row.osm_street, *code)
    });
    let by_id = BTreeMap::from_iter(found.map(|row| {
        let id = (row.unit_id.clone(), row.rqa_id.clone());
        let address = AddressToProcess {
            unit_id: row.unit_id,
            rqa_id: row.rqa_id,
            lon: row.lon,
            lat: row.lat,
            problem: AddressProblem::ToRemove,
        };
        (id, address)
    }));
    Ok(by_id.into_values().collect())
}
