//! Check, before they are sent, that the nodes adding combined addresses to OSM are on their doors: the UI lists only
//! such nodes, but from the addresses it loaded, which can have changed since.

use anyhow::Result;
use serde_json::Value;
use shared::types::address_validation::distance_meters;
use std::collections::HashMap;

use super::address_nodes::{bounds_with_margin, AddressNode};
use super::address_tags::tag_housenumbers;
use crate::db::combined::matched_addresses::{get_matched_addresses_geojson, MAX_OSM_DISTANCE_M};

/// Margin around the nodes to match the addresses on their points again, in degrees: about 40 m from west to east and
/// 55 m from south to north. Chosen by us, for the other units of their buildings; a larger one is slower, all the
/// addresses in the bounds being matched.
const BOUNDS_MARGIN_DEGREES: f64 = 0.0005;

/// Combined address to add in OSM as a node
struct AddressToAdd {
    lon: f64,
    lat: f64,
    /// Whether its point is on its door: the one of a property registry unit on a single street, placed by hand
    on_door: bool,
}

/// Combined addresses to add in OSM as nodes, by housenumber and lowercase `addr:street`
type AddressesToAdd = HashMap<(String, String), Vec<AddressToAdd>>;

/// Addresses to add in OSM as nodes among the addresses of the map, with the same conditions as `osmNodesToAdd` in
/// the UI (osmNodesToAdd.ts) for the nodes sent to OSM; the tags, which the user confirms, are not checked
///
/// * `features` - Features of `get_matched_addresses_geojson`
fn addresses_to_add(features: &[Value]) -> AddressesToAdd {
    let mut addresses = AddressesToAdd::new();
    for feature in features {
        let properties = &feature["properties"];
        let is_to_add = properties["combinee"] == true
            && properties["osm"] == "absente"
            && properties["ajout_osm"] == "noeud";
        let coordinates = &feature["geometry"]["coordinates"];
        let (true, Some(civic), Some(street), Some(lon), Some(lat)) = (
            is_to_add,
            properties["numero"].as_i64(),
            properties["rue"].as_str(),
            coordinates[0].as_f64(),
            coordinates[1].as_f64(),
        ) else {
            continue;
        };
        let suffix = properties["suffixe"].as_str().unwrap_or_default();
        // The discriminator of the street is not in `addr:street`
        let street = street.split(" (").next().unwrap_or_default();
        let is_flagged = |flag: &str| properties[flag] == true;
        addresses
            .entry((format!("{civic}{suffix}"), street.to_lowercase()))
            .or_default()
            .push(AddressToAdd {
                lon,
                lat,
                on_door: !is_flagged("a_placer")
                    && !is_flagged("plusieurs_rues")
                    && !is_flagged("point_hors_role"),
            });
    }
    addresses
}

/// Whether each housenumber of the node is an address to add in OSM on its door, on the point of the node: the
/// addresses of a point on several nodes are at most `MAX_OSM_DISTANCE_M` from it (see `nodesOfPoint` in
/// osmNodesToAdd.ts). An address on several points there, those of its units, is on its door when all of them are.
fn is_on_door(node: &AddressNode, addresses: &AddressesToAdd) -> bool {
    tag_housenumbers(&node.tags)
        .into_iter()
        .all(|(housenumber, street)| {
            let (Some(housenumber), Some(street)) = (housenumber, street) else {
                return false;
            };
            let mut on_point = addresses
                .get(&(housenumber, street.to_lowercase()))
                .into_iter()
                .flatten()
                .filter(|address| {
                    distance_meters(node.lat, node.lon, address.lat, address.lon)
                        <= MAX_OSM_DISTANCE_M
                })
                .peekable();
            on_point.peek().is_some() && on_point.all(|address| address.on_door)
        })
}

/// Separate the nodes on the doors of their addresses, to add to OSM, from the others, to leave out: those whose point
/// is not the one of a property registry unit, or is the one of a unit on several streets or not placed by hand on its
/// door (`geog_changed_entrance_aligned`), and those no longer missing from OSM or no longer combined.
///
/// * `nodes` - At least one node
pub async fn separate_nodes_on_door(
    nodes: Vec<AddressNode>,
) -> Result<(Vec<AddressNode>, Vec<AddressNode>)> {
    let bounds = bounds_with_margin(&nodes, BOUNDS_MARGIN_DEGREES);
    let geojson = get_matched_addresses_geojson(bounds).await?;
    let features = geojson["features"].as_array().map(Vec::as_slice);
    let addresses = addresses_to_add(features.unwrap_or_default());
    Ok(nodes
        .into_iter()
        .partition(|node| is_on_door(node, &addresses)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    const POINT: (f64, f64) = (-73.7, 45.5);
    /// A metre of latitude, in degrees
    const METER: f64 = 1.0 / 111_195.0;

    /// Address 12 missing from OSM, to add as a node, on `POINT`, with these properties replaced
    fn feature(properties: Value) -> Value {
        let mut feature = json!({
            "properties": {
                "combinee": true, "osm": "absente", "ajout_osm": "noeud", "numero": 12, "suffixe": null,
                "rue": "Rue du Quai (Chomedey)", "a_placer": false, "plusieurs_rues": false,
                "point_hors_role": false,
            },
            "geometry": { "type": "Point", "coordinates": [POINT.0, POINT.1] },
        });
        for (key, value) in properties.as_object().unwrap() {
            feature["properties"][key] = value.clone();
        }
        feature
    }

    /// Node of the housenumbers of Rue du Quai, north of `POINT` by this distance in metres
    fn node(housenumber: &str, north: f64) -> AddressNode {
        AddressNode {
            lon: POINT.0,
            lat: POINT.1 + north * METER,
            tags: BTreeMap::from([
                ("addr:housenumber".to_string(), housenumber.to_string()),
                ("addr:street".to_string(), "Rue du Quai".to_string()),
            ]),
        }
    }

    #[test]
    fn test_is_on_door() {
        // (description, node, addresses of the map, whether it is on the door of its addresses)
        let cases = [
            ("on its door", node("12", 0.0), vec![json!({})], true),
            (
                "beside another node of its point",
                node("12", 1.0),
                vec![json!({})],
                true,
            ),
            ("unit moved since", node("12", 10.0), vec![json!({})], false),
            ("no such address", node("14", 0.0), vec![json!({})], false),
            (
                "another street",
                node("12", 0.0),
                vec![json!({ "rue": "Rue du Parc" })],
                false,
            ),
            (
                "street not in the combined streets",
                node("12", 0.0),
                vec![json!({ "rue": null })],
                false,
            ),
            (
                "point of the unit not on its door",
                node("12", 0.0),
                vec![json!({ "a_placer": true })],
                false,
            ),
            (
                "unit on several streets",
                node("12", 0.0),
                vec![json!({ "plusieurs_rues": true })],
                false,
            ),
            (
                "point which is not the one of a unit",
                node("12", 0.0),
                vec![json!({ "point_hors_role": true })],
                false,
            ),
            (
                "in OSM since",
                node("12", 0.0),
                vec![json!({ "osm": "presente" })],
                false,
            ),
            (
                "in a building with an entrance",
                node("12", 0.0),
                vec![json!({ "ajout_osm": "porte" })],
                false,
            ),
            (
                "no longer combined",
                node("12", 0.0),
                vec![json!({ "combinee": false })],
                false,
            ),
            (
                "units with the same address, one of them not on its door",
                node("12", 0.0),
                vec![json!({}), json!({ "a_placer": true })],
                false,
            ),
            (
                "civic numbers on the same door",
                node("12;12A", 0.0),
                vec![json!({}), json!({ "suffixe": "A" })],
                true,
            ),
            (
                "one of its civic numbers not on its door",
                node("12;12A", 0.0),
                vec![
                    json!({}),
                    json!({ "suffixe": "A", "point_hors_role": true }),
                ],
                false,
            ),
        ];
        for (description, node, properties, expected) in cases {
            let features: Vec<Value> = properties.into_iter().map(feature).collect();
            let addresses = addresses_to_add(&features);
            assert_eq!(is_on_door(&node, &addresses), expected, "{description}");
        }
    }
}
