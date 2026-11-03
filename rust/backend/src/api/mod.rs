pub mod addresses;
pub mod municipalities;
pub mod openstreetmap;
pub mod property_registry;
pub mod quebec_odonyms;
pub mod rqa;
pub mod rqrr;
pub mod street_validation;

use axum::Router;
use serde::{Deserialize, Serialize};
use socketioxide::{extract::SocketRef, SocketIo};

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

/// Socket.IO server used by the validation web interface (`frontend/`).
/// Each socket event replies through its acknowledgement callback with a `Status`.
pub fn router() -> Router {
    let (layer, io) = SocketIo::new_layer();
    io.ns("/", async |socket: SocketRef| {
        addresses::register(&socket);
        municipalities::register(&socket);
        openstreetmap::register(&socket);
        property_registry::register(&socket);
        quebec_odonyms::register(&socket);
        rqa::register(&socket);
        rqrr::register(&socket);
        street_validation::register(&socket);
    });
    Router::new().layer(layer)
}
