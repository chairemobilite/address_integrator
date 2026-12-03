use serde::Deserialize;
use socketioxide::extract::{AckSender, SocketRef};

use super::{Payload, Status};
use crate::db::combined::action_timings::save_action_timing;

/// Duration of an action timed by hand in the UI
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActionTiming {
    /// Type of action, e.g. `osm_street_name`
    action: String,
    duration_seconds: i32,
    /// Number of items done in the action, e.g. streets corrected at once
    item_count: i32,
}

/// Register the events of the action timings
pub fn register(socket: &SocketRef) {
    socket.on(
        "actionTimings.save",
        async |Payload(timing): Payload<ActionTiming>, ack: AckSender| {
            ack.send(&Status::from(
                save_action_timing(&timing.action, timing.duration_seconds, timing.item_count)
                    .await,
            ))
            .ok();
        },
    );
}
