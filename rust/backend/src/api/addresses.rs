use serde::Deserialize;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::{MapView, Status};
use crate::db::combined::address_decisions::{
    delete_pr_address_decision, ignore_pr_address, PrAddressKey,
};
use crate::db::combined::doubtful_addresses::{get_doubtful_addresses, get_related_addresses};
use crate::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress,
};
use crate::db::combined::matched_addresses::get_matched_addresses_geojson;

/// Property registry unit of a municipality, on its property registry street name
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrUnit {
    municipality_code: i32,
    id_provinc: String,
    street_name: String,
}

/// Minimum zoom of the matched addresses, same as `MIN_MATCHED_ADDRESSES_ZOOM` in the frontend
const MIN_MATCHED_ADDRESSES_ZOOM: f64 = 12.0;

/// Property registry address ignored by hand, with an optional reason
#[derive(Deserialize)]
struct IgnoredAddress {
    #[serde(flatten)]
    address: PrAddressKey,
    reason: Option<String>,
}

/// Register the address validation socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "addresses.doubtful",
        async |Data(municipality_code): Data<i32>, ack: AckSender| {
            ack.send(&Status::from(
                get_doubtful_addresses(municipality_code).await,
            ))
            .ok();
        },
    );
    socket.on(
        "addresses.related",
        async |Data(unit): Data<PrUnit>, ack: AckSender| {
            let related =
                get_related_addresses(unit.municipality_code, &unit.id_provinc, &unit.street_name)
                    .await;
            ack.send(&Status::from(related)).ok();
        },
    );
    socket.on(
        "addresses.matchedAttributes",
        async |Data(address): Data<MatchedAddress>, ack: AckSender| {
            ack.send(&Status::from(
                get_matched_address_attributes(&address).await,
            ))
            .ok();
        },
    );
    socket.on(
        "addresses.ignore",
        async |Data(ignored): Data<IgnoredAddress>, ack: AckSender| {
            let result = ignore_pr_address(&ignored.address, ignored.reason.as_deref()).await;
            ack.send(&Status::from(result)).ok();
        },
    );
    socket.on(
        "addresses.unignore",
        async |Data(address): Data<PrAddressKey>, ack: AckSender| {
            ack.send(&Status::from(delete_pr_address_decision(&address).await))
                .ok();
        },
    );
    socket.on(
        "addresses.matched",
        async |Data(view): Data<MapView>, ack: AckSender| {
            let matched = if view.zoom < MIN_MATCHED_ADDRESSES_ZOOM {
                Err(anyhow::anyhow!("Zoom below {MIN_MATCHED_ADDRESSES_ZOOM}"))
            } else {
                get_matched_addresses_geojson(view.bounds).await
            };
            ack.send(&Status::from(matched)).ok();
        },
    );
}
