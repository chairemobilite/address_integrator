pub mod action_timings;
pub mod addresses;
pub mod municipalities;
pub mod openstreetmap;
pub mod property_registry;
pub mod quebec_odonyms;
pub mod reports;
pub mod rqa;
pub mod rqrr;
pub mod street_validation;

use anyhow::{ensure, Context};
use axum::extract::{Request, State};
use axum::http::{header::ORIGIN, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use socketioxide::{
    adapter::Adapter,
    extract::{AckSender, Data, Event, SocketRef},
    handler::{FromMessageParts, Value},
    socket::Socket,
    SocketIo,
};
use std::sync::Arc;
use url::{Host, Url};

use crate::db::openstreetmap::osm_authorization::AUTHORIZED_PATH;
use crate::db::rqrr::osm_mismatch_reason::StreetSource;

/// Acknowledgement payload sent back to the client for every socket event,
/// e.g. `{ "status": "ok", "result": ... }` or `{ "status": "error", "error": "..." }`
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Status<T: Serialize> {
    Ok { result: T },
    Error { error: String },
}

impl<T: Serialize> From<anyhow::Result<T>> for Status<T> {
    fn from(result: anyhow::Result<T>) -> Self {
        match result {
            Ok(result) => Status::Ok { result },
            Err(error) => {
                tracing::error!("{error:#}");
                Status::Error {
                    error: error.to_string(),
                }
            }
        }
    }
}

/// A RQRR road segment or an OSM street selected on the map
#[derive(Deserialize)]
pub struct SelectedStreet {
    pub source: StreetSource,
    pub id: i32,
}

/// Street name of a municipality, e.g. of a source
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedStreet {
    pub municipality_code: i32,
    pub name: String,
}

/// Map view sent by the events of the features in view, e.g. `municipalities.inBounds`
#[derive(Debug, Deserialize)]
pub struct MapView {
    /// [west, south, east, north] in WGS84 degrees
    pub bounds: [f64; 4],
    pub zoom: f64,
}

/// Whether the `Origin` header of a request is the one of a page served from this computer (`localhost` or a
/// loopback address, any scheme and port), e.g. `http://localhost:5173` for the Vite dev server
fn is_local_origin(origin: &str) -> bool {
    match Url::parse(origin).ok().as_ref().and_then(Url::host) {
        Some(Host::Domain(domain)) => domain == "localhost",
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

/// Origins of web pages not served from this computer whose requests are accepted too (see
/// `require_accepted_origin`), e.g. the one of an online editor
///
/// * `value` - Exact `https` origins (scheme, host, and port unless it is the default one) separated by commas, empty
///   when none
///
/// # Errors
///
/// When a value is not an `https` origin, e.g. has a path: it would never be equal to the one of a request
pub fn parse_allowed_origins(value: &str) -> anyhow::Result<Vec<String>> {
    value
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(|origin| {
            let url = Url::parse(origin).with_context(|| format!("Invalid origin `{origin}`"))?;
            ensure!(
                url.scheme() == "https" && url.origin().ascii_serialization() == origin,
                "Invalid origin `{origin}`: expected an exact https origin, e.g. `https://example.org`"
            );
            Ok(origin.to_string())
        })
        .collect()
}

/// Refuse (403) the requests of a page neither served from this computer nor from an allowed origin. The server has no
/// authentication and listens on the loopback address only, but a browser lets any web page open a WebSocket to it
/// (they are not subject to the same-origin policy) and sends the origin of the page in the `Origin` header. The
/// origin must be local or allowed rather than equal to the `Host` header, which a page whose domain resolves to the
/// loopback address (DNS rebinding) also satisfies. A request without the header is accepted: a browser always sends
/// it with a WebSocket handshake and a cross-site POST request, and a page cannot read the response of a
/// cross-site GET request sent without it.
///
/// * `allowed_origins` - Exact origins accepted besides the local ones (see `parse_allowed_origins`)
async fn require_accepted_origin(
    State(allowed_origins): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Response {
    let is_accepted = |origin: &str| {
        is_local_origin(origin) || allowed_origins.iter().any(|allowed| allowed == origin)
    };
    let origin = request.headers().get(ORIGIN);
    if origin.is_some_and(|origin| !origin.to_str().is_ok_and(is_accepted)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

/// Argument of a socket event, as the `Data` extractor of socketioxide. A handler is not called when its argument
/// cannot be read (missing, or not of the expected type), and Socket.IO then sends nothing: the error is
/// acknowledged here, the interface waiting for the acknowledgement of every event.
pub struct Payload<T>(pub T);

impl<T, A> FromMessageParts<A> for Payload<T>
where
    T: DeserializeOwned,
    A: Adapter,
{
    type Error = <Data<T> as FromMessageParts<A>>::Error;

    fn from_message_parts(
        socket: &Arc<Socket<A>>,
        value: &mut Value,
        ack_id: &Option<i64>,
    ) -> Result<Self, Self::Error> {
        Data::from_message_parts(socket, value, ack_id)
            .map(|Data(argument)| Payload(argument))
            .inspect_err(|error| {
                tracing::error!("Invalid argument of a socket event: {error}");
                let Ok(ack) = AckSender::from_message_parts(socket, value, ack_id);
                ack.send(&Status::<()>::Error {
                    error: format!("Invalid argument of the event: {error}"),
                })
                .ok();
            })
    }
}

/// Reply an error to an event without handler. Socket.IO ignores it otherwise, and the interface, which waits for
/// the acknowledgement of every event, would wait forever: it happens when the interface is more recent than the
/// running api-server (an event added since it was started).
async fn unknown_event(Event(event): Event, ack: AckSender) {
    ack.send(&Status::<()>::Error {
        error: format!(
            "Unknown event `{event}`: the api-server may be older than the interface, restart it"
        ),
    })
    .ok();
}

/// Duration of a request of the interface, sent once answered when the user waited for it (see `request` in
/// frontend/src/socket.ts)
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestDuration {
    /// Event of the request, e.g. `streetValidation.action`
    event: String,
    duration_ms: u32,
}

/// Log the duration of a request as waited by the user, the time it waited for the requests running before it
/// included: the log then tells which requests make an action of the interface slow
async fn log_request_duration(Payload(request): Payload<RequestDuration>) {
    tracing::info!(
        "{} answered after {:.1} s",
        request.event,
        f64::from(request.duration_ms) / 1000.0
    );
}

/// Socket.IO server used by the validation web interface (`frontend/`), for the pages served from this
/// computer or from an allowed origin only (see `require_accepted_origin`).
/// Each socket event replies through its acknowledgement callback with a `Status`. The only page it serves
/// is the one OSM redirects to once the user authorized the OSM edits (see `openstreetmap::authorized`).
///
/// * `allowed_origins` - Origins of the pages accepted besides the local ones (see `parse_allowed_origins`)
pub fn router(allowed_origins: Vec<String>) -> Router {
    let (layer, io) = SocketIo::new_layer();
    io.ns("/", async |socket: SocketRef| {
        action_timings::register(&socket);
        addresses::register(&socket);
        municipalities::register(&socket);
        openstreetmap::register(&socket);
        property_registry::register(&socket);
        quebec_odonyms::register(&socket);
        reports::register(&socket);
        rqa::register(&socket);
        rqrr::register(&socket);
        street_validation::register(&socket);
        socket.on("requests.duration", log_request_duration);
        socket.on_fallback(unknown_event);
    });
    Router::new()
        .route(AUTHORIZED_PATH, get(openstreetmap::authorized))
        .layer(layer)
        .layer(from_fn_with_state(
            Arc::<[String]>::from(allowed_origins),
            require_accepted_origin,
        ))
}

#[cfg(test)]
mod tests {
    use super::{parse_allowed_origins, router};

    /// Socket.IO handshake of the polling transport, answered without the database
    const HANDSHAKE_PATH: &str = "/socket.io/?EIO=4&transport=polling";

    #[tokio::test]
    async fn test_router_origin() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}{HANDSHAKE_PATH}", listener.local_addr().unwrap());
        let allowed_origins = vec!["https://editor.example".to_string()];
        tokio::spawn(async move { axum::serve(listener, router(allowed_origins)).await });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();

        // (Origin header, expected HTTP status)
        let cases = [
            (None, 200),
            (Some("http://localhost:5173"), 200),
            (Some("https://localhost"), 200),
            (Some("http://127.0.0.1:5173"), 200),
            (Some("http://[::1]:5173"), 200),
            (Some("https://evil.example"), 403),
            (Some("http://evil.example:3001"), 403),
            (Some("http://localhost.evil.example"), 403),
            (Some("http://192.168.1.10:5173"), 403),
            (Some("null"), 403),
            (Some(""), 403),
            // The allowed origin, then origins which only look like it
            (Some("https://editor.example"), 200),
            (Some("http://editor.example"), 403),
            (Some("https://editor.example:8443"), 403),
            (Some("https://sub.editor.example"), 403),
            (Some("https://editor.example.evil.example"), 403),
        ];
        for (origin, expected) in cases {
            let mut request = client.get(&url);
            if let Some(origin) = origin {
                request = request.header("Origin", origin);
            }
            let status = request.send().await.unwrap().status().as_u16();
            assert_eq!(status, expected, "{origin:?}");
        }
    }

    #[test]
    fn test_parse_allowed_origins() {
        // (value, expected origins, None when refused)
        let cases: [(&str, Option<&[&str]>); 7] = [
            ("", Some(&[])),
            ("https://editor.example", Some(&["https://editor.example"])),
            (
                " https://a.example , https://b.example:8443 ",
                Some(&["https://a.example", "https://b.example:8443"]),
            ),
            ("https://editor.example/id/", None),
            ("http://editor.example", None),
            ("*", None),
            ("null", None),
        ];
        for (value, expected) in cases {
            let origins = parse_allowed_origins(value).ok();
            let expected =
                expected.map(|origins| origins.iter().map(ToString::to_string).collect());
            assert_eq!(origins, expected, "{value:?}");
        }
    }
}
