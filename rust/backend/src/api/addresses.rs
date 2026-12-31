use serde::Deserialize;
use socketioxide::extract::{AckSender, SocketRef};

use super::{MapView, Payload, Status};
use crate::db::combined::address_decisions::{
    decide_address, delete_address_decision, move_pr_address, move_rqa_address,
    unaccept_osm_address, undo_address_action, undo_address_report, unforce_osm_address,
    AddressAction, DecidedAddress, PrAddressKey,
};
use crate::db::combined::doubtful_addresses::{get_doubtful_addresses, get_related_addresses};
use crate::db::combined::mamh_reports::get_mamh_reports_geojson;
use crate::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress,
};
use crate::db::combined::matched_addresses::{
    get_addresses_to_validate, get_matched_addresses_geojson, get_municipality_addresses_geojson,
    OpenAddress,
};
use crate::db::combined::pr_reports::get_pr_reports_geojson;
use crate::db::openstreetmap::queries::{
    get_osm_addresses_in_bounds_geojson, get_osm_interpolations_in_bounds_geojson,
};
use crate::db::property_registry::connection::is_reference;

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

/// Decision taken by hand on a source address, with an optional reason
#[derive(Deserialize)]
struct Decision {
    #[serde(flatten)]
    address: DecidedAddress,
    action: AddressAction,
    reason: Option<String>,
    /// OSM id of the accepted OSM address, with the `accept_osm_but_update_pr` and `force_osm` decisions
    accepted_osm_id: Option<String>,
    /// Id of the accepted RQA address, with the `accept_rqa` decision
    accepted_rqa_id: Option<String>,
}

/// Next address to validate of a municipality, after the open one (see `get_addresses_to_validate`)
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToValidateRequest {
    municipality_code: i32,
    open: Option<OpenAddress>,
}

/// Report of a source address to cancel (see `undo_address_report`)
#[derive(Deserialize)]
struct UndoneReport {
    #[serde(flatten)]
    address: DecidedAddress,
    /// `report` (to the RQA) or `report_mamh`
    report: AddressAction,
}

/// Point of a RQA address moved by hand on its door (see `move_rqa_address`)
#[derive(Deserialize)]
struct MovedAddress {
    identifiant_unique_adresse: String,
    /// Moved point, in WGS84 degrees
    lon: f64,
    lat: f64,
    /// Whether the address is also accepted without property registry address
    accept: bool,
}

/// Point of the unit of a property registry address moved by hand on its door (see `move_pr_address`)
#[derive(Deserialize)]
struct MovedPrAddress {
    #[serde(flatten)]
    address: PrAddressKey,
    /// `id_provinc` of the other units of its building with the same address, moved with it
    id_provinc_meme_batiment: Vec<String>,
    /// Moved point, in WGS84 degrees
    lon: f64,
    lat: f64,
}

/// Register the address validation socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "addresses.doubtful",
        async |Payload(municipality_code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(
                get_doubtful_addresses(municipality_code).await,
            ))
            .ok();
        },
    );
    socket.on(
        "addresses.related",
        async |Payload(unit): Payload<PrUnit>, ack: AckSender| {
            let related =
                get_related_addresses(unit.municipality_code, &unit.id_provinc, &unit.street_name)
                    .await;
            ack.send(&Status::from(related)).ok();
        },
    );
    socket.on(
        "addresses.matchedAttributes",
        async |Payload(address): Payload<MatchedAddress>, ack: AckSender| {
            ack.send(&Status::from(
                get_matched_address_attributes(&address).await,
            ))
            .ok();
        },
    );
    socket.on(
        "addresses.decide",
        async |Payload(decision): Payload<Decision>, ack: AckSender| {
            let result = decide_address(
                &decision.address,
                decision.action,
                decision.reason.as_deref(),
                decision.accepted_osm_id.as_deref(),
                decision.accepted_rqa_id.as_deref(),
            )
            .await;
            ack.send(&Status::from(result)).ok();
        },
    );
    socket.on(
        "addresses.move",
        async |Payload(moved): Payload<MovedAddress>, ack: AckSender| {
            let result = move_rqa_address(
                &moved.identifiant_unique_adresse,
                (moved.lon, moved.lat),
                moved.accept,
            )
            .await;
            ack.send(&Status::from(result)).ok();
        },
    );
    socket.on(
        "addresses.movePr",
        async |Payload(moved): Payload<MovedPrAddress>, ack: AckSender| {
            let result = move_pr_address(
                &moved.address,
                &moved.id_provinc_meme_batiment,
                (moved.lon, moved.lat),
                is_reference(),
            )
            .await;
            ack.send(&Status::from(result)).ok();
        },
    );
    socket.on(
        "addresses.prReportsGeojson",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_pr_reports_geojson(code).await))
                .ok();
        },
    );
    socket.on(
        "addresses.mamhReportsGeojson",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_mamh_reports_geojson(code).await))
                .ok();
        },
    );
    socket.on(
        "addresses.undoDecision",
        async |Payload(address): Payload<DecidedAddress>, ack: AckSender| {
            ack.send(&Status::from(delete_address_decision(&address).await))
                .ok();
        },
    );
    socket.on(
        "addresses.undoAction",
        async |Payload(address): Payload<DecidedAddress>, ack: AckSender| {
            ack.send(&Status::from(undo_address_action(&address).await))
                .ok();
        },
    );
    socket.on(
        "addresses.undoReport",
        async |Payload(undone): Payload<UndoneReport>, ack: AckSender| {
            let result = undo_address_report(&undone.address, undone.report).await;
            ack.send(&Status::from(result)).ok();
        },
    );
    socket.on(
        "addresses.unacceptOsm",
        async |Payload(address): Payload<DecidedAddress>, ack: AckSender| {
            ack.send(&Status::from(unaccept_osm_address(&address).await))
                .ok();
        },
    );
    socket.on(
        "addresses.unforceOsm",
        async |Payload(address): Payload<DecidedAddress>, ack: AckSender| {
            ack.send(&Status::from(unforce_osm_address(&address).await))
                .ok();
        },
    );
    socket.on(
        "addresses.matched",
        async |Payload(view): Payload<MapView>, ack: AckSender| {
            let matched = if view.zoom < MIN_MATCHED_ADDRESSES_ZOOM {
                Err(anyhow::anyhow!("Zoom below {MIN_MATCHED_ADDRESSES_ZOOM}"))
            } else {
                get_matched_addresses_geojson(view.bounds).await
            };
            ack.send(&Status::from(matched)).ok();
        },
    );
    socket.on(
        "addresses.matchedInMunicipality",
        async |Payload(municipality_code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(
                get_municipality_addresses_geojson(municipality_code).await,
            ))
            .ok();
        },
    );
    socket.on(
        "addresses.toValidate",
        async |Payload(request): Payload<ToValidateRequest>, ack: AckSender| {
            ack.send(&Status::from(
                get_addresses_to_validate(request.municipality_code, request.open.as_ref()).await,
            ))
            .ok();
        },
    );
    socket.on(
        "addresses.osmPoints",
        async |Payload(view): Payload<MapView>, ack: AckSender| {
            let points = if view.zoom < MIN_MATCHED_ADDRESSES_ZOOM {
                Err(anyhow::anyhow!("Zoom below {MIN_MATCHED_ADDRESSES_ZOOM}"))
            } else {
                get_osm_addresses_in_bounds_geojson(view.bounds).await
            };
            ack.send(&Status::from(points)).ok();
        },
    );
    socket.on(
        "addresses.osmInterpolations",
        async |Payload(view): Payload<MapView>, ack: AckSender| {
            let lines = if view.zoom < MIN_MATCHED_ADDRESSES_ZOOM {
                Err(anyhow::anyhow!("Zoom below {MIN_MATCHED_ADDRESSES_ZOOM}"))
            } else {
                get_osm_interpolations_in_bounds_geojson(view.bounds).await
            };
            ack.send(&Status::from(lines)).ok();
        },
    );
}
