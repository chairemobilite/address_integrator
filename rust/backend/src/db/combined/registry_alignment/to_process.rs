//! Addresses of a sector left to validate in the address validation, or missing from OSM

use anyhow::Result;

use super::decisions::postponed_ids_sql;
use super::sector::{parts_sql, sector_key, SectorKey};
use crate::db::combined::matched_addresses::{addresses_to_process, AddressToProcess};
use crate::db::get_shared_pool;

/// Addresses of a sector left to validate or to add to OSM, from south to north, without those of the postponed units.
/// None when the sector does not exist.
///
/// * `municipality_code`, `name` - See `sector::sector_named`
pub async fn sector_addresses_to_process(
    municipality_code: i32,
    name: &str,
) -> Result<Option<Vec<AddressToProcess>>> {
    let Some(key) = sector_key(municipality_code, name).await? else {
        return Ok(None);
    };
    let addresses = addresses_to_process(key.0, sector_bounds(&key).await?).await?;
    let is_kept = are_kept(&key, &addresses).await?;
    Ok(Some(
        (addresses.into_iter().zip(is_kept))
            .filter_map(|(address, is_kept)| is_kept.then_some(address))
            .collect(),
    ))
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
