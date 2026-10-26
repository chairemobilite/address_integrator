use serde::Serialize;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::Status;
use crate::db::openstreetmap::streets_import::replace_osm_streets;

/// Register the OpenStreetMap socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "osm.replaceStreets",
        async |Data(codes): Data<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(replace_streets(&codes).await)).ok();
        },
    );
}

/// Number of OSM streets downloaded for a municipality
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReplacedStreets {
    municipality_code: i32,
    streets: usize,
}

/// Download the OSM streets of the municipalities and replace them in the OSM streets table, one
/// municipality at a time to limit the load on the Overpass server
async fn replace_streets(codes: &[i32]) -> anyhow::Result<Vec<ReplacedStreets>> {
    let mut replaced = Vec::with_capacity(codes.len());
    for &municipality_code in codes {
        replaced.push(ReplacedStreets {
            municipality_code,
            streets: replace_osm_streets(municipality_code).await?,
        });
    }
    Ok(replaced)
}
