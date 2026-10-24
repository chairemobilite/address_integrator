use anyhow::Context;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::Status;
use crate::db::quebec_municipalities::queries::{
    get_municipality_boundary_geojson, get_municipality_by_code, search_municipalities,
    Municipality,
};

const SEARCH_LIMIT: usize = 20;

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
