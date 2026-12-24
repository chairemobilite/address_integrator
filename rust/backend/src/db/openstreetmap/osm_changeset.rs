//! Change the tags of OSM elements (nodes, ways, relations) and add nodes through the main OSM API, the one used by
//! the editors: the elements are read with their version, then sent in one changeset (create, upload, close). The API refuses
//! the whole upload when an element changed since it was read (HTTP 409), so that no edit made meanwhile is
//! overwritten.

use anyhow::{bail, Context, Result};
use reqwest::{Client, RequestBuilder};
use serde::Deserialize;
use serde_json::Value;
use shared::config;
use std::collections::BTreeMap;

/// Name of this application in the changesets (`created_by`) and in the uploads (`generator`)
const EDITOR_NAME: &str = "address_integrator";

/// URL of the OSM API, the `OSM_API_URL` environment variable: the main one by default, or the one of the
/// development server (`https://master.apis.dev.openstreetmap.org`) to try the edits
pub fn get_api_url() -> String {
    config::get_env_value("OSM_API_URL", "https://api.openstreetmap.org")
}

/// OSM way as read from the API
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Way {
    pub id: i64,
    /// Version to send back with a change, which the API refuses when the way has a newer one
    pub version: i64,
    /// Ids of its nodes, in order
    pub nodes: Vec<i64>,
    #[serde(default)]
    pub tags: BTreeMap<String, String>,
}

/// OSM node as read from the API, or to add (see `Node::to_add`)
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Node {
    /// Negative for a node to add, the API then giving it its id
    pub id: i64,
    /// See `Way::version`
    pub version: i64,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub tags: BTreeMap<String, String>,
}

impl Node {
    /// Node to add in OSM
    ///
    /// * `index` - Index of the node among those of the changeset, for its id to be unique in it
    /// * `point` - (longitude, latitude)
    /// * `tags` - Its tags
    pub fn to_add(index: usize, (lon, lat): (f64, f64), tags: BTreeMap<String, String>) -> Self {
        Node {
            id: -(index as i64) - 1,
            version: 0,
            lat,
            lon,
            tags,
        }
    }
}

/// Member of an OSM relation
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Member {
    /// `node`, `way` or `relation`
    #[serde(rename = "type")]
    pub element_type: String,
    /// Id of the element
    #[serde(rename = "ref")]
    pub id: i64,
    pub role: String,
}

/// OSM relation as read from the API
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Relation {
    pub id: i64,
    /// See `Way::version`
    pub version: i64,
    /// Its members, in order
    #[serde(default)]
    pub members: Vec<Member>,
    #[serde(default)]
    pub tags: BTreeMap<String, String>,
}

/// OSM element as read from the API
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Element {
    Node(Node),
    Way(Way),
    Relation(Relation),
}

impl Element {
    /// Its type and id, e.g. `node/12`
    pub fn osm_id(&self) -> String {
        match self {
            Element::Node(node) => format!("node/{}", node.id),
            Element::Way(way) => format!("way/{}", way.id),
            Element::Relation(relation) => format!("relation/{}", relation.id),
        }
    }

    pub fn tags(&self) -> &BTreeMap<String, String> {
        match self {
            Element::Node(node) => &node.tags,
            Element::Way(way) => &way.tags,
            Element::Relation(relation) => &relation.tags,
        }
    }

    pub fn tags_mut(&mut self) -> &mut BTreeMap<String, String> {
        match self {
            Element::Node(node) => &mut node.tags,
            Element::Way(way) => &mut way.tags,
            Element::Relation(relation) => &mut relation.tags,
        }
    }
}

/// Elements read from the API (e.g. `/api/0.6/ways.json`)
#[derive(Deserialize)]
struct Elements<T> {
    elements: Vec<T>,
}

/// Deleted element of an answer of the API, which has neither point nor tags
#[derive(Deserialize)]
struct Visibility {
    #[serde(default = "is_visible_by_default")]
    visible: bool,
}

/// The API only gives `visible` for the deleted elements
fn is_visible_by_default() -> bool {
    true
}

/// Largest number of elements read in one request, chosen by us: their ids are in the URL, which the API limits to
/// about 8000 characters, an id having up to 11 digits
const MAX_READ_ELEMENTS: usize = 500;

/// Text of an XML attribute value
fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\n' => escaped.push_str("&#10;"),
            '\t' => escaped.push_str("&#9;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// `<tag>` elements of the tags
fn tags_xml<'a>(tags: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    tags.into_iter()
        .map(|(key, value)| {
            format!(
                r#"<tag k="{}" v="{}"/>"#,
                escape_xml(key),
                escape_xml(value)
            )
        })
        .collect()
}

/// Body of the changeset creation, with its tags and the name of this application as `created_by`
fn changeset_xml(tags: &[(&str, &str)]) -> String {
    format!(
        "<osm><changeset>{}</changeset></osm>",
        tags_xml(
            [("created_by", EDITOR_NAME)]
                .into_iter()
                .chain(tags.iter().copied())
        )
    )
}

/// XML of the element in the changeset, whole, as the API replaces it
fn element_xml(changeset_id: i64, element: &Element) -> String {
    let (name, id, version, point, content) = match element {
        Element::Node(node) => (
            "node",
            node.id,
            node.version,
            // The API keeps 7 decimals
            format!(r#" lat="{:.7}" lon="{:.7}""#, node.lat, node.lon),
            String::new(),
        ),
        Element::Way(way) => (
            "way",
            way.id,
            way.version,
            String::new(),
            way.nodes
                .iter()
                .map(|node| format!(r#"<nd ref="{node}"/>"#))
                .collect(),
        ),
        Element::Relation(relation) => (
            "relation",
            relation.id,
            relation.version,
            String::new(),
            relation
                .members
                .iter()
                .map(|member| {
                    format!(
                        r#"<member type="{}" ref="{}" role="{}"/>"#,
                        escape_xml(&member.element_type),
                        member.id,
                        escape_xml(&member.role)
                    )
                })
                .collect(),
        ),
    };
    let tags = tags_xml(
        element
            .tags()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    );
    format!(
        r#"<{name} id="{id}" version="{version}" changeset="{changeset_id}"{point}>{content}{tags}</{name}>"#
    )
}

/// Body of the upload adding the new nodes (see `Node::to_add`) and modifying the other elements in the changeset
/// (osmChange)
fn change_xml(changeset_id: i64, elements: &[Element]) -> String {
    let (added, modified): (Vec<&Element>, Vec<&Element>) = elements
        .iter()
        .partition(|element| matches!(element, Element::Node(node) if node.id < 0));
    let changes: String = [("create", added), ("modify", modified)]
        .into_iter()
        .filter(|(_, elements)| !elements.is_empty())
        .map(|(action, elements)| {
            let elements: String = elements
                .into_iter()
                .map(|element| element_xml(changeset_id, element))
                .collect();
            format!("<{action}>{elements}</{action}>")
        })
        .collect();
    format!(r#"<osmChange version="0.6" generator="{EDITOR_NAME}">{changes}</osmChange>"#)
}

/// Send the request and return the body of its response, an error with the body when the API refuses it
async fn send(request: RequestBuilder, action: &str) -> Result<String> {
    let response = request
        .send()
        .await
        .with_context(|| format!("OSM API: failed to {action}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("OSM API: failed to {action} ({status}): {body}");
    }
    Ok(body)
}

/// Ways with the ids as they are now in OSM; fails when one of them does not exist or is deleted
pub async fn fetch_ways(client: &Client, api_url: &str, ids: &[i64]) -> Result<Vec<Way>> {
    let ids: Vec<String> = ids.iter().map(i64::to_string).collect();
    let url = format!("{api_url}/api/0.6/ways.json?ways={}", ids.join(","));
    let body = send(client.get(&url), "read the ways").await?;
    let ways: Elements<Way> = serde_json::from_str(&body).context("OSM API: invalid ways")?;
    Ok(ways.elements)
}

/// Elements of a type as they are now in OSM, without the deleted ones; fails when one of them never existed
///
/// * `element_type` - `node`, `way` or `relation`
/// * `ids` - Ids of the elements
pub async fn fetch_elements(
    client: &Client,
    api_url: &str,
    element_type: &str,
    ids: &[i64],
) -> Result<Vec<Element>> {
    let mut elements = Vec::with_capacity(ids.len());
    for ids in ids.chunks(MAX_READ_ELEMENTS) {
        let ids: Vec<String> = ids.iter().map(i64::to_string).collect();
        let url = format!(
            "{api_url}/api/0.6/{element_type}s.json?{element_type}s={}",
            ids.join(",")
        );
        let body = send(client.get(&url), &format!("read the {element_type}s")).await?;
        let answer: Elements<Value> =
            serde_json::from_str(&body).context("OSM API: invalid elements")?;
        for element in answer.elements {
            let Visibility { visible } =
                Visibility::deserialize(&element).context("OSM API: invalid element")?;
            if visible {
                elements.push(serde_json::from_value(element).context("OSM API: invalid element")?);
            }
        }
    }
    Ok(elements)
}

/// Save the elements in one changeset with the tags, on behalf of the user of the access token. The changeset is
/// closed even when the API refuses the upload, e.g. for an element changed since it was read: nothing is
/// then saved.
/// Returns the id of the changeset.
pub async fn upload_elements(
    client: &Client,
    api_url: &str,
    access_token: &str,
    changeset_tags: &[(&str, &str)],
    elements: &[Element],
) -> Result<i64> {
    let xml = |request: RequestBuilder, body: String| {
        request
            .bearer_auth(access_token)
            .header("Content-Type", "text/xml")
            .body(body)
    };
    let created = send(
        xml(
            client.put(format!("{api_url}/api/0.6/changeset/create")),
            changeset_xml(changeset_tags),
        ),
        "create the changeset",
    )
    .await?;
    let changeset_id: i64 = created
        .trim()
        .parse()
        .with_context(|| format!("OSM API: invalid changeset id `{created}`"))?;
    let changeset_url = format!("{api_url}/api/0.6/changeset/{changeset_id}");
    let uploaded = send(
        xml(
            client.post(format!("{changeset_url}/upload")),
            change_xml(changeset_id, elements),
        ),
        "upload the elements",
    )
    .await;
    let closed = send(
        client
            .put(format!("{changeset_url}/close"))
            .bearer_auth(access_token),
        "close the changeset",
    )
    .await;
    uploaded?;
    closed?;
    Ok(changeset_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::{Path, State};
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::{get, post, put};
    use axum::Router;
    use std::sync::{Arc, Mutex};

    fn way() -> Way {
        Way {
            id: 12,
            version: 3,
            nodes: vec![1, 2],
            tags: BTreeMap::from([
                ("highway".to_string(), "residential".to_string()),
                (
                    "name".to_string(),
                    "Rue de l'Église & \"<Nord>\"".to_string(),
                ),
            ]),
        }
    }

    #[test]
    fn test_changeset_xml() {
        assert_eq!(
            changeset_xml(&[("comment", "#Tag fix"), ("source", "RQRR")]),
            r##"<osm><changeset><tag k="created_by" v="address_integrator"/><tag k="comment" v="#Tag fix"/><tag k="source" v="RQRR"/></changeset></osm>"##
        );
    }

    fn tags() -> BTreeMap<String, String> {
        BTreeMap::from([("addr:city".to_string(), "Fatima".to_string())])
    }

    fn node() -> Element {
        Element::Node(Node {
            id: 14,
            version: 2,
            lat: 47.5,
            lon: -61.1234567,
            tags: tags(),
        })
    }

    fn relation() -> Element {
        Element::Relation(Relation {
            id: 15,
            version: 4,
            members: vec![Member {
                element_type: "way".to_string(),
                id: 12,
                role: "outer".to_string(),
            }],
            tags: tags(),
        })
    }

    #[test]
    fn test_change_xml() {
        // (element, its XML)
        let cases = [
            (
                Element::Way(way()),
                concat!(
                    r#"<way id="12" version="3" changeset="45"><nd ref="1"/><nd ref="2"/>"#,
                    r#"<tag k="highway" v="residential"/>"#,
                    r#"<tag k="name" v="Rue de l'Église &amp; &quot;&lt;Nord&gt;&quot;"/></way>"#
                ),
            ),
            (
                node(),
                concat!(
                    r#"<node id="14" version="2" changeset="45" lat="47.5000000" lon="-61.1234567">"#,
                    r#"<tag k="addr:city" v="Fatima"/></node>"#
                ),
            ),
            (
                relation(),
                concat!(
                    r#"<relation id="15" version="4" changeset="45">"#,
                    r#"<member type="way" ref="12" role="outer"/>"#,
                    r#"<tag k="addr:city" v="Fatima"/></relation>"#
                ),
            ),
        ];
        for (element, expected) in &cases {
            assert_eq!(element_xml(45, element), *expected);
        }
        let elements = cases.clone().map(|(element, _)| element);
        assert_eq!(
            change_xml(45, &elements),
            format!(
                r#"<osmChange version="0.6" generator="address_integrator"><modify>{}</modify></osmChange>"#,
                cases.map(|(_, xml)| xml).concat()
            )
        );
    }

    #[test]
    fn test_change_xml_added_nodes() {
        let added = |index| Element::Node(Node::to_add(index, (-61.5, 47.5), tags()));
        let xml = |id: i64| {
            format!(
                r#"<node id="{id}" version="0" changeset="45" lat="47.5000000" lon="-61.5000000"><tag k="addr:city" v="Fatima"/></node>"#
            )
        };
        // (case, elements, expected changes)
        let cases = [
            (
                "added only",
                vec![added(0), added(1)],
                format!("<create>{}{}</create>", xml(-1), xml(-2)),
            ),
            (
                "added and modified",
                vec![node(), added(0)],
                format!(
                    "<create>{}</create><modify>{}</modify>",
                    xml(-1),
                    element_xml(45, &node())
                ),
            ),
        ];
        for (label, elements, expected) in cases {
            assert_eq!(
                change_xml(45, &elements),
                format!(
                    r#"<osmChange version="0.6" generator="address_integrator">{expected}</osmChange>"#
                ),
                "{label}"
            );
        }
    }

    /// Requests received by the test API: method and path, authorization header, body
    type Requests = Arc<Mutex<Vec<(String, String, String)>>>;

    fn record(requests: &Requests, request: &str, headers: &HeaderMap, body: String) {
        let authorization = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        requests
            .lock()
            .unwrap()
            .push((request.to_string(), authorization.to_string(), body));
    }

    /// URL of a local API answering as the OSM API, which refuses the uploads with `upload_status`
    async fn serve_api(requests: Requests, upload_status: StatusCode) -> String {
        let router = Router::new()
            .route(
                "/api/0.6/ways.json",
                get(|| async {
                    r#"{"elements":[{"type":"way","id":12,"version":3,"nodes":[1,2],"tags":{"name":"Rue A"}},
                        {"type":"way","id":13,"version":1,"nodes":[2,3]}]}"#
                }),
            )
            .route(
                "/api/0.6/nodes.json",
                get(|| async {
                    r#"{"elements":[
                        {"type":"node","id":14,"version":2,"lat":47.5,"lon":-61.1234567,"tags":{"addr:city":"Fatima"}},
                        {"type":"node","id":16,"version":3,"visible":false}]}"#
                }),
            )
            .route(
                "/api/0.6/relations.json",
                get(|| async {
                    r#"{"elements":[{"type":"relation","id":15,"version":4,
                        "members":[{"type":"way","ref":12,"role":"outer"}],"tags":{"addr:city":"Fatima"}}]}"#
                }),
            )
            .route(
                "/api/0.6/changeset/create",
                put(
                    |State(requests): State<Requests>, headers: HeaderMap, body: String| async move {
                        record(&requests, "create", &headers, body);
                        "45"
                    },
                ),
            )
            .route(
                "/api/0.6/changeset/{id}/upload",
                post(
                    move |State(requests): State<Requests>,
                          Path(id): Path<i64>,
                          headers: HeaderMap,
                          body: String| async move {
                        record(&requests, &format!("upload {id}"), &headers, body);
                        (upload_status, "Version mismatch")
                    },
                ),
            )
            .route(
                "/api/0.6/changeset/{id}/close",
                put(
                    |State(requests): State<Requests>, Path(id): Path<i64>, headers: HeaderMap| async move {
                        record(&requests, &format!("close {id}"), &headers, String::new());
                    },
                ),
            )
            .with_state(requests);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        url
    }

    #[tokio::test]
    async fn test_fetch_ways() {
        let api_url = serve_api(Requests::default(), StatusCode::OK).await;
        let client = Client::builder().no_proxy().build().unwrap();
        let ways = fetch_ways(&client, &api_url, &[12, 13]).await.unwrap();
        let expected = [
            Way {
                id: 12,
                version: 3,
                nodes: vec![1, 2],
                tags: BTreeMap::from([("name".to_string(), "Rue A".to_string())]),
            },
            Way {
                id: 13,
                version: 1,
                nodes: vec![2, 3],
                tags: BTreeMap::new(),
            },
        ];
        assert_eq!(ways, expected);
    }

    #[tokio::test]
    async fn test_fetch_elements() {
        let api_url = serve_api(Requests::default(), StatusCode::OK).await;
        let client = Client::builder().no_proxy().build().unwrap();
        // The deleted node 16 is left out
        for (element_type, ids, expected) in [
            ("node", vec![14, 16], vec![node()]),
            ("relation", vec![15], vec![relation()]),
            ("node", vec![], vec![]),
        ] {
            let elements = fetch_elements(&client, &api_url, element_type, &ids)
                .await
                .unwrap();
            assert_eq!(elements, expected, "{element_type} {ids:?}");
        }
    }

    #[tokio::test]
    async fn test_upload_elements() {
        // (status of the upload, whether the elements are saved)
        let cases = [(StatusCode::OK, true), (StatusCode::CONFLICT, false)];
        for (upload_status, is_saved) in cases {
            let requests = Requests::default();
            let api_url = serve_api(requests.clone(), upload_status).await;
            let client = Client::builder().no_proxy().build().unwrap();
            let tags = [("comment", "fix")];
            let elements = [Element::Way(way()), node()];
            let result = upload_elements(&client, &api_url, "secret", &tags, &elements).await;
            assert_eq!(
                result.as_ref().ok(),
                is_saved.then_some(&45),
                "{upload_status}"
            );
            if let Err(error) = result {
                let message = error.to_string();
                assert!(
                    message.contains("409") && message.contains("Version mismatch"),
                    "{message}"
                );
            }
            // The changeset is closed in both cases, and each request has the access token
            let requests = requests.lock().unwrap();
            let expected = [
                ("create", changeset_xml(&tags)),
                ("upload 45", change_xml(45, &elements)),
                ("close 45", String::new()),
            ];
            assert_eq!(requests.len(), expected.len(), "{upload_status}");
            for ((request, authorization, body), (expected_request, expected_body)) in
                requests.iter().zip(expected)
            {
                assert_eq!(request, expected_request, "{upload_status}");
                assert_eq!(authorization, "Bearer secret", "{upload_status} {request}");
                assert_eq!(*body, expected_body, "{upload_status} {request}");
            }
        }
    }
}
