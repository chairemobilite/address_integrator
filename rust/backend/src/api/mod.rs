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

use axum::extract::Request;
use axum::http::{header::ORIGIN, StatusCode};
use axum::middleware::{from_fn, Next};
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

/// Refuse (403) the requests of a page not served from this computer. The server has no authentication and
/// listens on the loopback address only, but a browser lets any web page open a WebSocket to it (they are
/// not subject to the same-origin policy) and sends the origin of the page in the `Origin` header. The origin
/// must be local rather than equal to the `Host` header, which a page whose domain resolves to the loopback
/// address (DNS rebinding) also satisfies. A request without the header is accepted: a browser always sends
/// it with a WebSocket handshake and a cross-site POST request, and a page cannot read the response of a
/// cross-site GET request sent without it.
async fn require_local_origin(request: Request, next: Next) -> Response {
    let origin = request.headers().get(ORIGIN);
    if origin.is_some_and(|origin| !origin.to_str().is_ok_and(is_local_origin)) {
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
/// computer only (see `require_local_origin`).
/// Each socket event replies through its acknowledgement callback with a `Status`. The only page it serves
/// is the one OSM redirects to once the user authorized the OSM edits (see `openstreetmap::authorized`).
pub fn router() -> Router {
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
        .layer(from_fn(require_local_origin))
}

#[cfg(test)]
mod tests {
    use super::router;

    /// Socket.IO handshake of the polling transport, answered without the database
    const HANDSHAKE_PATH: &str = "/socket.io/?EIO=4&transport=polling";

    #[tokio::test]
    async fn test_router_origin() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}{HANDSHAKE_PATH}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router()).await });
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
}
