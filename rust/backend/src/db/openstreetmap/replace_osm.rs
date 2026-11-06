//! Replace the OSM streets, addresses and buildings of municipalities: all of them from Overpass, or
//! those within map bounds from the main OSM API, real-time while an Overpass server can be updated
//! only daily

use anyhow::Result;
use serde::Serialize;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::addresses_replace::{replace_osm_addresses, store_addresses};
use crate::db::openstreetmap::buildings_import::{
    parse_buildings, replace_osm_buildings, store_buildings,
};
use crate::db::openstreetmap::osm_api::{
    addresses_as_overpass, buildings_as_overpass, fetch_map_in_bounds, streets_as_overpass,
};
use crate::db::openstreetmap::streets_import::{
    overpass_client, replace_osm_streets, replace_osm_streets_in_bounds, Bounds,
};

/// Timeout of the OSM API requests
const OSM_API_TIMEOUT_SECONDS: u64 = 120;

/// Numbers of OSM streets, address records and buildings stored for a municipality
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplacedOsm {
    pub municipality_code: i32,
    pub streets: usize,
    pub addresses: usize,
    pub buildings: usize,
}

/// Download the OSM streets, addresses and buildings of a municipality from Overpass and replace
/// them, each in its own transaction
///
/// * `municipality_code` - Municipality of the OSM data
pub async fn replace_osm(municipality_code: i32) -> Result<ReplacedOsm> {
    Ok(ReplacedOsm {
        municipality_code,
        streets: replace_osm_streets(municipality_code).await?,
        addresses: replace_osm_addresses(municipality_code).await?,
        buildings: replace_osm_buildings(municipality_code).await?,
    })
}

/// Download the OSM elements within the bounds from the main OSM API, and replace the streets,
/// addresses and buildings of the municipalities within the bounds in one transaction. The bounds
/// must be small enough for the OSM API (see `osm_api`).
///
/// * `municipality_codes` - Municipalities of the OSM data
/// * `bounds` - Bounds of the area to download
pub async fn replace_osm_in_bounds(
    municipality_codes: &[i32],
    bounds: Bounds,
) -> Result<Vec<ReplacedOsm>> {
    let map = fetch_map_in_bounds(&overpass_client(OSM_API_TIMEOUT_SECONDS)?, bounds).await?;
    let streets = streets_as_overpass(&map).to_string();
    let addresses = addresses_as_overpass(&map);
    let buildings = parse_buildings(&buildings_as_overpass(&map).to_string())?;

    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    let mut replaced = Vec::with_capacity(municipality_codes.len());
    for &municipality_code in municipality_codes {
        replaced.push(ReplacedOsm {
            municipality_code,
            streets: replace_osm_streets_in_bounds(
                &mut transaction,
                municipality_code,
                bounds,
                &streets,
            )
            .await?,
            addresses: store_addresses(
                &mut transaction,
                municipality_code,
                &addresses,
                Some(bounds),
            )
            .await?,
            buildings: store_buildings(
                &mut transaction,
                municipality_code,
                &buildings,
                Some(bounds),
            )
            .await?,
        });
    }
    transaction.commit().await?;
    Ok(replaced)
}
