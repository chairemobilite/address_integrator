//! Change the tags of OSM ways through the main OSM API, the one used by the editors: the ways are read with
//! their version, then sent in one changeset (create, upload, close). The API refuses the whole upload when
//! a way changed since it was read (HTTP 409), so that no edit made meanwhile is overwritten.

use anyhow::{bail, Context, Result};
use reqwest::{Client, RequestBuilder};
use serde::Deserialize;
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

/// Ways read from the API (`/api/0.6/ways.json`)
#[derive(Deserialize)]
struct Ways {
    elements: Vec<Way>,
}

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

/// Body of the upload modifying the ways in the changeset (osmChange): each way whole, as the API replaces it
fn ways_change_xml(changeset_id: i64, ways: &[Way]) -> String {
    let ways: String = ways
        .iter()
        .map(|way| {
            let nodes: String = way
                .nodes
                .iter()
                .map(|node| format!(r#"<nd ref="{node}"/>"#))
                .collect();
            let tags = tags_xml(
                way.tags
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            );
            format!(
                r#"<way id="{}" version="{}" changeset="{changeset_id}">{nodes}{tags}</way>"#,
                way.id, way.version
            )
        })
        .collect();
    format!(
        r#"<osmChange version="0.6" generator="{EDITOR_NAME}"><modify>{ways}</modify></osmChange>"#
    )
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
    let ways: Ways = serde_json::from_str(&body).context("OSM API: invalid ways")?;
    Ok(ways.elements)
}

/// Save the ways in one changeset with the tags, on behalf of the user of the access token. The changeset is
/// closed even when the API refuses the upload, e.g. for a way changed since it was read: nothing is then saved.
/// Returns the id of the changeset.
pub async fn upload_ways(
    client: &Client,
    api_url: &str,
    access_token: &str,
    changeset_tags: &[(&str, &str)],
    ways: &[Way],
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
            ways_change_xml(changeset_id, ways),
        ),
        "upload the ways",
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

    #[test]
    fn test_ways_change_xml() {
        assert_eq!(
            ways_change_xml(45, &[way()]),
            concat!(
                r#"<osmChange version="0.6" generator="address_integrator"><modify>"#,
                r#"<way id="12" version="3" changeset="45"><nd ref="1"/><nd ref="2"/>"#,
                r#"<tag k="highway" v="residential"/>"#,
                r#"<tag k="name" v="Rue de l'Église &amp; &quot;&lt;Nord&gt;&quot;"/></way>"#,
                "</modify></osmChange>"
            )
        );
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
    async fn test_upload_ways() {
        // (status of the upload, whether the ways are saved)
        let cases = [(StatusCode::OK, true), (StatusCode::CONFLICT, false)];
        for (upload_status, is_saved) in cases {
            let requests = Requests::default();
            let api_url = serve_api(requests.clone(), upload_status).await;
            let client = Client::builder().no_proxy().build().unwrap();
            let tags = [("comment", "fix")];
            let result = upload_ways(&client, &api_url, "secret", &tags, &[way()]).await;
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
                ("upload 45", ways_change_xml(45, &[way()])),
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
