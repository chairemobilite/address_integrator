use anyhow::Context;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::Status;
use crate::db::rqrr::queries::get_road_segments_geojson;

/// Register the RQRR (Référentiel québécois du réseau routier) socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "rqrr.roadSegments",
        async |Data(codes): Data<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(road_segments(&codes).await)).ok();
        },
    );
}

/// Road segments of the municipalities as a GeoJSON FeatureCollection
async fn road_segments(codes: &[i32]) -> anyhow::Result<serde_json::Value> {
    let geojson = get_road_segments_geojson(codes).await?;
    serde_json::from_str(&geojson).context("Invalid road segments GeoJSON")
}
