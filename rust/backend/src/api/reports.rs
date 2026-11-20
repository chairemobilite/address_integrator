use socketioxide::extract::{AckSender, SocketRef};

use super::{Payload, Status};
use crate::db::combined::municipality_report::get_municipality_report;

/// Register the events of the reports
pub fn register(socket: &SocketRef) {
    socket.on(
        "reports.municipality",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_municipality_report(code).await))
                .ok();
        },
    );
}
