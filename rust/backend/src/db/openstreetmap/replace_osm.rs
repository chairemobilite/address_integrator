//! Replace the OSM streets, addresses and buildings of municipalities: all of them from Overpass, or
//! those within map bounds from the main OSM API, real-time while an Overpass server can be updated
//! only daily. The named places are only replaced within map bounds (see `places_import`).

use anyhow::Result;
use serde::Serialize;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::addresses_replace::{replace_osm_addresses, store_addresses};
use crate::db::openstreetmap::buildings_import::{
    parse_buildings, replace_osm_buildings, store_buildings,
};
use crate::db::openstreetmap::interpolations_import::{
    parse_interpolations, replace_osm_interpolations, store_interpolations,
};
use crate::db::openstreetmap::osm_api::{
    addresses_as_overpass, buildings_as_overpass, fetch_map_in_bounds, fetch_place_relations,
    interpolations_as_overpass, places_as_overpass, streets_as_overpass,
};
use crate::db::openstreetmap::places_import::{parse_places, store_places};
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
    /// None when the streets are not downloaded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub streets: Option<usize>,
    pub addresses: usize,
    /// None when the buildings are not downloaded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buildings: Option<usize>,
}

/// Download the OSM address interpolation lines and addresses of a municipality from Overpass and replace them,
/// each in its own transaction
///
/// * `municipality_code` - Municipality of the OSM data
///
/// Returns the number of address records stored.
pub async fn replace_osm_addresses_and_interpolations(municipality_code: i32) -> Result<usize> {
    // The lines first: their nodes are not stored as addresses
    replace_osm_interpolations(municipality_code).await?;
    replace_osm_addresses(municipality_code).await
}

/// Download the OSM streets, addresses, address interpolation lines and buildings of a municipality from
/// Overpass and replace them, each in its own transaction
///
/// * `municipality_code` - Municipality of the OSM data
pub async fn replace_osm(municipality_code: i32) -> Result<ReplacedOsm> {
    Ok(ReplacedOsm {
        municipality_code,
        streets: Some(replace_osm_streets(municipality_code).await?),
        addresses: replace_osm_addresses_and_interpolations(municipality_code).await?,
        buildings: Some(replace_osm_buildings(municipality_code).await?),
    })
}

/// Download the OSM elements within the bounds from the main OSM API, and replace the streets,
/// addresses, address interpolation lines and buildings of the municipalities within the bounds, and the places
/// within the bounds, in one transaction. The bounds must be small enough for the OSM API (see `osm_api`).
///
/// * `municipality_codes` - Municipalities of the OSM data
/// * `bounds` - Bounds of the area to download
pub async fn replace_osm_in_bounds(
    municipality_codes: &[i32],
    bounds: Bounds,
) -> Result<Vec<ReplacedOsm>> {
    let client = overpass_client(OSM_API_TIMEOUT_SECONDS)?;
    let map = fetch_map_in_bounds(&client, bounds).await?;
    let streets = streets_as_overpass(&map).to_string();
    let addresses = addresses_as_overpass(&map);
    let interpolations = parse_interpolations(&interpolations_as_overpass(&map))?;
    let buildings = parse_buildings(&buildings_as_overpass(&map).to_string())?;
    let relations = fetch_place_relations(&client, &map).await?;
    let places = parse_places(&places_as_overpass(&map, &relations).to_string())?;

    let pool = get_shared_pool().await;
    let mut transaction = pool.begin().await?;
    store_places(&mut transaction, &places, bounds).await?;
    let mut replaced = Vec::with_capacity(municipality_codes.len());
    for &municipality_code in municipality_codes {
        // The lines first: their nodes are not stored as addresses
        store_interpolations(
            &mut transaction,
            municipality_code,
            &interpolations,
            Some(bounds),
        )
        .await?;
        replaced.push(ReplacedOsm {
            municipality_code,
            streets: Some(
                replace_osm_streets_in_bounds(
                    &mut transaction,
                    municipality_code,
                    bounds,
                    &streets,
                )
                .await?,
            ),
            addresses: store_addresses(
                &mut transaction,
                municipality_code,
                &addresses,
                Some(bounds),
            )
            .await?,
            buildings: Some(
                store_buildings(
                    &mut transaction,
                    municipality_code,
                    &buildings,
                    Some(bounds),
                )
                .await?,
            ),
        });
    }
    transaction.commit().await?;
    Ok(replaced)
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    #[test]
    fn test_replaced_osm_json() {
        // (description, streets, buildings, expected JSON)
        let cases: Vec<(&str, Option<usize>, Option<usize>, Value)> = vec![
            (
                "streets, addresses and buildings",
                Some(12),
                Some(0),
                json!({
                    "municipalityCode": 1042,
                    "streets": 12,
                    "addresses": 345,
                    "buildings": 0,
                }),
            ),
            (
                "addresses only",
                None,
                None,
                json!({ "municipalityCode": 1042, "addresses": 345 }),
            ),
        ];
        for (description, streets, buildings, expected) in cases {
            let replaced = ReplacedOsm {
                municipality_code: 1042,
                streets,
                addresses: 345,
                buildings,
            };
            assert_eq!(
                serde_json::to_value(replaced).unwrap(),
                expected,
                "{description}"
            );
        }
    }
}
