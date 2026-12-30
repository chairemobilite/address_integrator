use anyhow::Context;
use axum::extract::Query;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use shared::types::parsed_street::ParsedStreet;
use socketioxide::extract::{AckSender, SocketRef};

use super::{NamedStreet, Payload, Status};
use crate::db::combined::completeness::refresh_completeness;
use crate::db::combined::source_links::link_osm_sources;
use crate::db::openstreetmap::address_nodes::{
    add_address_nodes, bounds_around, AddedAddressNodes, AddressNode,
};
use crate::db::openstreetmap::address_tags::{add_missing_address_tags, MissingAddressTags};
use crate::db::openstreetmap::name_fixes::{
    get_name_fixes, get_path_name_fixes, save_name_fixes, NameFix, PathNameFix,
};
use crate::db::openstreetmap::named_streets::get_osm_streets_by_key;
use crate::db::openstreetmap::osm_authorization::{
    finish_authorization, get_access_token, start_authorization,
};
use crate::db::openstreetmap::queries::{get_osm_street_attributes_json, get_osm_streets_geojson};
use crate::db::openstreetmap::replace_osm::{
    replace_osm, replace_osm_addresses_and_interpolations, replace_osm_in_bounds, ReplacedOsm,
};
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
    socket.on(
        "osm.nameFixes",
        async |Payload(id): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(name_fixes(id).await)).ok();
        },
    );
    socket.on(
        "osm.saveNameFixes",
        async |Payload(saved): Payload<SavedNameFixes>, ack: AckSender| {
            ack.send(&Status::from(
                save_name_fixes(saved.id, &saved.street_ids, &saved.path_way_ids).await,
            ))
            .ok();
        },
    );
    socket.on("osm.authorizationUrl", async |ack: AckSender| {
        ack.send(&Status::from(pending_authorization_url())).ok();
    });
    socket.on(
        "osm.addMissingAddressTags",
        async |Payload(missing): Payload<Vec<MissingAddressTags>>, ack: AckSender| {
            ack.send(&Status::from(add_missing_address_tags(&missing).await))
                .ok();
        },
    );
    socket.on(
        "osm.addAddresses",
        async |Payload(missing): Payload<MissingAddresses>, ack: AckSender| {
            ack.send(&Status::from(add_addresses(missing).await)).ok();
        },
    );
}

/// OSM page where the user authorizes the edits, `None` once authorized
fn pending_authorization_url() -> anyhow::Result<Option<String>> {
    Ok(match get_access_token()? {
        Some(_) => None,
        None => Some(start_authorization()?),
    })
}

/// Corrections of `osm.nameFixes`
#[derive(Serialize)]
struct NameFixes {
    fixes: Vec<NameFix>,
    /// Corrections of the paths along these streets with their name (see `get_path_name_fixes`)
    path_fixes: Vec<PathNameFix>,
    /// OSM page where the user authorizes the edits, `None` once authorized
    authorization_url: Option<String>,
}

/// Corrections of the name of the OSM street (see `get_name_fixes`), with the page authorizing the edits until
/// the user accepts it
async fn name_fixes(id: i32) -> anyhow::Result<NameFixes> {
    let fixes = get_name_fixes(id).await?;
    let path_fixes = get_path_name_fixes(&fixes).await?;
    Ok(NameFixes {
        fixes,
        path_fixes,
        authorization_url: pending_authorization_url()?,
    })
}

/// Corrections of `osm.saveNameFixes`: the OSM street whose name is corrected, and the streets and the ways of
/// the paths confirmed among those of its corrections
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedNameFixes {
    id: i32,
    street_ids: Vec<i32>,
    path_way_ids: Vec<i64>,
}

/// Query of the redirect from OSM once the user accepted the authorization
#[derive(Deserialize)]
pub struct AuthorizationRedirect {
    code: String,
    state: String,
}

/// Page of `AUTHORIZED_PATH`, where OSM redirects the user: the authorization is ended (see
/// `finish_authorization`) and its result shown, the user then going back to the interface
pub async fn authorized(Query(redirect): Query<AuthorizationRedirect>) -> (StatusCode, String) {
    match finish_authorization(&redirect.code, &redirect.state).await {
        Ok(()) => (
            StatusCode::OK,
            "OSM edits authorized: you can close this tab. / Modifications OSM autorisées: vous pouvez \
             fermer cet onglet."
                .to_string(),
        ),
        Err(error) => {
            tracing::error!("{error:#}");
            (StatusCode::BAD_REQUEST, error.to_string())
        }
    }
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

/// Parsed name tags (see `NAME_TAGS`) of an OSM street, from its `[column, value]` attributes
fn parse_name_tags(
    attributes: &[(String, serde_json::Value)],
) -> anyhow::Result<Vec<TaggedStreet>> {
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
    Ok(streets)
}

/// OSM street with its `name`, `name:left` and `name:right` parsed, `None` when the id is unknown
async fn street(id: i32) -> anyhow::Result<Option<OsmStreet>> {
    let Some(json) = get_osm_street_attributes_json(id).await? else {
        return Ok(None);
    };
    let attributes: Vec<(String, serde_json::Value)> =
        serde_json::from_str(&json).context("Invalid OSM street JSON")?;
    let streets = parse_name_tags(&attributes)?;
    Ok(Some(OsmStreet {
        attributes,
        streets,
    }))
}

/// Link the OSM addresses and streets to the sections of the streets of the municipality again (see
/// `link_osm_sources`), then compute the completeness of its combined streets, in the background: both depend on
/// its OSM streets (see `completeness`), e.g. a combined street is no longer complete once its OSM street differs
/// from the RQRR. Not awaited: it can take more than a minute in a large municipality, too long for a download.
fn refresh_completeness_in_background(municipality_code: i32) {
    tokio::spawn(async move {
        if let Err(error) = link_osm_sources(municipality_code).await {
            tracing::error!("{error:#}");
        }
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

/// Download the OSM addresses and address interpolation lines of the municipalities from Overpass and replace
/// them, without their streets and buildings, one municipality at a time to limit the load on the Overpass server
async fn replace_addresses(codes: &[i32]) -> anyhow::Result<Vec<ReplacedOsm>> {
    let mut replaced = Vec::with_capacity(codes.len());
    for &municipality_code in codes {
        replaced.push(ReplacedOsm {
            municipality_code,
            streets: None,
            addresses: replace_osm_addresses_and_interpolations(municipality_code).await?,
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

/// Addresses of a municipality to add in OSM
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MissingAddresses {
    municipality_code: i32,
    nodes: Vec<AddressNode>,
}

/// Result of `osm.addAddresses`
#[derive(Serialize)]
struct AddedAddresses {
    #[serde(flatten)]
    added: AddedAddressNodes,
    /// Whether the OSM elements around the addresses were downloaded again: the addresses are otherwise in OSM, but
    /// not in the OSM addresses table
    is_downloaded: bool,
}

/// Add the addresses to OSM (see `add_address_nodes`), then download the OSM elements around them again, for the
/// address validation to find them in OSM. A failed download is not an error: the addresses are already in OSM.
async fn add_addresses(missing: MissingAddresses) -> anyhow::Result<AddedAddresses> {
    let bounds = bounds_around(&missing.nodes);
    let added = add_address_nodes(missing.nodes).await?;
    let area = OsmArea {
        municipality_codes: vec![missing.municipality_code],
        bounds,
    };
    let downloaded = replace_in_bounds(area).await;
    if let Err(error) = &downloaded {
        tracing::error!("{error:#}");
    }
    Ok(AddedAddresses {
        added,
        is_downloaded: downloaded.is_ok(),
    })
}

/// Map bounds of the selected municipalities
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OsmArea {
    municipality_codes: Vec<i32>,
    bounds: Bounds,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_parse_name_tags() {
        // (column of the street, its value, expected tag of the parsed name)
        let cases = [
            ("name", json!("Rue A"), Some("name")),
            ("name_left", json!("Rue A"), Some("name:left")),
            ("name_right", json!("Rue A"), Some("name:right")),
            ("name_right", json!(null), None),
            ("official_name", json!("Rue A"), None),
        ];
        for (column, value, expected) in cases {
            let streets = parse_name_tags(&[(column.to_string(), value)]).unwrap();
            let tag = streets.first().map(|street| street.tag);
            assert_eq!(tag, expected, "{column}");
        }
    }
}
