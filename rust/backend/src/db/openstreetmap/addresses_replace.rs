//! Replace the OSM addresses of a municipality, without any terminal output so the API server can
//! use it: all of them from Overpass, or those within map bounds from the main OSM API

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::{Postgres, Transaction};

use crate::cli::osm::addresses_import::{
    address_elements, element_records, insert_addresses_batch, keep_in_municipality,
};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{
    get_addresses_table, get_full_buildings_table, get_schema,
};
use crate::db::openstreetmap::interpolations_import::interpolation_node_ids;
use crate::db::openstreetmap::municipality_polygon::{
    build_addresses_query_by_polygons, municipality_outer_rings,
};
use crate::db::openstreetmap::streets_import::{fetch_overpass, overpass_client, Bounds};

/// Timeout of the Overpass request, the one of the addresses query
const ADDRESSES_TIMEOUT_SECONDS: u64 = 90;
/// Address records per insert query, 30 parameters each
const ADDRESSES_BATCH_SIZE: usize = 1000;

/// Download the OSM addresses of a municipality from Overpass, within its boundary of our database,
/// and replace its addresses in one transaction
///
/// * `municipality_code` - Municipality of the addresses
///
/// Returns the number of address records stored.
pub async fn replace_osm_addresses(municipality_code: i32) -> Result<usize> {
    let client = overpass_client(ADDRESSES_TIMEOUT_SECONDS)?;
    let query =
        build_addresses_query_by_polygons(&municipality_outer_rings(municipality_code).await?);
    let response: Value = serde_json::from_str(&fetch_overpass(&client, &query).await?)
        .context("Invalid Overpass response")?;
    let pool = get_shared_pool().await;
    let mut transaction = pool.begin().await?;
    let stored = store_addresses(&mut transaction, municipality_code, &response, None).await?;
    transaction.commit().await?;
    Ok(stored)
}

/// Replace the OSM addresses of a municipality, all of them or those within the bounds, by the
/// addresses of an Overpass `out center` response within the municipality. The stored records of the
/// downloaded elements are replaced too, wherever they are (e.g. moved from another municipality).
/// The nodes of the stored address interpolation lines are left out: they are on the line, near the street,
/// not on the door of their address, which is to add to OSM on its own point. The lines are thus stored first
/// (see `store_interpolations`).
/// Within bounds, the address of a stored building without a node within them is kept (see `store_buildings`).
///
/// * `transaction` - Transaction of the replacement
/// * `municipality_code` - Municipality of the addresses
/// * `response` - Overpass response, or one of `addresses_as_overpass`
/// * `bounds` - Bounds of the downloaded area, `None` for the whole municipality
///
/// Returns the number of address records stored.
pub async fn store_addresses(
    transaction: &mut Transaction<'_, Postgres>,
    municipality_code: i32,
    response: &Value,
    bounds: Option<Bounds>,
) -> Result<usize> {
    let elements = response["elements"]
        .as_array()
        .context("No elements in the Overpass response")?;
    let (mut addresses, _incomplete) = address_elements(elements);
    keep_in_municipality(&mut addresses, municipality_code).await?;
    let node_ids: Vec<i64> = addresses
        .iter()
        .filter(|address| address.element_type == "node")
        .map(|address| address.id)
        .collect();
    let on_lines = interpolation_node_ids(transaction, &node_ids).await?;
    addresses.retain(|address| address.element_type != "node" || !on_lines.contains(&address.id));
    let osm_ids: Vec<String> = addresses
        .iter()
        .map(|address| format!("{}/{}", address.element_type, address.id))
        .collect();
    let records: Vec<_> = addresses
        .iter()
        .flat_map(|address| {
            let (records, mismatch) = element_records(address, Some(municipality_code));
            if let Some(message) = mismatch {
                tracing::warn!("{message}");
            }
            records
        })
        .collect();

    let [west, south, east, north] = bounds.map_or([None; 4], |b| b.map(Some));
    let (schema, table) = (get_schema(), get_addresses_table());
    // The address of a stored building without a node within the bounds is kept, though its point is within
    // them: the OSM API returns a way only with one of its nodes within the bounds (see `store_buildings`)
    sqlx::query(&format!(
        r#"DELETE FROM "{schema}"."{table}" a
           WHERE (municipality_code = $1 AND ($2::float8 IS NULL OR (
                  ST_Intersects(geog, ST_MakeEnvelope($2, $3, $4, $5, 4326)::geography)
                  AND NOT EXISTS (
                      SELECT 1 FROM {buildings} b WHERE b.osm_id = a.osm_id AND NOT EXISTS (
                          SELECT 1 FROM ST_DumpPoints(b.geog::geometry) AS node
                          WHERE node.geom && ST_MakeEnvelope($2, $3, $4, $5, 4326))))))
              OR osm_id IN (SELECT unnest($6::text[]))"#,
        buildings = get_full_buildings_table()
    ))
    .bind(municipality_code)
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .bind(&osm_ids)
    .execute(&mut **transaction)
    .await?;
    for batch in records.chunks(ADDRESSES_BATCH_SIZE) {
        insert_addresses_batch(batch, table, schema, transaction).await?;
    }
    Ok(records.len())
}
