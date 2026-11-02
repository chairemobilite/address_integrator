use anyhow::Context;
use serde::{Deserialize, Serialize};
use shared::types::parsed_street::ParsedStreet;
use socketioxide::extract::{AckSender, Data, SocketRef};

use super::{NamedStreet, Status};
use crate::db::openstreetmap::named_streets::get_osm_streets_by_key;
use crate::db::openstreetmap::queries::{get_osm_street_attributes_json, get_osm_streets_geojson};
use crate::db::openstreetmap::streets_import::{
    replace_osm_streets, replace_osm_streets_in_bounds, Bounds,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::utils::street_names::parse_street;

/// Register the OpenStreetMap socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "osm.replaceStreets",
        async |Data(codes): Data<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(replace_streets(&codes).await)).ok();
        },
    );
    socket.on(
        "osm.replaceStreetsInBounds",
        async |Data(area): Data<StreetsArea>, ack: AckSender| {
            ack.send(&Status::from(
                replace_streets_in_bounds(&area.municipality_codes, area.bounds).await,
            ))
            .ok();
        },
    );
    socket.on(
        "osm.streets",
        async |Data(codes): Data<Vec<i32>>, ack: AckSender| {
            ack.send(&Status::from(streets(&codes).await)).ok();
        },
    );
    socket.on(
        "osm.namedStreets",
        async |Data(street): Data<NamedStreet>, ack: AckSender| {
            let key = street_key(&street.name, street.municipality_code);
            ack.send(&Status::from(
                get_osm_streets_by_key(street.municipality_code, &key).await,
            ))
            .ok();
        },
    );
    socket.on("osm.street", async |Data(id): Data<i32>, ack: AckSender| {
        ack.send(&Status::from(street(id).await)).ok();
    });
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

/// Map bounds of the selected municipalities
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreetsArea {
    municipality_codes: Vec<i32>,
    bounds: Bounds,
}

/// Download the OSM streets within the map bounds and replace them for the municipalities
async fn replace_streets_in_bounds(
    codes: &[i32],
    bounds: Bounds,
) -> anyhow::Result<Vec<ReplacedStreets>> {
    Ok(replace_osm_streets_in_bounds(codes, bounds)
        .await?
        .into_iter()
        .map(|(municipality_code, streets)| ReplacedStreets {
            municipality_code,
            streets,
        })
        .collect())
}
