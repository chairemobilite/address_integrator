use anyhow::Context;
use serde::{Deserialize, Serialize};
use shared::types::parsed_street::ParsedStreet;
use socketioxide::extract::{AckSender, SocketRef};

use super::{NamedStreet, Payload, Status};
use crate::db::combined::completeness::refresh_completeness;
use crate::db::openstreetmap::addresses_replace::replace_osm_addresses;
use crate::db::openstreetmap::named_streets::get_osm_streets_by_key;
use crate::db::openstreetmap::queries::{get_osm_street_attributes_json, get_osm_streets_geojson};
use crate::db::openstreetmap::replace_osm::{replace_osm, replace_osm_in_bounds, ReplacedOsm};
use crate::db::openstreetmap::streets_import::Bounds;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::utils::street_names::parse_street;

/// Register the OpenStreetMap socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "osm.replace",
        async |Payload(codes): Payload<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(replace(&codes).await)).ok();
        },
    );
    socket.on(
        "osm.replaceAddresses",
        async |Payload(codes): Payload<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(replace_addresses(&codes).await))
                .ok();
        },
    );
    socket.on(
        "osm.replaceInBounds",
        async |Payload(area): Payload<OsmArea>, ack: AckSender| {
            ack.send(&Status::from(replace_in_bounds(area).await)).ok();
        },
    );
    socket.on(
        "osm.streets",
        async |Payload(codes): Payload<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(streets(&codes).await)).ok();
        },
    );
    socket.on(
        "osm.namedStreets",
        async |Payload(street): Payload<NamedStreet>, ack: AckSender| {
            let key = street_key(&street.name, street.municipality_code);
            ack.send(&Status::from(
                get_osm_streets_by_key(street.municipality_code, &key).await,
            ))
            .ok();
        },
    );
    socket.on(
        "osm.street",
        async |Payload(id): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(street(id).await)).ok();
        },
    );
}

/// OSM streets of the municipalities as a GeoJSON FeatureCollection
async fn streets(codes: &[i32]) -> anyhow::Result<serde_json::Value> {
    let geojson = get_osm_streets_geojson(codes).await?;
    serde_json::from_str(&geojson).context("Invalid OSM streets GeoJSON")
}

/// Parsed street name of an OSM name tag
#[derive(Serialize)]
struct TaggedStreet {
    /// OSM tag, e.g. `name:left`
    tag: &'static str,
    street: ParsedStreet,
}

/// OSM street attributes and its parsed name tags
#[derive(Serialize)]
struct OsmStreet {
    /// `[column, value]` pairs in the table column order
    attributes: Vec<(String, serde_json::Value)>,
    streets: Vec<TaggedStreet>,
}

/// Name tags of an OSM way parsed for display, with their column in the OSM streets table
const NAME_TAGS: [(&str, &str); 3] = [
    ("name", "name"),
    ("name:left", "name_left"),
    ("name:right", "name_right"),
];

/// OSM street with its `name`, `name:left` and `name:right` parsed, `None` when the id is unknown
async fn street(id: i32) -> anyhow::Result<Option<OsmStreet>> {
    let Some(json) = get_osm_street_attributes_json(id).await? else {
        return Ok(None);
    };
    let attributes: Vec<(String, serde_json::Value)> =
        serde_json::from_str(&json).context("Invalid OSM street JSON")?;
    let attribute = |column: &str| {
        attributes
            .iter()
            .find(|(key, _)| key == column)
            .map(|(_, value)| value)
    };
    let code = attribute("municipality_code")
        .and_then(|v| v.as_i64())
        .unwrap_or_default() as i32;
    let mut streets = Vec::new();
    for (tag, column) in NAME_TAGS {
        if let Some(name) = attribute(column).and_then(|v| v.as_str()) {
            streets.push(TaggedStreet {
                tag,
                street: parse_street(name, code)?,
            });
        }
    }
    Ok(Some(OsmStreet {
        attributes,
        streets,
    }))
}

/// Compute the completeness of the combined streets of the municipality again, in the background: it depends on
/// its OSM streets (see `completeness`), e.g. a combined street is no longer complete once its OSM street differs
/// from the RQRR. Not awaited: it can take more than a minute in a large municipality, too long for a download.
fn refresh_completeness_in_background(municipality_code: i32) {
    tokio::spawn(async move {
        if let Err(error) = refresh_completeness(municipality_code).await {
            tracing::error!("{error:#}");
        }
    });
}

/// Download the OSM streets, addresses and buildings of the municipalities and replace them, one
/// municipality at a time to limit the load on the Overpass server; the completeness of their combined streets
/// follows (see `refresh_completeness_in_background`)
async fn replace(codes: &[i32]) -> anyhow::Result<Vec<ReplacedOsm>> {
    let mut replaced = Vec::with_capacity(codes.len());
    for &municipality_code in codes {
        replaced.push(replace_osm(municipality_code).await?);
        refresh_completeness_in_background(municipality_code);
    }
    Ok(replaced)
}

/// Download the OSM addresses of the municipalities from Overpass and replace them, without their streets and
/// buildings, one municipality at a time to limit the load on the Overpass server
async fn replace_addresses(codes: &[i32]) -> anyhow::Result<Vec<ReplacedOsm>> {
    let mut replaced = Vec::with_capacity(codes.len());
    for &municipality_code in codes {
        replaced.push(ReplacedOsm {
            municipality_code,
            streets: None,
            addresses: replace_osm_addresses(municipality_code).await?,
            buildings: None,
        });
    }
    Ok(replaced)
}

/// Download the OSM streets, addresses and buildings within the bounds and replace those of the municipalities
/// (see `replace_osm_in_bounds`); the completeness of their combined streets follows (see
/// `refresh_completeness_in_background`)
async fn replace_in_bounds(area: OsmArea) -> anyhow::Result<Vec<ReplacedOsm>> {
    let replaced = replace_osm_in_bounds(&area.municipality_codes, area.bounds).await?;
    for &municipality_code in &area.municipality_codes {
        refresh_completeness_in_background(municipality_code);
    }
    Ok(replaced)
}

/// Map bounds of the selected municipalities
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OsmArea {
    municipality_codes: Vec<i32>,
    bounds: Bounds,
}
