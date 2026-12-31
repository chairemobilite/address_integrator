use anyhow::Context;
use serde::Deserialize;
use socketioxide::extract::{AckSender, SocketRef};

use super::{NamedStreet, Payload, SelectedStreet, Status};
use crate::db::cadastre::lots::Bounds;
use crate::db::combined::registry_alignment::decisions::{
    decide, undo_decision, DoorAddresses, DoorDecision,
};
use crate::db::combined::registry_alignment::details::address_details;
use crate::db::combined::registry_alignment::points::{save_points, RqaPointMove, UnitsPoint};
use crate::db::combined::registry_alignment::sector::{sector_at, sector_named};
use crate::db::combined::registry_alignment::tile::registry_tile;
use crate::db::combined::registry_alignment::to_process::{
    saved_addresses_to_process, sector_addresses_to_process,
};
use crate::db::combined::registry_alignment::warnings::{
    check_warning, sector_warnings, WarningKind, WarningSource,
};
use crate::db::property_registry::connection::is_reference;
use crate::db::property_registry::street_addresses::{
    get_named_street_addresses_geojson, get_street_addresses_geojson,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Area of a map tile
#[derive(Deserialize)]
struct TileArea {
    bounds: Bounds,
}

/// Units and RQA addresses whose details are wanted
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DetailedAddresses {
    unit_ids: Vec<String>,
    rqa_ids: Vec<String>,
    civics: Vec<String>,
}

/// Units and RQA addresses to save on their moved points
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MovedPoints {
    points: Vec<UnitsPoint>,
    rqa_points: Vec<RqaPointMove>,
}

/// Location in WGS84 degrees
#[derive(Deserialize)]
struct Location {
    lon: f64,
    lat: f64,
}

/// Name of a sector of a municipality
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SectorName {
    municipality_code: i32,
    name: String,
}

/// Warning marked as checked by hand, or as to check again
#[derive(Deserialize)]
struct CheckedWarning {
    kind: WarningKind,
    source: WarningSource,
    ids: Vec<String>,
    checked: bool,
}

/// Decision on the addresses of a door
#[derive(Deserialize)]
struct TakenDecision {
    #[serde(flatten)]
    door: DoorAddresses,
    decision: DoorDecision,
    text: Option<String>,
}

/// Decision on the addresses of a door to undo
#[derive(Deserialize)]
struct UndoneDecision {
    #[serde(flatten)]
    door: DoorAddresses,
    decision: DoorDecision,
}

/// Register the property registry socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "propertyRegistry.streetAddresses",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(street_addresses(street).await)).ok();
        },
    );
    socket.on(
        "propertyRegistry.namedStreetAddresses",
        async |Payload(street): Payload<NamedStreet>, ack: AckSender| {
            ack.send(&Status::from(named_street_addresses(street).await))
                .ok();
        },
    );
    socket.on(
        "propertyRegistry.tile",
        async |Payload(tile): Payload<TileArea>, ack: AckSender| {
            ack.send(&Status::from(registry_tile(tile.bounds).await))
                .ok();
        },
    );
    socket.on(
        "propertyRegistry.addressDetails",
        async |Payload(addresses): Payload<DetailedAddresses>, ack: AckSender| {
            let DetailedAddresses {
                unit_ids,
                rqa_ids,
                civics,
            } = addresses;
            ack.send(&Status::from(
                address_details(&unit_ids, &rqa_ids, &civics).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.savePoints",
        async |Payload(moved): Payload<MovedPoints>, ack: AckSender| {
            ack.send(&Status::from(
                save_points(&moved.points, &moved.rqa_points, is_reference()).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.sectorAt",
        async |Payload(location): Payload<Location>, ack: AckSender| {
            ack.send(&Status::from(sector_at(location.lon, location.lat).await))
                .ok();
        },
    );
    socket.on(
        "propertyRegistry.sector",
        async |Payload(sector): Payload<SectorName>, ack: AckSender| {
            ack.send(&Status::from(
                sector_named(sector.municipality_code, &sector.name).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.warnings",
        async |Payload(sector): Payload<SectorName>, ack: AckSender| {
            ack.send(&Status::from(
                sector_warnings(sector.municipality_code, &sector.name).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.addressesToProcess",
        async |Payload(sector): Payload<SectorName>, ack: AckSender| {
            ack.send(&Status::from(
                sector_addresses_to_process(sector.municipality_code, &sector.name).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.savedAddressesToProcess",
        async |Payload(sector): Payload<SectorName>, ack: AckSender| {
            ack.send(&Status::from(
                saved_addresses_to_process(sector.municipality_code, &sector.name).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.checkWarning",
        async |Payload(warning): Payload<CheckedWarning>, ack: AckSender| {
            let CheckedWarning {
                kind,
                source,
                ids,
                checked,
            } = warning;
            ack.send(&Status::from(
                check_warning(kind, source, &ids, checked, is_reference()).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.decide",
        async |Payload(taken): Payload<TakenDecision>, ack: AckSender| {
            let TakenDecision {
                door,
                decision,
                text,
            } = taken;
            ack.send(&Status::from(
                decide(&door, decision, text.as_deref(), is_reference()).await,
            ))
            .ok();
        },
    );
    socket.on(
        "propertyRegistry.undoDecision",
        async |Payload(undone): Payload<UndoneDecision>, ack: AckSender| {
            let UndoneDecision { door, decision } = undone;
            ack.send(&Status::from(
                undo_decision(&door, decision, is_reference()).await,
            ))
            .ok();
        },
    );
}

/// Property registry units of the selected street as a GeoJSON FeatureCollection
async fn street_addresses(street: SelectedStreet) -> anyhow::Result<serde_json::Value> {
    let geojson = get_street_addresses_geojson(street.source, street.id).await?;
    serde_json::from_str(&geojson).context("Invalid street addresses GeoJSON")
}

/// Property registry units of a street named in the property registry, as a GeoJSON FeatureCollection
async fn named_street_addresses(street: NamedStreet) -> anyhow::Result<serde_json::Value> {
    let key = street_key(&street.name, street.municipality_code);
    let geojson = get_named_street_addresses_geojson(street.municipality_code, &key).await?;
    serde_json::from_str(&geojson).context("Invalid street addresses GeoJSON")
}
