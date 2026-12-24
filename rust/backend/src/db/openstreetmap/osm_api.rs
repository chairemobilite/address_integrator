//! Download the OSM elements of a small area from the main OSM API (`/api/0.6/map`), the one used by
//! the editors, and convert them to the Overpass responses of the streets, addresses, buildings and
//! places imports. It is real-time, while an Overpass server can be updated only daily, and answers in a
//! second when Overpass is overloaded, but only for areas up to 0.25 square degree and 50 000 nodes,
//! and only for editing-like use, not for whole imports. An area with too many nodes is split in
//! four until each part is accepted.

use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;

use super::buildings_import::ENTRANCE_TAGS;
use super::municipality_polygon::STREET_HIGHWAYS;
use super::places_import::PLACE_TAG_KEYS;
use super::streets_import::Bounds;

/// Main OSM API URL of the map call
const OSM_API_MAP_URL: &str = "https://api.openstreetmap.org/api/0.6/map.json";
/// Main OSM API URL of a relation, followed by `/{id}/full.json` for its members and their nodes
const OSM_API_RELATION_URL: &str = "https://api.openstreetmap.org/api/0.6/relation";

/// Download the elements within the bounds, as an OSM API map response with each element once (an
/// element crossing several parts of a split area is in each part)
pub async fn fetch_map_in_bounds(client: &Client, bounds: Bounds) -> Result<Value> {
    let mut elements = Vec::new();
    fetch_map_elements(client, bounds, &mut elements).await?;
    let mut seen = HashSet::new();
    elements.retain(|e| seen.insert((e["type"].to_string(), e["id"].as_i64())));
    tracing::info!("OSM API response: {} elements", elements.len());
    Ok(json!({ "elements": elements }))
}

/// Append the elements of the OSM API map call within the bounds, split in four quarters while the
/// API refuses them for too many nodes
fn fetch_map_elements<'a>(
    client: &'a Client,
    bounds: Bounds,
    elements: &'a mut Vec<Value>,
) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
    Box::pin(async move {
        let [west, south, east, north] = bounds;
        let url = format!("{OSM_API_MAP_URL}?bbox={west},{south},{east},{north}");
        tracing::info!("OSM API request: {url}");
        let response = client
            .get(&url)
            .send()
            .await
            .context("Failed to send request to the OSM API")?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            if status == reqwest::StatusCode::BAD_REQUEST && body.contains("too many nodes") {
                let (middle_lon, middle_lat) = ((west + east) / 2.0, (south + north) / 2.0);
                for quarter in [
                    [west, south, middle_lon, middle_lat],
                    [middle_lon, south, east, middle_lat],
                    [west, middle_lat, middle_lon, north],
                    [middle_lon, middle_lat, east, north],
                ] {
                    fetch_map_elements(client, quarter, elements).await?;
                }
                return Ok(());
            }
            return Err(anyhow::anyhow!("OSM API request failed ({status}): {body}"));
        }
        let mut map: Value = response
            .json()
            .await
            .context("Failed to parse the OSM API response as JSON")?;
        if let Some(found) = map["elements"].as_array_mut() {
            elements.append(found);
        }
        Ok(())
    })
}

/// Elements of an OSM API map response
fn map_elements(map: &Value) -> &[Value] {
    map["elements"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// `{lat, lon}` of the nodes of an OSM API map response, by id
fn node_points(elements: &[Value]) -> HashMap<i64, Value> {
    elements
        .iter()
        .filter(|e| e["type"] == "node")
        .filter_map(|n| Some((n["id"].as_i64()?, json!({"lat": n["lat"], "lon": n["lon"]}))))
        .collect()
}

/// `{lat, lon}` of the nodes of a way found in the response, in the order of the way
fn way_geometry<'a>(way: &Value, nodes: &'a HashMap<i64, Value>) -> Vec<&'a Value> {
    way["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| nodes.get(&id.as_i64()?))
        .collect()
}

/// Named street ways of an OSM API map response, each with the `geometry` of its nodes, in an
/// Overpass `out geom` response so `parse_streets` can read it
pub fn streets_as_overpass(map: &Value) -> Value {
    let elements = map_elements(map);
    let nodes = node_points(elements);
    let highways: Vec<&str> = STREET_HIGHWAYS.split('|').collect();
    let ways: Vec<Value> = elements
        .iter()
        .filter(|e| {
            e["type"] == "way"
                && e["tags"]["name"].is_string()
                && e["tags"]["highway"]
                    .as_str()
                    .is_some_and(|h| highways.contains(&h))
        })
        .map(|way| {
            json!({"type": "way", "id": way["id"], "tags": way["tags"], "geometry": way_geometry(way, &nodes)})
        })
        .collect();
    json!({ "elements": ways })
}

/// Elements with an `addr:housenumber` of an OSM API map response, in an Overpass `out center`
/// response so `address_elements` can read it. As Overpass computes it, the center of a way or
/// relation is the center of the bounding box of its nodes, here those in the response (the member
/// nodes and the nodes of the member ways of a relation); without any, it has no center.
pub fn addresses_as_overpass(map: &Value) -> Value {
    let elements = map_elements(map);
    let nodes = node_points(elements);
    let ways: HashMap<i64, &Value> = elements
        .iter()
        .filter(|e| e["type"] == "way")
        .filter_map(|w| Some((w["id"].as_i64()?, w)))
        .collect();
    let addresses: Vec<Value> = elements
        .iter()
        .filter(|e| e["tags"]["addr:housenumber"].is_string())
        .map(|element| {
            let points: Vec<&Value> = match element["type"].as_str() {
                Some("way") => way_geometry(element, &nodes),
                Some("relation") => element["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|member| {
                        let id = member["ref"].as_i64().unwrap_or_default();
                        match member["type"].as_str() {
                            Some("node") => nodes.get(&id).into_iter().collect(),
                            Some("way") => ways
                                .get(&id)
                                .map(|way| way_geometry(way, &nodes))
                                .unwrap_or_default(),
                            _ => Vec::new(),
                        }
                    })
                    .collect(),
                _ => return element.clone(),
            };
            let mut with_center = element.clone();
            if let Some(center) = bounding_box_center(&points) {
                with_center["center"] = center;
            }
            with_center
        })
        .collect();
    json!({ "elements": addresses })
}

/// Address interpolation ways of an OSM API map response with their `nodes` and `geometry`, then the nodes
/// having a housenumber, in the Overpass response of `build_interpolations_query_by_polygons` so
/// `parse_interpolations` can read it
pub fn interpolations_as_overpass(map: &Value) -> Value {
    let elements = map_elements(map);
    let nodes = node_points(elements);
    let ways = elements
        .iter()
        .filter(|e| e["type"] == "way" && e["tags"]["addr:interpolation"].is_string())
        .map(|way| {
            json!({"type": "way", "id": way["id"], "nodes": way["nodes"], "tags": way["tags"],
                   "geometry": way_geometry(way, &nodes)})
        });
    let numbered_nodes = elements
        .iter()
        .filter(|e| e["type"] == "node" && e["tags"]["addr:housenumber"].is_string())
        .map(|node| json!({"type": "node", "id": node["id"], "tags": node["tags"]}));
    json!({ "elements": ways.chain(numbered_nodes).collect::<Vec<_>>() })
}

/// `{lat, lon}` of the center of the bounding box of `{lat, lon}` points, `None` without points
fn bounding_box_center(points: &[&Value]) -> Option<Value> {
    let coordinates = |key: &str| -> Option<(f64, f64)> {
        let values = points.iter().filter_map(|p| p[key].as_f64());
        let min = values.clone().reduce(f64::min)?;
        Some((min, values.reduce(f64::max)?))
    };
    let ((south, north), (west, east)) = (coordinates("lat")?, coordinates("lon")?);
    Some(json!({"lat": (south + north) / 2.0, "lon": (west + east) / 2.0}))
}

/// Building ways of an OSM API map response with their `nodes` and `geometry`, then the ids of the
/// entrance nodes, in the Overpass response of `build_buildings_query_by_polygons` so
/// `parse_buildings` can read it
pub fn buildings_as_overpass(map: &Value) -> Value {
    let elements = map_elements(map);
    let nodes = node_points(elements);
    let buildings = elements
        .iter()
        .filter(|e| e["type"] == "way" && e["tags"]["building"].is_string())
        .map(|way| {
            json!({"type": "way", "id": way["id"], "nodes": way["nodes"], "tags": way["tags"],
                   "geometry": way_geometry(way, &nodes)})
        });
    let entrances = elements
        .iter()
        .filter(|e| {
            e["type"] == "node" && ENTRANCE_TAGS.iter().any(|tag| e["tags"][tag].is_string())
        })
        .map(|node| json!({"type": "node", "id": node["id"]}));
    json!({ "elements": buildings.chain(entrances).collect::<Vec<_>>() })
}

/// Whether an element of an OSM API response is a named place (see `PLACE_TAG_KEYS`)
fn is_named_place(element: &Value) -> bool {
    element["tags"]["name"].is_string()
        && PLACE_TAG_KEYS
            .iter()
            .any(|key| element["tags"][key].is_string())
}

/// Download the named place relations of an OSM API map response with all their members: the map
/// call only has the member ways within its bounds, e.g. a part of the shore of a lake
pub async fn fetch_place_relations(client: &Client, map: &Value) -> Result<Vec<Value>> {
    let mut elements = Vec::new();
    for relation in map_elements(map)
        .iter()
        .filter(|e| e["type"] == "relation" && is_named_place(e))
    {
        let url = format!("{OSM_API_RELATION_URL}/{}/full.json", relation["id"]);
        tracing::info!("OSM API request: {url}");
        let response = client
            .get(&url)
            .send()
            .await
            .context("Failed to send request to the OSM API")?
            .error_for_status()
            .context("OSM API relation request failed")?;
        let mut full: Value = response
            .json()
            .await
            .context("Failed to parse the OSM API response as JSON")?;
        if let Some(found) = full["elements"].as_array_mut() {
            elements.append(found);
        }
    }
    Ok(elements)
}

/// Named places of an OSM API map response and of the full relations of `fetch_place_relations`, in
/// an Overpass `out geom` response so `parse_places` can read it: nodes with their position, ways with
/// their `geometry`, relations with the `geometry` of their member ways
pub fn places_as_overpass(map: &Value, relations: &[Value]) -> Value {
    let elements: Vec<&Value> = map_elements(map).iter().chain(relations).collect();
    let mut nodes = node_points(map_elements(map));
    nodes.extend(node_points(relations));
    let ways: HashMap<i64, &Value> = elements
        .iter()
        .filter(|e| e["type"] == "way")
        .filter_map(|w| Some((w["id"].as_i64()?, *w)))
        .collect();
    let mut seen = HashSet::new();
    let places: Vec<Value> = elements
        .iter()
        .filter(|e| is_named_place(e) && seen.insert((e["type"].to_string(), e["id"].as_i64())))
        .map(|element| match element["type"].as_str() {
            Some("way") => json!({"type": "way", "id": element["id"], "tags": element["tags"],
                                  "geometry": way_geometry(element, &nodes)}),
            Some("relation") => {
                let members: Vec<Value> = element["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|member| member["type"] == "way")
                    .filter_map(|member| ways.get(&member["ref"].as_i64()?))
                    .map(|way| json!({"type": "way", "geometry": way_geometry(way, &nodes)}))
                    .collect();
                json!({"type": "relation", "id": element["id"], "tags": element["tags"],
                       "members": members})
            }
            _ => (*element).clone(),
        })
        .collect();
    json!({ "elements": places })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_streets_as_overpass() {
        let map = json!({"elements": [
            {"type": "node", "id": 1, "lat": 47.0, "lon": -61.0},
            {"type": "node", "id": 2, "lat": 47.1, "lon": -61.1},
            {"type": "way", "id": 10, "nodes": [1, 2], "tags": {"highway": "primary", "name": "Chemin Principal"}},
            {"type": "way", "id": 11, "nodes": [1, 2], "tags": {"highway": "footway", "name": "Sentier"}},
            {"type": "way", "id": 12, "nodes": [1, 2], "tags": {"highway": "residential"}},
        ]});
        assert_eq!(
            streets_as_overpass(&map),
            json!({"elements": [{
                "type": "way",
                "id": 10,
                "tags": {"highway": "primary", "name": "Chemin Principal"},
                "geometry": [{"lat": 47.0, "lon": -61.0}, {"lat": 47.1, "lon": -61.1}],
            }]})
        );
    }

    #[test]
    fn test_addresses_as_overpass() {
        let map = json!({"elements": [
            {"type": "node", "id": 1, "lat": 47.0, "lon": -61.0},
            {"type": "node", "id": 2, "lat": 47.5, "lon": -61.5},
            {"type": "node", "id": 3, "lat": 47.0, "lon": -61.0, "tags": {"addr:housenumber": "3"}},
            {"type": "way", "id": 10, "nodes": [1, 2], "tags": {"addr:housenumber": "10"}},
            {"type": "way", "id": 11, "nodes": [1, 2], "tags": {"building": "yes"}},
            {"type": "relation", "id": 20, "members": [{"type": "way", "ref": 11}, {"type": "node", "ref": 9}],
             "tags": {"addr:housenumber": "20"}},
            {"type": "relation", "id": 21, "members": [{"type": "way", "ref": 99}], "tags": {"addr:housenumber": "21"}},
        ]});
        let center = json!({"lat": 47.25, "lon": -61.25});
        let cases = [
            // A node is kept as it is
            (3, Some(Value::Null)),
            // Center of the bounding box of the nodes of the way
            (10, Some(center.clone())),
            // Center of its member ways, the member nodes missing from the response ignored
            (20, Some(center)),
            // No member in the response: no center
            (21, Some(Value::Null)),
            // Without address
            (11, None),
        ];
        let addresses = addresses_as_overpass(&map);
        for (id, center) in cases {
            let found = addresses["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id)
                .map(|e| e["center"].clone());
            assert_eq!(found, center, "element {id}");
        }
    }

    #[test]
    fn test_interpolations_as_overpass() {
        let map = json!({"elements": [
            {"type": "node", "id": 1, "lat": 47.0, "lon": -61.0, "tags": {"addr:housenumber": "1"}},
            {"type": "node", "id": 2, "lat": 47.1, "lon": -61.1, "tags": {"addr:housenumber": "9"}},
            {"type": "way", "id": 10, "nodes": [1, 2], "tags": {"addr:interpolation": "odd"}},
            {"type": "way", "id": 11, "nodes": [1, 2], "tags": {"highway": "residential"}},
        ]});
        assert_eq!(
            interpolations_as_overpass(&map),
            json!({"elements": [
                {
                    "type": "way",
                    "id": 10,
                    "nodes": [1, 2],
                    "tags": {"addr:interpolation": "odd"},
                    "geometry": [{"lat": 47.0, "lon": -61.0}, {"lat": 47.1, "lon": -61.1}],
                },
                {"type": "node", "id": 1, "tags": {"addr:housenumber": "1"}},
                {"type": "node", "id": 2, "tags": {"addr:housenumber": "9"}},
            ]})
        );
    }

    #[test]
    fn test_buildings_as_overpass() {
        let map = json!({"elements": [
            {"type": "node", "id": 1, "lat": 47.0, "lon": -61.0, "tags": {"entrance": "main"}},
            {"type": "node", "id": 2, "lat": 47.1, "lon": -61.1},
            {"type": "node", "id": 3, "lat": 47.1, "lon": -61.0, "tags": {"routing:entrance": "yes"}},
            {"type": "node", "id": 4, "lat": 47.1, "lon": -61.0, "tags": {"shop": "convenience"}},
            {"type": "way", "id": 10, "nodes": [1, 2, 1], "tags": {"building": "house"}},
            {"type": "way", "id": 11, "nodes": [1, 2], "tags": {"highway": "service"}},
        ]});
        let point = |lat: f64, lon: f64| json!({"lat": lat, "lon": lon});
        assert_eq!(
            buildings_as_overpass(&map),
            json!({"elements": [
                {"type": "way", "id": 10, "nodes": [1, 2, 1], "tags": {"building": "house"},
                 "geometry": [point(47.0, -61.0), point(47.1, -61.1), point(47.0, -61.0)]},
                {"type": "node", "id": 1},
                {"type": "node", "id": 3},
            ]})
        );
    }

    #[test]
    fn test_places_as_overpass() {
        let map = json!({"elements": [
            {"type": "node", "id": 1, "lat": 47.0, "lon": -61.0},
            {"type": "node", "id": 2, "lat": 47.1, "lon": -61.1},
            {"type": "node", "id": 3, "lat": 47.1, "lon": -61.0,
             "tags": {"name": "Camp Devlin", "tourism": "camp_site"}},
            {"type": "way", "id": 10, "nodes": [1, 2, 3, 1],
             "tags": {"name": "Île Morton", "place": "islet"}},
            {"type": "way", "id": 11, "nodes": [1, 2], "tags": {"name": "Rue A", "highway": "service"}},
            {"type": "way", "id": 12, "nodes": [1, 2], "tags": {"natural": "water"}},
            // Its member way 20 is outside the bounds of the map call
            {"type": "relation", "id": 30, "members": [{"type": "way", "ref": 20}],
             "tags": {"name": "Lac à Jules", "natural": "water", "type": "multipolygon"}},
        ]});
        let relations = [
            json!({"type": "node", "id": 4, "lat": 47.2, "lon": -61.2}),
            json!({"type": "way", "id": 20, "nodes": [1, 4, 2, 1]}),
            json!({"type": "relation", "id": 30, "members": [{"type": "way", "ref": 20}],
                   "tags": {"name": "Lac à Jules", "natural": "water", "type": "multipolygon"}}),
        ];
        let point = |lat: f64, lon: f64| json!({"lat": lat, "lon": lon});
        assert_eq!(
            places_as_overpass(&map, &relations),
            json!({"elements": [
                {"type": "node", "id": 3, "lat": 47.1, "lon": -61.0,
                 "tags": {"name": "Camp Devlin", "tourism": "camp_site"}},
                {"type": "way", "id": 10, "tags": {"name": "Île Morton", "place": "islet"},
                 "geometry": [point(47.0, -61.0), point(47.1, -61.1), point(47.1, -61.0), point(47.0, -61.0)]},
                {"type": "relation", "id": 30,
                 "tags": {"name": "Lac à Jules", "natural": "water", "type": "multipolygon"},
                 "members": [{"type": "way", "geometry": [
                     point(47.0, -61.0), point(47.2, -61.2), point(47.1, -61.1), point(47.0, -61.0)
                 ]}]},
            ]})
        );
    }
}
