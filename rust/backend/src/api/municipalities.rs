use anyhow::{ensure, Context};
use serde::Deserialize;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::Status;
use crate::db::quebec_municipalities::queries::{
    get_bilingual_territory_names, get_municipalities_in_bounds_geojson,
    get_municipality_boundary_geojson, get_municipality_by_code, search_municipalities,
    Municipality,
};

const SEARCH_LIMIT: usize = 20;
/// Below this map zoom, the municipalities in a view are too many and too large to send
pub const MIN_IN_BOUNDS_ZOOM: f64 = 8.0;

/// Map view sent by `municipalities.inBounds`
#[derive(Debug, Deserialize)]
struct MapView {
    /// [west, south, east, north] in WGS84 degrees
    bounds: [f64; 4],
    zoom: f64,
}

/// Register the municipality socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "municipalities.search",
        async |Data(query): Data<String>, ack: AckSender| {
            ack.send(&Status::from(search(&query).await)).ok();
        },
    );
    socket.on(
        "municipalities.boundary",
        async |Data(code): Data<i32>, ack: AckSender| {
            ack.send(&Status::from(boundary(code).await)).ok();
        },
    );
    socket.on(
        "municipalities.bilingual",
        async |Data(code): Data<i32>, ack: AckSender| {
            ack.send(&Status::from(get_bilingual_territory_names(code).await))
                .ok();
        },
    );
    socket.on(
        "municipalities.inBounds",
        async |Data(view): Data<MapView>, ack: AckSender| {
            ack.send(&Status::from(in_bounds(view).await)).ok();
        },
    );
}

/// A numeric query is a municipality code, otherwise a full or partial name
async fn search(query: &str) -> anyhow::Result<Vec<Municipality>> {
    let query = query.trim();
    match query.parse::<i32>() {
        Ok(code) => Ok(get_municipality_by_code(code).await?.into_iter().collect()),
        Err(_) => search_municipalities(query, SEARCH_LIMIT).await,
    }
}

/// GeoJSON geometry of the municipality, `None` when the code is unknown
async fn boundary(code: i32) -> anyhow::Result<Option<serde_json::Value>> {
    get_municipality_boundary_geojson(code)
        .await?
        .map(|geojson| serde_json::from_str(&geojson).context("Invalid boundary GeoJSON"))
        .transpose()
}

/// Municipalities intersecting the map view as a GeoJSON FeatureCollection, simplified to about half a
/// pixel at the view zoom (MapLibre 512 px tiles)
async fn in_bounds(view: MapView) -> anyhow::Result<serde_json::Value> {
    ensure!(
        view.zoom >= MIN_IN_BOUNDS_ZOOM,
        "Zoom {} is below {MIN_IN_BOUNDS_ZOOM}",
        view.zoom
    );
    let tolerance = 360.0 / (512.0 * 2f64.powf(view.zoom)) / 2.0;
    let geojson = get_municipalities_in_bounds_geojson(view.bounds, tolerance).await?;
    serde_json::from_str(&geojson).context("Invalid municipalities GeoJSON")
}
