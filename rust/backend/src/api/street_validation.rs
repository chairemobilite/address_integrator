use anyhow::{anyhow, Result};
use serde::Deserialize;
use socketioxide::extract::{AckSender, Data, SocketRef};
use std::sync::Arc;
use tokio::sync::Mutex;

use super::Status;
use crate::cli::street_validation::combine_data_manager::{
    save_errored_street, save_ignored_street, save_missing_discriminator_street,
};
use crate::cli::street_validation::service::LinkKind;
use crate::cli::street_validation::session::{SessionSummary, ValidationSession};

/// Validation session of the socket, `None` until `streetValidation.start`
type SharedSession = Arc<Mutex<Option<ValidationSession>>>;

/// Ignore reason used by the CLI for the boundary ignore action
const BOUNDARY_REASON: &str = "Street touches boundary but not in municipality";
/// Default ignore reason used by the CLI
const IGNORE_REASON: &str = "User selected to ignore this street name";

/// Action on a street, same as the CLI menu (`actions/menu.rs`)
#[derive(Debug, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StreetAction {
    Keep,
    Future,
    Replace {
        target: String,
        /// (core, global) similarity, when the target is a potential match
        similarity: Option<(i16, i16)>,
        via_search: bool,
    },
    AddAlternate {
        target: String,
        similarity: Option<(i16, i16)>,
        via_search: bool,
    },
    Edit {
        name: String,
    },
    IgnoreAll,
    IgnoreMunicipality,
    IgnoreBoundary,
    Error {
        reason: Option<String>,
    },
    MissingDiscriminator,
    /// Validate later or keep the current status: hidden until the session ends, nothing saved
    Postpone,
}

#[derive(Debug, Deserialize)]
pub struct ActionRequest {
    normalized: String,
    #[serde(flatten)]
    action: StreetAction,
}

/// Register the street validation socket events on a connected socket. Every event except
/// `streetValidation.start` applies to the municipality of the last start.
/// Emits `streetValidation.progress` (message) while a municipality is loading.
pub fn register(socket: &SocketRef) {
    let session = SharedSession::default();

    let shared = session.clone();
    socket.on(
        "streetValidation.start",
        async move |socket: SocketRef, Data(code): Data<i32>, ack: AckSender| {
            let progress = |message: &str| {
                socket.emit("streetValidation.progress", message).ok();
            };
            ack.send(&Status::from(start(&shared, code, progress).await))
                .ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.street",
        async move |Data(normalized): Data<String>, ack: AckSender| {
            let result = with_session(&shared, |s| s.street(&normalized)).await;
            ack.send(&Status::from(result)).ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.search",
        async move |Data(query): Data<String>, ack: AckSender| {
            let result = with_session(&shared, |s| Ok(s.search(&query))).await;
            ack.send(&Status::from(result)).ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.savePerfectMatches",
        async move |ack: AckSender| {
            ack.send(&Status::from(save_perfect_matches(&shared).await))
                .ok();
        },
    );

    let shared = session;
    socket.on(
        "streetValidation.action",
        async move |Data(request): Data<ActionRequest>, ack: AckSender| {
            ack.send(&Status::from(apply_action(&shared, request).await))
                .ok();
        },
    );
}

async fn start(
    shared: &SharedSession,
    code: i32,
    progress: impl Fn(&str),
) -> Result<SessionSummary> {
    progress("Chargement des rues de toutes les sources et des validations existantes…");
    let session = ValidationSession::load(code).await?;
    let summary = session.summary();
    *shared.lock().await = Some(session);
    Ok(summary)
}

async fn with_session<T>(
    shared: &SharedSession,
    f: impl FnOnce(&ValidationSession) -> Result<T>,
) -> Result<T> {
    let guard = shared.lock().await;
    f(guard
        .as_ref()
        .ok_or_else(|| anyhow!("No street validation started"))?)
}

async fn save_perfect_matches(shared: &SharedSession) -> Result<SessionSummary> {
    let mut guard = shared.lock().await;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("No street validation started"))?;
    session.save_perfect_matches().await?;
    Ok(session.summary())
}

/// Save the action, then return the updated summary (the street leaves the queue)
async fn apply_action(shared: &SharedSession, request: ActionRequest) -> Result<SessionSummary> {
    let mut guard = shared.lock().await;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("No street validation started"))?;
    let normalized = request.normalized.as_str();
    let code = session.municipality_code;
    let name = session.street(normalized)?.street.name;
    let data = session.data();

    match request.action {
        StreetAction::Keep => {
            data.keep(normalized).await?;
        }
        StreetAction::Future => {
            data.future(normalized).await?;
        }
        StreetAction::Replace {
            target,
            similarity,
            via_search,
        } => {
            data.link(
                normalized,
                &target,
                LinkKind::Replace,
                similarity,
                via_search,
            )
            .await?;
        }
        StreetAction::AddAlternate {
            target,
            similarity,
            via_search,
        } => {
            data.link(
                normalized,
                &target,
                LinkKind::AddAlternate,
                similarity,
                via_search,
            )
            .await?;
        }
        StreetAction::Edit { name: corrected } => {
            data.edit(normalized, &corrected).await?;
        }
        StreetAction::IgnoreAll => {
            save_ignored_street(&name, normalized, None, Some(IGNORE_REASON)).await?
        }
        StreetAction::IgnoreMunicipality => {
            save_ignored_street(&name, normalized, Some(code), Some(IGNORE_REASON)).await?
        }
        StreetAction::IgnoreBoundary => {
            save_ignored_street(&name, normalized, Some(code), Some(BOUNDARY_REASON)).await?
        }
        StreetAction::Error { reason } => {
            let reason = reason.as_deref().map(str::trim).filter(|r| !r.is_empty());
            save_errored_street(
                &name,
                normalized,
                code,
                None,
                reason,
                None,
                None,
                None,
                None,
                None,
                None,
                Default::default(),
            )
            .await?
        }
        StreetAction::MissingDiscriminator => {
            save_missing_discriminator_street(&name, normalized, code).await?
        }
        StreetAction::Postpone => {}
    }

    session.postpone(normalized);
    session.reload().await?;
    Ok(session.summary())
}
