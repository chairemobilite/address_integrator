//! Addresses of a sector left to validate in the address validation, missing from OSM, or postponed and still in OSM

use anyhow::Result;
use serde_json::Value;

use super::decisions::postponed_ids_sql;
use super::postponed_in_osm::postponed_in_osm;
use super::sector::{parts_sql, sector_key, SectorKey};
use crate::db::combined::connection::get_full_combined_addresses_to_process_table;
use crate::db::combined::matched_addresses::{addresses_to_process, AddressToProcess};
use crate::db::get_shared_pool;

/// Addresses of a sector left to validate or to add to OSM, from south to north, without those of the postponed units,
/// which are only there when they are still in OSM.
/// None when the sector does not exist. The list is saved for `saved_addresses_to_process`: when it cannot be, it is
/// returned all the same.
///
/// * `municipality_code`, `name` - See `sector::sector_named`
pub async fn sector_addresses_to_process(
    municipality_code: i32,
    name: &str,
) -> Result<Option<Vec<AddressToProcess>>> {
    let Some(key) = sector_key(municipality_code, name).await? else {
        return Ok(None);
    };
    let bounds = sector_bounds(&key).await?;
    let (addresses, still_in_osm) =
        tokio::try_join!(addresses_to_process(key.0, bounds), postponed_in_osm(&key))?;
    let is_kept = are_kept(&key, &addresses).await?;
    let mut addresses = Vec::from_iter(
        (addresses.into_iter().zip(is_kept))
            .filter_map(|(address, is_kept)| is_kept.then_some(address))
            .chain(still_in_osm),
    );
    addresses.sort_by(|a, b| a.lat.total_cmp(&b.lat));
    if let Err(error) = save_addresses_to_process(municipality_code, name, &addresses).await {
        tracing::error!("The addresses to process of {name} are not saved: {error:#}");
    }
    Ok(Some(addresses))
}

/// Last list made by `sector_addresses_to_process` for a sector, as sent to iD: an address can be settled since.
/// None when there is none.
///
/// * `municipality_code`, `name` - See `sector::sector_named`
pub async fn saved_addresses_to_process(
    municipality_code: i32,
    name: &str,
) -> Result<Option<Value>> {
    let addresses: Option<String> = sqlx::query_scalar(&format!(
        "SELECT addresses::text FROM {} WHERE municipality_code = $1 AND sector_name = $2",
        get_full_combined_addresses_to_process_table()
    ))
    .bind(municipality_code)
    .bind(name)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    Ok(addresses
        .map(|addresses| serde_json::from_str(&addresses))
        .transpose()?)
}

/// Save the list of a sector, instead of its last one
async fn save_addresses_to_process(
    municipality_code: i32,
    name: &str,
    addresses: &[AddressToProcess],
) -> Result<()> {
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, sector_name, addresses) VALUES ($1, $2, $3::jsonb) \
         ON CONFLICT (municipality_code, sector_name) DO UPDATE SET addresses = EXCLUDED.addresses",
        get_full_combined_addresses_to_process_table()
    ))
    .bind(municipality_code)
    .bind(name)
    .bind(serde_json::to_string(addresses)?)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// West, south, east and north limits of a sector
async fn sector_bounds((code, kind, name): &SectorKey) -> Result<[f64; 4]> {
    let (west, south, east, north) = sqlx::query_as(&format!(
        "WITH {} SELECT ST_XMin(area), ST_YMin(area), ST_XMax(area), ST_YMax(area) \
         FROM (SELECT ST_Extent(shape) AS area FROM parts) AS extent",
        parts_sql()
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .fetch_one(&get_shared_pool().await)
    .await?;
    Ok([west, south, east, north])
}

/// Whether each address is in the sector, its unit not being postponed
async fn are_kept(
    (code, kind, name): &SectorKey,
    addresses: &[AddressToProcess],
) -> Result<Vec<bool>> {
    let is_kept = sqlx::query_scalar(&format!(
        "WITH {}, postponed AS MATERIALIZED (SELECT id::text FROM ({}) AS p (id)) \
         SELECT EXISTS (SELECT 1 FROM parts WHERE ST_Intersects(parts.shape, ST_Point(a.lon, a.lat, 4326))) \
             AND NOT EXISTS (SELECT 1 FROM postponed WHERE postponed.id = a.unit_id) \
         FROM unnest($4::float8[], $5::float8[], $6::text[]) WITH ORDINALITY AS a (lon, lat, unit_id, position) \
         ORDER BY a.position",
        parts_sql(),
        postponed_ids_sql()
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .bind(Vec::from_iter(addresses.iter().map(|address| address.lon)))
    .bind(Vec::from_iter(addresses.iter().map(|address| address.lat)))
    .bind(Vec::from_iter(addresses.iter().map(|address| address.unit_id.clone())))
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(is_kept)
}
