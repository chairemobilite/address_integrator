use anyhow::Context;
use socketioxide::extract::{AckSender, SocketRef};

use super::{Payload, SelectedStreet, Status};
use crate::db::get_shared_pool;
use crate::db::rqa::address_history::get_removed_addresses_geojson;
use crate::db::rqa::reports::get_reports_geojson;
use crate::db::rqa::street_addresses::get_street_addresses_geojson;

/// Register the RQA (Référentiel québécois des adresses) socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "rqa.streetAddresses",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(street_addresses(street).await)).ok();
        },
    );
    socket.on(
        "rqa.reportsGeojson",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(reports_geojson(code).await)).ok();
        },
    );
    socket.on(
        "rqa.removedAddresses",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(
                get_removed_addresses_geojson(code, &get_shared_pool().await).await,
            ))
            .ok();
        },
    );
}

/// Reported corrections of the RQA addresses of the municipality, as a GeoJSON FeatureCollection
async fn reports_geojson(code: i32) -> anyhow::Result<serde_json::Value> {
    get_reports_geojson(code).await
}

/// RQA address points of the selected street as a GeoJSON FeatureCollection
async fn street_addresses(street: SelectedStreet) -> anyhow::Result<serde_json::Value> {
    let geojson = get_street_addresses_geojson(street.source, street.id).await?;
    serde_json::from_str(&geojson).context("Invalid street addresses GeoJSON")
}
