//! Download the OSM streets of a small area from the main OSM API (`/api/0.6/map`), the one used by
//! the editors. It answers in a second when Overpass is overloaded, but only for areas up to 0.25
//! square degree and 50 000 nodes, and only for editing-like use, not for whole imports. An area
//! with too many nodes is split in four until each part is accepted.

use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;

use super::municipality_polygon::STREET_HIGHWAYS;
use super::streets_import::Bounds;

/// Main OSM API URL of the map call
const OSM_API_MAP_URL: &str = "https://api.openstreetmap.org/api/0.6/map.json";

/// Download the named streets within the bounds, as an Overpass `out geom` response so
/// `parse_streets` can read it
pub async fn fetch_streets_in_bounds(client: &Client, bounds: Bounds) -> Result<String> {
    let mut elements = Vec::new();
    fetch_map_elements(client, bounds, &mut elements).await?;
    let streets = streets_as_overpass(&json!({ "elements": elements }));
    tracing::info!(
        "OSM API response: {} named streets",
        streets["elements"].as_array().map_or(0, Vec::len)
    );
    Ok(streets.to_string())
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

/// Named street ways of an OSM API map response, each with the `geometry` of its nodes, in an
/// Overpass response. A way in several parts of a split area is kept once.
fn streets_as_overpass(map: &Value) -> Value {
    let elements = map["elements"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let nodes: HashMap<i64, Value> = elements
        .iter()
        .filter(|e| e["type"] == "node")
        .filter_map(|n| Some((n["id"].as_i64()?, json!({"lat": n["lat"], "lon": n["lon"]}))))
        .collect();
    let highways: Vec<&str> = STREET_HIGHWAYS.split('|').collect();
    let mut way_ids = HashSet::new();
    let ways: Vec<Value> = elements
        .iter()
        .filter(|e| {
            e["type"] == "way"
                && e["tags"]["name"].is_string()
                && e["tags"]["highway"]
                    .as_str()
                    .is_some_and(|h| highways.contains(&h))
                && way_ids.insert(e["id"].as_i64())
        })
        .map(|way| {
            let geometry: Vec<&Value> = way["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| nodes.get(&id.as_i64()?))
                .collect();
            json!({"type": "way", "id": way["id"], "tags": way["tags"], "geometry": geometry})
        })
        .collect();
    json!({ "elements": ways })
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
}
