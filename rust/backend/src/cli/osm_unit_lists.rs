use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write;

use crate::db::combined::matched_addresses::get_municipality_addresses_geojson;
use crate::db::openstreetmap::streets_import::overpass_client;

/// Main OSM API URL
const OSM_API_URL: &str = "https://api.openstreetmap.org/api/0.6";

/// Timeout, in seconds, of a call to the OSM API: chosen by us, a call for `MAX_ELEMENTS_PER_CALL` elements
/// answering in a few seconds
const OSM_API_TIMEOUT_SECONDS: u64 = 60;

/// Elements fetched by a call to the OSM API: chosen by us, for a URL of a few kilobytes, far below the 725
/// elements a call accepts (<https://wiki.openstreetmap.org/wiki/API_v0.6#Multi_fetch>)
const MAX_ELEMENTS_PER_CALL: usize = 200;

/// Value of an XML attribute, escaped
fn xml_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// osmChange document (<https://wiki.openstreetmap.org/wiki/OsmChange>) modifying OSM elements to add the address
/// without unit to their `addr:flats`, as its empty first element (`1;2` becomes `;1;2`), the element being
/// otherwise unchanged. An element is left out, with a message, when its `addr:flats` is missing or already has an
/// empty element: it changed in OSM since its import.
///
/// * `elements` - Current OSM elements, as the OSM API returns them in JSON
///
/// Returns the document and the messages of the elements left out
fn unit_lists_osm_change(elements: &[Value]) -> (String, Vec<String>) {
    let mut change = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <osmChange version=\"0.6\" generator=\"address_integrator\">\n  <modify>\n",
    );
    let mut left_out = Vec::new();
    for element in elements {
        let element_type = element["type"].as_str().unwrap_or_default();
        let osm_id = format!("{element_type}/{}", element["id"]);
        let flats = element["tags"]["addr:flats"].as_str().map(str::trim);
        let Some(flats) =
            flats.filter(|flats| flats.split(';').all(|part| !part.trim().is_empty()))
        else {
            left_out.push(format!("{osm_id}: addr:flats {flats:?}"));
            continue;
        };
        let position = match (element["lat"].as_f64(), element["lon"].as_f64()) {
            (Some(lat), Some(lon)) => format!(" lat=\"{lat}\" lon=\"{lon}\""),
            _ => String::new(),
        };
        // Infallible: writing to a `String`
        let _ = writeln!(
            change,
            "    <{element_type} id=\"{}\" version=\"{}\"{position}>",
            element["id"], element["version"]
        );
        for node in element["nodes"].as_array().into_iter().flatten() {
            let _ = writeln!(change, "      <nd ref=\"{node}\"/>");
        }
        for member in element["members"].as_array().into_iter().flatten() {
            let _ = writeln!(
                change,
                "      <member type=\"{}\" ref=\"{}\" role=\"{}\"/>",
                member["type"].as_str().unwrap_or_default(),
                member["ref"],
                xml_attribute(member["role"].as_str().unwrap_or_default())
            );
        }
        for (key, value) in element["tags"].as_object().into_iter().flatten() {
            let value = match key.as_str() {
                "addr:flats" => format!(";{flats}"),
                _ => value.as_str().unwrap_or_default().to_string(),
            };
            let _ = writeln!(
                change,
                "      <tag k=\"{}\" v=\"{}\"/>",
                xml_attribute(key),
                xml_attribute(&value)
            );
        }
        let _ = writeln!(change, "    </{element_type}>");
    }
    change.push_str("  </modify>\n</osmChange>\n");
    (change, left_out)
}

/// Current OSM elements of a type, from the main OSM API
///
/// * `element_type` - `node`, `way` or `relation`
/// * `ids` - Ids of the elements
async fn fetch_elements(client: &Client, element_type: &str, ids: &[String]) -> Result<Vec<Value>> {
    let mut elements = Vec::new();
    for ids in ids.chunks(MAX_ELEMENTS_PER_CALL) {
        let url = format!(
            "{OSM_API_URL}/{element_type}s.json?{element_type}s={}",
            ids.join(",")
        );
        let response = client
            .get(&url)
            .send()
            .await
            .context("Failed to send request to the OSM API")?
            .error_for_status()
            .context("OSM API request failed")?;
        let mut fetched: Value = response
            .json()
            .await
            .context("Failed to parse the OSM API response as JSON")?;
        if let Some(found) = fetched["elements"].as_array_mut() {
            elements.append(found);
        }
    }
    Ok(elements)
}

/// Print, as an osmChange document on stdout, the OSM addresses of a municipality whose `addr:flats` lacks the
/// address without unit, with it added (see `unit_lists_osm_change`): combined addresses with units whose address
/// without unit is an address too (the RQA has it), while no OSM address of their civic number on their street is
/// without unit. The elements are fetched from the main OSM API, an osmChange needing their current version and
/// all their tags. Nothing is sent to OSM: the document is to open, check and upload in an editor (JOSM). The
/// elements left out are listed on stderr.
///
/// * `municipality_code` - Municipality of the combined addresses
pub async fn run_osm_unit_lists_change(municipality_code: i32) -> Result<()> {
    let addresses = get_municipality_addresses_geojson(municipality_code).await?;
    // Ids of the OSM elements by type, each one once: an OSM element is the address of each property registry
    // unit combined on it
    let mut ids_by_type: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for feature in addresses["features"].as_array().into_iter().flatten() {
        let properties = &feature["properties"];
        if properties["osm_unites_avec_sans_unite"].is_null() {
            continue;
        }
        let Some((element_type, id)) = properties["osm_id"]
            .as_str()
            .and_then(|id| id.split_once('/'))
        else {
            continue;
        };
        let ids = ids_by_type.entry(element_type.to_string()).or_default();
        if !ids.iter().any(|other| other == id) {
            ids.push(id.to_string());
        }
    }
    let client = overpass_client(OSM_API_TIMEOUT_SECONDS)?;
    let mut elements = Vec::new();
    for (element_type, ids) in &ids_by_type {
        elements.extend(fetch_elements(&client, element_type, ids).await?);
    }
    let (change, left_out) = unit_lists_osm_change(&elements);
    for message in &left_out {
        eprintln!("Left out, changed in OSM since its import: {message}");
    }
    eprintln!(
        "{} OSM elements to modify, {} left out",
        elements.len() - left_out.len(),
        left_out.len()
    );
    print!("{change}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_unit_lists_osm_change() {
        let node = |unit: Option<&str>| {
            let mut tags = json!({ "addr:housenumber": "7", "name": "A & \"B\"" });
            if let Some(unit) = unit {
                tags["addr:flats"] = json!(unit);
            }
            json!({ "type": "node", "id": 1, "version": 3, "lat": 47.5, "lon": -61.5, "tags": tags })
        };
        let modified = |element: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <osmChange version=\"0.6\" generator=\"address_integrator\">\n  <modify>\n{element}  \
                 </modify>\n</osmChange>\n"
            )
        };
        let node_change = "    <node id=\"1\" version=\"3\" lat=\"47.5\" lon=\"-61.5\">\n      \
             <tag k=\"addr:flats\" v=\";1;2\"/>\n      <tag k=\"addr:housenumber\" v=\"7\"/>\n      \
             <tag k=\"name\" v=\"A &amp; &quot;B&quot;\"/>\n    </node>\n";
        let way_change = "    <way id=\"2\" version=\"1\">\n      <nd ref=\"10\"/>\n      <nd ref=\"11\"/>\n      \
             <tag k=\"addr:flats\" v=\";A\"/>\n    </way>\n";
        let relation_change = "    <relation id=\"3\" version=\"2\">\n      \
             <member type=\"way\" ref=\"2\" role=\"outer\"/>\n      <tag k=\"addr:flats\" v=\";A\"/>\n    \
             </relation>\n";
        // (case, OSM element; expected element of the document, expected message)
        let cases: Vec<(&str, Value, &str, Option<&str>)> = vec![
            ("list of units", node(Some("1;2")), node_change, None),
            (
                "with an addr:unit, left as it is",
                json!({ "type": "way", "id": 2, "version": 1, "nodes": [10, 11],
                    "tags": { "addr:flats": "A", "addr:unit": "B" } }),
                "    <way id=\"2\" version=\"1\">\n      <nd ref=\"10\"/>\n      <nd ref=\"11\"/>\n      \
                 <tag k=\"addr:flats\" v=\";A\"/>\n      <tag k=\"addr:unit\" v=\"B\"/>\n    </way>\n",
                None,
            ),
            (
                "spaces around the list",
                node(Some(" 1;2 ")),
                node_change,
                None,
            ),
            (
                "way",
                json!({ "type": "way", "id": 2, "version": 1, "nodes": [10, 11], "tags": { "addr:flats": "A" } }),
                way_change,
                None,
            ),
            (
                "relation",
                json!({ "type": "relation", "id": 3, "version": 2,
                    "members": [{ "type": "way", "ref": 2, "role": "outer" }], "tags": { "addr:flats": "A" } }),
                relation_change,
                None,
            ),
            (
                "already with the address without unit",
                node(Some(";1;2")),
                "",
                Some("node/1: addr:flats Some(\";1;2\")"),
            ),
            (
                "empty element in the list",
                node(Some("1;;2")),
                "",
                Some("node/1: addr:flats Some(\"1;;2\")"),
            ),
            (
                "without units",
                node(None),
                "",
                Some("node/1: addr:flats None"),
            ),
        ];
        for (label, element, expected, message) in cases {
            let (change, left_out) = unit_lists_osm_change(&[element]);
            assert_eq!(change, modified(expected), "{label}");
            assert_eq!(left_out, message.into_iter().collect::<Vec<_>>(), "{label}");
        }
    }
}
