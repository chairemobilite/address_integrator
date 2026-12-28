//! Add to OSM the combined addresses missing from it, as nodes: the user confirms them, they are sent in one
//! changeset (see `osm_changeset`), without those which are not on their doors (see `nodes_on_door`). The OSM addresses
//! table can be older than OSM: the area is read again first, not to add an address already added there since.

use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::types::address_validation::distance_meters;
use std::collections::{BTreeMap, HashMap, HashSet};

use super::address_tags::tag_housenumbers;
use super::interpolations_import::parse_interpolations;
use super::nodes_on_door::separate_nodes_on_door;
use super::osm_api::{addresses_as_overpass, fetch_map_in_bounds, interpolations_as_overpass};
use super::osm_authorization::get_access_token;
use super::osm_changeset::{get_api_url, upload_elements, Element, Node};
use super::streets_import::{overpass_client, Bounds};
use crate::cli::osm::addresses_import::{address_elements, element_records};

/// Comment of the changesets adding addresses
const COMMENT: &str = "#ChaireMobilite add missing addresses";
/// Sources of the addresses: the RQA, and the property registry for their points
const SOURCE: &str = "RQA;Rôle d'évaluation foncière";
/// Sources of the addresses, `addr:suburb` among their tags (see the districts in
/// backend/src/db/quebecMunicipalities/README.md)
const SOURCE_WITH_SUBURB: &str =
    "RQA;Rôle d'évaluation foncière;Données Québec (limites des anciennes municipalités)";
/// Sources of the addresses, `addr:borough` among their tags (see the arrondissements in
/// backend/src/db/quebecMunicipalities/README.md)
const SOURCE_WITH_BOROUGH: &str = "RQA;Rôle d'évaluation foncière;MRNF (découpages administratifs)";

/// Largest number of changes in a changeset (`changesets.maximum_elements` of
/// <https://api.openstreetmap.org/api/capabilities>)
const MAX_CHANGESET_ELEMENTS: usize = 10_000;

/// Distance, in metres, within which an OSM address with the same civic number and street is the same address: the one
/// of the comparison with the other sections of a street (`MAX_OTHER_SECTION_DISTANCE_M` in
/// matched_addresses/osm.rs), a missing address having none within it in the OSM addresses table
const SAME_ADDRESS_DISTANCE_M: f64 = 200.0;
/// Margin around the nodes to read the OSM addresses within `SAME_ADDRESS_DISTANCE_M` of them, in degrees: 200 m is
/// 0.0038 degree of longitude in the north of Quebec (62°)
const BOUNDS_MARGIN_DEGREES: f64 = 0.004;

/// Timeout of the OSM API requests, several times the duration of the download of a large map view
const OSM_API_TIMEOUT_SECONDS: u64 = 120;

/// Address to add in OSM as a node
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AddressNode {
    pub lon: f64,
    pub lat: f64,
    /// Its OSM tags, `addr:housenumber` and `addr:street` among them
    pub tags: BTreeMap<String, String>,
}

/// Result of `add_address_nodes`
#[derive(Debug, Serialize)]
pub struct AddedAddressNodes {
    /// Id of the changeset, `None` when there was nothing to send
    pub changeset_id: Option<i64>,
    /// Number of nodes sent
    pub added: usize,
    /// Addresses left out, one of their civic numbers being already in OSM, e.g. `12 Rue A`
    pub already_in_osm: Vec<String>,
    /// Addresses left out, not on their doors (see `separate_nodes_on_door`), e.g. `12 Rue A`
    pub not_on_door: Vec<String>,
}

/// Housenumbers and street of the nodes, e.g. `12 Rue A`
///
/// * `nodes` - Nodes with an `addr:housenumber` and an `addr:street`
fn labels(nodes: &[AddressNode]) -> Vec<String> {
    nodes
        .iter()
        .map(|node| {
            format!(
                "{} {}",
                node.tags["addr:housenumber"], node.tags["addr:street"]
            )
        })
        .collect()
}

/// Bounds of the nodes with the margin to read the OSM addresses around them (see `BOUNDS_MARGIN_DEGREES`)
///
/// * `nodes` - At least one node
pub fn bounds_around(nodes: &[AddressNode]) -> Bounds {
    bounds_with_margin(nodes, BOUNDS_MARGIN_DEGREES)
}

/// Bounds of the nodes with a margin on each side, in degrees
///
/// * `nodes` - At least one node
pub(super) fn bounds_with_margin(nodes: &[AddressNode], margin: f64) -> Bounds {
    let [west, south, east, north] = nodes.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |[west, south, east, north], node| {
            [
                west.min(node.lon),
                south.min(node.lat),
                east.max(node.lon),
                north.max(node.lat),
            ]
        },
    );
    [west - margin, south - margin, east + margin, north + margin]
}

/// Points (longitude, latitude) of the OSM addresses, by housenumber and lowercase street
type OsmPoints = HashMap<(String, String), Vec<(f64, f64)>>;

/// OSM addresses of an OSM API map response, without the nodes of the address interpolation lines, which are not on
/// the door of their address (see `store_addresses`)
fn osm_points(map: &Value) -> Result<OsmPoints> {
    let on_lines: HashSet<i64> = parse_interpolations(&interpolations_as_overpass(map))?
        .into_iter()
        .flat_map(|line| line.node_ids)
        .collect();
    let response = addresses_as_overpass(map);
    let elements = response["elements"].as_array().map(Vec::as_slice);
    let (addresses, _incomplete) = address_elements(elements.unwrap_or_default());
    let mut points = OsmPoints::new();
    for address in addresses
        .iter()
        .filter(|address| address.element_type != "node" || !on_lines.contains(&address.id))
    {
        let (records, _mismatch) = element_records(address, None);
        for record in records {
            if let (Some(housenumber), Some(street)) = (record.housenumber, record.street) {
                points
                    .entry((housenumber, street.to_lowercase()))
                    .or_default()
                    .push((address.lon, address.lat));
            }
        }
    }
    Ok(points)
}

/// Whether one of the civic numbers of the node is already in OSM near it (see `SAME_ADDRESS_DISTANCE_M`)
fn is_in_osm(node: &AddressNode, points: &OsmPoints) -> bool {
    tag_housenumbers(&node.tags)
        .into_iter()
        .filter_map(|(housenumber, street)| Some((housenumber?, street?.to_lowercase())))
        .filter_map(|address| points.get(&address))
        .flatten()
        .any(|&(lon, lat)| distance_meters(node.lat, node.lon, lat, lon) <= SAME_ADDRESS_DISTANCE_M)
}

/// Add the addresses to OSM as nodes, in one changeset, except those not on their doors (see `separate_nodes_on_door`)
/// or already in OSM. The OSM addresses table is not changed: the area is to download again (see
/// `replace_osm_in_bounds`). Nothing is added when the API refuses the changeset.
///
/// * `nodes` - Addresses to add
pub async fn add_address_nodes(nodes: Vec<AddressNode>) -> Result<AddedAddressNodes> {
    let Some(access_token) = get_access_token()? else {
        bail!("OSM edits are not authorized yet");
    };
    ensure!(!nodes.is_empty(), "No address to add");
    ensure!(
        nodes.len() <= MAX_CHANGESET_ELEMENTS,
        "Too many addresses for one changeset: {} (at most {MAX_CHANGESET_ELEMENTS})",
        nodes.len()
    );
    let has_tag = |node: &AddressNode, key: &str| {
        node.tags
            .get(key)
            .is_some_and(|value| !value.trim().is_empty())
    };
    ensure!(
        nodes
            .iter()
            .all(|node| has_tag(node, "addr:housenumber") && has_tag(node, "addr:street")),
        "An address has no civic number or street"
    );
    let (nodes, not_on_door) = separate_nodes_on_door(nodes).await?;
    let not_on_door = labels(&not_on_door);
    if nodes.is_empty() {
        return Ok(AddedAddressNodes {
            changeset_id: None,
            added: 0,
            already_in_osm: vec![],
            not_on_door,
        });
    }
    let client = overpass_client(OSM_API_TIMEOUT_SECONDS)?;
    let points = osm_points(&fetch_map_in_bounds(&client, bounds_around(&nodes)).await?)?;
    let (in_osm, to_add): (Vec<AddressNode>, Vec<AddressNode>) =
        nodes.into_iter().partition(|node| is_in_osm(node, &points));
    let already_in_osm = labels(&in_osm);
    let added = to_add.len();
    if added == 0 {
        return Ok(AddedAddressNodes {
            changeset_id: None,
            added,
            already_in_osm,
            not_on_door,
        });
    }
    let source = if to_add.iter().any(|node| has_tag(node, "addr:suburb")) {
        SOURCE_WITH_SUBURB
    } else if to_add.iter().any(|node| has_tag(node, "addr:borough")) {
        SOURCE_WITH_BOROUGH
    } else {
        SOURCE
    };
    let elements: Vec<Element> = to_add
        .into_iter()
        .enumerate()
        .map(|(index, node)| Element::Node(Node::to_add(index, (node.lon, node.lat), node.tags)))
        .collect();
    let changeset_tags = [("comment", COMMENT), ("source", source)];
    let changeset_id = upload_elements(
        &client,
        &get_api_url(),
        &access_token,
        &changeset_tags,
        &elements,
    )
    .await?;
    Ok(AddedAddressNodes {
        changeset_id: Some(changeset_id),
        added,
        already_in_osm,
        not_on_door,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn address(lon: f64, housenumber: &str, street: &str) -> AddressNode {
        AddressNode {
            lon,
            lat: 45.5,
            tags: BTreeMap::from([
                ("addr:housenumber".to_string(), housenumber.to_string()),
                ("addr:street".to_string(), street.to_string()),
            ]),
        }
    }

    #[test]
    fn test_is_in_osm() {
        let tags = |housenumber: &str| json!({"addr:housenumber": housenumber, "addr:street": "Rue du Quai"});
        // 12 and 14 on a node, 20 on a building, 30 and 40 at the ends of an interpolation line
        let map = json!({"elements": [
            {"type": "node", "id": 1, "lat": 45.5, "lon": -73.7, "tags": tags("12;14")},
            {"type": "node", "id": 2, "lat": 45.5, "lon": -73.7001},
            {"type": "node", "id": 3, "lat": 45.5, "lon": -73.6999},
            {"type": "way", "id": 10, "nodes": [2, 3], "tags": tags("20")},
            {"type": "node", "id": 4, "lat": 45.5, "lon": -73.7, "tags": tags("30")},
            {"type": "node", "id": 5, "lat": 45.5, "lon": -73.701, "tags": tags("40")},
            {"type": "way", "id": 11, "nodes": [4, 5], "tags": {"addr:interpolation": "even"}},
        ]});
        let points = osm_points(&map).unwrap();
        // A longitude degree is about 78 km at this latitude
        let cases = [
            ("same", address(-73.7, "12", "Rue du Quai"), true),
            (
                "street in another case",
                address(-73.7, "12", "Rue du quai"),
                true,
            ),
            (
                "one of its civic numbers",
                address(-73.7, "14;16", "Rue du Quai"),
                true,
            ),
            ("on a building", address(-73.7, "20", "Rue du Quai"), true),
            ("156 m away", address(-73.702, "12", "Rue du Quai"), true),
            ("234 m away", address(-73.703, "12", "Rue du Quai"), false),
            (
                "another civic number",
                address(-73.7, "16", "Rue du Quai"),
                false,
            ),
            ("another street", address(-73.7, "12", "Rue du Parc"), false),
            (
                "on an interpolation line",
                address(-73.7, "30", "Rue du Quai"),
                false,
            ),
        ];
        for (label, node, expected) in cases {
            assert_eq!(is_in_osm(&node, &points), expected, "{label}");
        }
    }

    #[test]
    fn test_bounds_around() {
        let nodes = [address(-73.7, "1", "Rue A"), address(-73.6, "2", "Rue A")];
        let expected = [-73.704, 45.496, -73.596, 45.504];
        for (bound, expected) in bounds_around(&nodes).into_iter().zip(expected) {
            assert!((bound - expected).abs() < 1e-9, "{bound} {expected}");
        }
    }
}
