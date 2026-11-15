use anyhow::Context;
use serde::Deserialize;
use socketioxide::extract::{AckSender, SocketRef};

use super::{Payload, Status};
use crate::db::quebec_odonyms::reported_differences::{
    delete_report, get_reports, get_reports_geojson, set_report, QoReport,
};

/// Report of an odonym of a municipality, or deletion of its report when `report` is null
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportChange {
    municipality_code: i32,
    odonym: String,
    report: Option<QoReport>,
}

/// Register the Odonymie Québec socket events on a connected socket
pub fn register(socket: &SocketRef) {
    socket.on(
        "quebecOdonyms.reports",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_reports(code).await)).ok();
        },
    );
    socket.on(
        "quebecOdonyms.setReport",
        async |Payload(change): Payload<ReportChange>, ack: AckSender| {
            let result = match change.report {
                Some(report) => set_report(change.municipality_code, report).await,
                None => delete_report(change.municipality_code, &change.odonym).await,
            };
            ack.send(&Status::from(result)).ok();
        },
    );
    socket.on(
        "quebecOdonyms.reportsGeojson",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(reports_geojson(code).await)).ok();
        },
    );
}

/// Reports of the municipality to send to the Commission de toponymie, as GeoJSON
async fn reports_geojson(code: i32) -> anyhow::Result<serde_json::Value> {
    serde_json::from_str(&get_reports_geojson(code).await?).context("Invalid reports GeoJSON")
}
