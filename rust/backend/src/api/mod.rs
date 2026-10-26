pub mod municipalities;
pub mod openstreetmap;
pub mod rqrr;
pub mod street_validation;

use axum::Router;
use serde::Serialize;
use socketioxide::{extract::SocketRef, SocketIo};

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

/// Socket.IO server used by the validation web interface (`frontend/`).
/// Each socket event replies through its acknowledgement callback with a `Status`.
pub fn router() -> Router {
    let (layer, io) = SocketIo::new_layer();
    io.ns("/", async |socket: SocketRef| {
        municipalities::register(&socket);
        openstreetmap::register(&socket);
        rqrr::register(&socket);
        street_validation::register(&socket);
    });
    Router::new().layer(layer)
}
