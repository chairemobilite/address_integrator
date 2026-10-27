use anyhow::Context;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::{SelectedStreet, Status};
use crate::db::property_registry::street_addresses::get_street_addresses_geojson;

/// Register the property registry socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "propertyRegistry.streetAddresses",
        async |Data(street): Data<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(street_addresses(street).await)).ok();
        },
    );
}

/// Property registry units of the selected street as a GeoJSON FeatureCollection
async fn street_addresses(street: SelectedStreet) -> anyhow::Result<serde_json::Value> {
    let geojson = get_street_addresses_geojson(street.source, street.id).await?;
    serde_json::from_str(&geojson).context("Invalid street addresses GeoJSON")
}
