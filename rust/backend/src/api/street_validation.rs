use anyhow::{anyhow, ensure, Result};
use serde::{Deserialize, Serialize};
use shared::types::CombinedStreet;
use socketioxide::extract::{AckSender, SocketRef};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard, OwnedMutexGuard};
use tokio::task::AbortHandle;

use super::{Payload, SelectedStreet, Status};
use crate::cli::street_validation::combine_data_manager::{
    save_errored_street, save_ignored_street, DEFAULT_IGNORE_REASON,
};
use crate::cli::street_validation::service::LinkKind;
use crate::cli::street_validation::session::{SessionSummary, ValidationSession};
use crate::db::combined::address_counts::{get_address_counts, get_address_counts_by_key};
use crate::db::combined::combination_errors::{get_street_combinations, CombinationError};
use crate::db::combined::completeness::{get_complete_ids, refresh_completeness};
use crate::db::combined::linked_streets::get_linked_streets;
use crate::db::combined::manual_actions::{get_manual_actions, CONFIRMED_DESCRIPTION};
use crate::db::combined::reset::{get_reset_counts, reset_municipality};
use crate::db::combined::source_links::{get_section_ids, link_sources};
use crate::db::combined::split_streets::{delete_split, get_split_section, get_split_streets};
use crate::db::combined::street_languages::{fill_street_languages, set_street_language};
use crate::db::combined::street_status_queries::{delete_error, get_errored_streets};
use crate::db::combined::streets_crud::get_combined_streets_by_municipality;
use crate::db::combined::validation_summaries::{
    get_validation_summary, save_validation_summary, update_validation_summary,
};
use crate::db::combined::validations_queries::delete_confirmation;
use crate::db::property_registry::nearby_streets::forget_nearby_streets;
use crate::db::quebec_toponyms::queries::get_former_municipalities;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::selected_street_names;
use crate::db::rqrr::split_streets::get_segment_ids_along_osm_street;

/// Validation session of the socket, `None` until `streetValidation.start`
type SharedSession = Arc<Mutex<Option<ValidationSession>>>;

/// Municipality and task of the validation start or session load running for the socket: a request for
/// another municipality aborts it, so that a long validation (e.g. Laval) does not delay the next one
type RunningTask = Arc<std::sync::Mutex<Option<(i32, AbortHandle)>>>;

/// Lock of the combined streets of each municipality, by municipality code, shared by all the sockets
static MUNICIPALITY_LOCKS: LazyLock<std::sync::Mutex<HashMap<i32, Arc<Mutex<()>>>>> =
    LazyLock::new(Default::default);

/// Wait for the combined streets of the municipality: a validation, the combination following an OSM
/// download or a decision, an action on a street and a reset read the combined streets, then save what is
/// missing, so two of them at once would save a street twice or leave the summary of the oldest reading.
/// To take before the session, which those running hold only at their end. Released when the guard is
/// dropped, including when the task holding it is aborted.
async fn lock_municipality(code: i32) -> OwnedMutexGuard<()> {
    let lock = MUNICIPALITY_LOCKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .entry(code)
        .or_default()
        .clone();
    lock.lock_owned().await
}

/// Error of a validation start aborted by a request for another municipality
const ABORTED_MESSAGE: &str = "Validation annulée: une autre municipalité a été choisie";

/// Abort the task running for another municipality than `code`; the writes done before stay (they are
/// redone by the next validation)
fn abort_other_municipality(running: &RunningTask, code: i32) {
    let mut running = running
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if running
        .as_ref()
        .is_some_and(|(running_code, _)| *running_code != code)
    {
        if let Some((_, task)) = running.take() {
            task.abort();
        }
    }
}

/// Keep the task running for the municipality `code`, to abort it on a request for another one
fn track(running: &RunningTask, code: i32, task: AbortHandle) {
    *running
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((code, task));
}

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
    IgnoreMunicipality,
    Error {
        reason: Option<String>,
    },
    /// One combined street per section of a street in several parts, with a discriminator entered by hand
    Split {
        sections: Vec<SplitSection>,
    },
    /// Attach the RQRR road segments of the street lying along the OSM streets of `target` (normalized name
    /// with another discriminator) to the combined street of this name, see `ValidationData::attach`
    Attach {
        target: String,
    },
    /// Delete the sections of a split street, which is to check again
    Unsplit,
    /// Undo the replacement, alternate name or correction of the street, which is to check again
    Unlink,
    /// Undo the confirmation of the street, which is to confirm or correct again
    Unconfirm,
    /// Undo the error of the street, which is to validate again
    UndoError,
    /// Validate later or keep the current status: hidden until the session ends, nothing saved
    Postpone,
}

/// Section of a split street: its discriminator, its RQRR road segments and its Odonymie Québec name
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitSection {
    discriminator: String,
    /// `identifiant_unique_reseau_routier` of the RQRR road segments
    segment_ids: Vec<String>,
    /// Normalized Odonymie Québec name chosen for the section, whatever its discriminator
    qo_normalized: Option<String>,
}

/// Street of `combinedStreets.addressCountsByKey`, with the abbreviations of its sources (e.g. `PR`)
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcedStreet {
    municipality_code: i32,
    name: String,
    sources: Vec<String>,
}

/// Summary returned by `streetValidation.start`
#[derive(Debug, Serialize)]
pub struct StartSummary {
    #[serde(flatten)]
    summary: SessionSummary,
    /// Perfect matches saved automatically at start
    saved_perfect_matches: usize,
}

impl StartSummary {
    /// Same summary, fully validated if the one saved before was and has the same streets: nothing changed
    /// since. A perfect match saved is a change.
    fn still_fully_validated(mut self, mut previous: serde_json::Value) -> Result<Self> {
        self.summary.fully_validated = true;
        previous["saved_perfect_matches"] = 0.into();
        self.summary.fully_validated = serde_json::to_value(&self)? == previous;
        Ok(self)
    }
}

/// Combined street of `combinedStreets.list`
#[derive(Debug, Serialize)]
pub struct ListedCombinedStreet {
    #[serde(flatten)]
    street: CombinedStreet,
    /// Normalized name of the split street, for a section with a discriminator to propose to the RQRR
    split_from: Option<String>,
    /// Complete, see `is_complete`
    confirmed: bool,
    /// Actions of the user on the street, see `get_manual_actions`
    manual_actions: Vec<String>,
    /// Confirmed by the user: the confirmation can be undone
    is_confirmed_by_user: bool,
}

/// Language set by hand on a combined street, see `set_street_language`
#[derive(Debug, Deserialize)]
pub struct StreetLanguage {
    id: i32,
    language: String,
}

/// Street of a municipality, for the events reading its validation session
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStreet {
    municipality_code: i32,
    normalized: String,
}

/// Street search in the validation session of a municipality
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSearch {
    municipality_code: i32,
    query: String,
}

#[derive(Debug, Deserialize)]
pub struct ActionRequest {
    #[serde(rename = "municipalityCode")]
    municipality_code: i32,
    normalized: String,
    #[serde(flatten)]
    action: StreetAction,
}

/// Register the street validation socket events on a connected socket. The events reading or changing
/// the validation session give their municipality (see `lock_session`). `streetValidation.start` saves the perfect matches, and emits
/// `streetValidation.progress` (code of the step: `loading`, `saving_perfect_matches`, `linking_sources`, translated by
/// the UI) while a municipality is loading.
pub fn register(socket: &SocketRef) {
    socket.on(
        "combinedStreets.list",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(combined_streets(code).await)).ok();
        },
    );

    socket.on(
        "combinedStreets.addressCounts",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            let counts = get_address_counts(street.source, street.id).await;
            ack.send(&Status::from(counts)).ok();
        },
    );

    socket.on(
        "combinedStreets.combinationError",
        async |Payload(street): Payload<SelectedStreet>, ack: AckSender| {
            ack.send(&Status::from(combination_error(street).await))
                .ok();
        },
    );

    socket.on(
        "combinedStreets.addressCountsByKey",
        async |Payload(street): Payload<SourcedStreet>, ack: AckSender| {
            let key = street_key(&street.name, street.municipality_code);
            let has = |source: &str| street.sources.iter().any(|other| other == source);
            ack.send(&Status::from(
                get_address_counts_by_key(street.municipality_code, &key, has("PR"), has("DGEQ"))
                    .await,
            ))
            .ok();
        },
    );
    socket.on(
        "combinedStreets.linked",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_linked_streets(code).await)).ok();
        },
    );
    socket.on(
        "combinedStreets.errored",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_errored_streets(code).await))
                .ok();
        },
    );
    socket.on(
        "combinedStreets.setLanguage",
        async |Payload(street): Payload<StreetLanguage>, ack: AckSender| {
            ack.send(&Status::from(
                set_street_language(street.id, &street.language).await,
            ))
            .ok();
        },
    );
    socket.on(
        "combinedStreets.resetCounts",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_reset_counts(code).await)).ok();
        },
    );

    let session = SharedSession::default();
    let running = RunningTask::default();

    // Delete the combined streets of the municipality (tests); the session is closed, a new start is needed
    let shared = session.clone();
    socket.on(
        "combinedStreets.reset",
        async move |Payload(code): Payload<i32>, ack: AckSender| {
            let _municipality = lock_municipality(code).await;
            shared.lock().await.take();
            ack.send(&Status::from(reset_municipality(code).await)).ok();
        },
    );

    let (shared, tasks) = (session.clone(), running.clone());
    socket.on(
        "streetValidation.start",
        async move |socket: SocketRef, Payload(code): Payload<i32>, ack: AckSender| {
            abort_other_municipality(&tasks, code);
            let progress = move |step: &str| {
                socket.emit("streetValidation.progress", step).ok();
            };
            let task = tokio::spawn(start(shared.clone(), code, progress));
            track(&tasks, code, task.abort_handle());
            let result = match task.await {
                Ok(result) => result,
                Err(error) if error.is_cancelled() => Err(anyhow!(ABORTED_MESSAGE)),
                Err(error) => Err(error.into()),
            };
            if result.is_err() {
                // The session read before the validation no longer matches what it saved: the next event
                // reads the streets again
                shared.lock().await.take();
            }
            ack.send(&Status::from(result)).ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.refresh",
        async move |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(refresh(&shared, code).await)).ok();
        },
    );

    // Summary saved by the last start or action, `null` when none, so that the UI does not start again
    let (shared, tasks) = (session.clone(), running);
    socket.on(
        "streetValidation.summary",
        async move |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(saved_summary(&shared, &tasks, code).await))
                .ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.street",
        async move |Payload(street): Payload<SessionStreet>, ack: AckSender| {
            let result = with_session(&shared, street.municipality_code, |s| {
                s.street(&street.normalized)
            })
            .await;
            ack.send(&Status::from(result)).ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.search",
        async move |Payload(search): Payload<SessionSearch>, ack: AckSender| {
            let result = with_session(&shared, search.municipality_code, |s| {
                Ok(s.search(&search.query))
            })
            .await;
            ack.send(&Status::from(result)).ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.qoNames",
        async move |Payload(street): Payload<SessionStreet>, ack: AckSender| {
            let result = with_session(&shared, street.municipality_code, |s| {
                Ok(s.qo_names(&street.normalized))
            })
            .await;
            ack.send(&Status::from(result)).ok();
        },
    );

    socket.on(
        "streetValidation.formerMunicipalities",
        async |Payload(code): Payload<i32>, ack: AckSender| {
            ack.send(&Status::from(get_former_municipalities(code).await))
                .ok();
        },
    );

    let shared = session.clone();
    socket.on(
        "streetValidation.qoDiscriminators",
        async move |Payload(code): Payload<i32>, ack: AckSender| {
            let result = with_session(&shared, code, |s| Ok(s.qo_discriminators())).await;
            ack.send(&Status::from(result)).ok();
        },
    );

    let shared = session;
    socket.on(
        "streetValidation.action",
        async move |Payload(request): Payload<ActionRequest>, ack: AckSender| {
            ack.send(&Status::from(apply_action(&shared, request).await))
                .ok();
        },
    );
}

async fn start(shared: SharedSession, code: i32, progress: impl Fn(&str)) -> Result<StartSummary> {
    let _municipality = lock_municipality(code).await;
    progress("loading");
    // Unlike `refresh`, the streets near the property registry units are searched again: units moved in a
    // property registry of another server are not seen otherwise
    forget_nearby_streets();
    let mut session = ValidationSession::load(code).await?;
    progress("saving_perfect_matches");
    let saved = session.save_perfect_matches().await?;
    // Saved before the next steps, which do not change it: the streets saved are then in the summary even
    // when one of them fails
    let mut summary = StartSummary {
        summary: session.summary(),
        saved_perfect_matches: saved.perfect_matches,
    };
    save_validation_summary(code, &summary).await?;
    progress("linking_sources");
    link_sources(code).await?;
    fill_street_languages(code).await?;
    refresh_completeness(code).await?;
    // Only once every step ended
    summary.summary.fully_validated = true;
    save_validation_summary(code, &summary).await?;
    *shared.lock().await = Some(session);
    Ok(summary)
}

/// Combine the streets of a validated municipality that can be combined since its OSM streets changed or a
/// RQRR / OSM difference was ignored or reported, e.g. a street whose difference was fixed in OSM (see
/// `process_perfect_matches`), without the user starting the validation again. Returns the summary of the sources read again, `None` when the street names
/// of the municipality were never validated. The session is held meanwhile: the other events wait for it.
/// The sources are linked to the sections again only when the streets in sections changed: unlike `start`,
/// this follows each OSM download and each decision, and linking takes minutes in a large municipality.
/// A municipality fully validated stays so when nothing changed, e.g. when the UI opens.
async fn refresh(shared: &SharedSession, code: i32) -> Result<Option<StartSummary>> {
    let _municipality = lock_municipality(code).await;
    let mut guard = shared.lock().await;
    let Some(previous) = get_validation_summary(code).await? else {
        return Ok(None);
    };
    // The session read before is dropped: after a failure, the next event reads the streets again. The
    // summary is saved before the next steps, as in `start`.
    guard.take();
    let section_ids = get_section_ids(code).await?;
    let mut session = ValidationSession::load(code).await?;
    let saved = session.save_perfect_matches().await?;
    let mut summary = StartSummary {
        summary: session.summary(),
        saved_perfect_matches: saved.perfect_matches,
    };
    if saved.with_new_sources == 0 {
        summary = summary.still_fully_validated(previous)?;
    }
    save_validation_summary(code, &summary).await?;
    if get_section_ids(code).await? != section_ids {
        link_sources(code).await?;
    }
    fill_street_languages(code).await?;
    refresh_completeness(code).await?;
    *guard = Some(session);
    Ok(Some(summary))
}

/// Saved summary of the municipality. When there is one, the session of the municipality is loaded again
/// in the background, unless already loaded: the other events wait for it. The start or load running for
/// another municipality is aborted first, since it holds the session.
async fn saved_summary(
    shared: &SharedSession,
    running: &RunningTask,
    code: i32,
) -> Result<Option<serde_json::Value>> {
    abort_other_municipality(running, code);
    let summary = get_validation_summary(code).await?;
    let mut guard = shared.clone().lock_owned().await;
    let loaded = guard.as_ref().is_some_and(|s| s.municipality_code == code);
    if summary.is_some() && !loaded {
        let task = tokio::spawn(async move {
            *guard = ValidationSession::load(code)
                .await
                .inspect_err(|error| tracing::error!("{error:#}"))
                .ok();
        });
        track(running, code, task.abort_handle());
    }
    Ok(summary)
}

/// Combination error of a selected RQRR road segment or OSM street, with its street: the UI shows what to do,
/// and the actions of this street when it is to check or to confirm
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SelectedCombinationError {
    error: CombinationError,
    /// Matching key of its street name (see `street_key`)
    key: String,
    municipality_code: i32,
}

/// Combination error of the selected RQRR road segment or OSM street (see `get_street_combinations`), `None`
/// when its street is combined without error or when the street names of its municipalities are not validated.
/// A RQRR road segment reported for having the name of another street has one while its RQRR name is not
/// combined.
async fn combination_error(street: SelectedStreet) -> Result<Option<SelectedCombinationError>> {
    let mut codes: Vec<i32> = selected_street_names(street.source, street.id)
        .await?
        .into_iter()
        .map(|(_, code)| code)
        .collect();
    codes.sort_unstable();
    codes.dedup();
    for code in codes {
        // Without the streets differing now: comparing the sources for each selected street is too long
        let combinations = get_street_combinations(code, None).await?;
        let found = combinations
            .errors
            .into_iter()
            .chain(combinations.reported_names)
            .find(|error| error.source == street.source && error.id == street.id);
        if let Some(found) = found {
            return Ok(Some(SelectedCombinationError {
                error: found.error,
                key: found.key,
                municipality_code: code,
            }));
        }
    }
    Ok(None)
}

/// Combined streets of the municipality, except the errored ones, sorted by normalized name. Whether each one is
/// complete is read as last computed (see `refresh_completeness`), by the validation, an action, the
/// combination following a decision or an OSM download: computing it takes time in a large municipality.
async fn combined_streets(code: i32) -> Result<Vec<ListedCombinedStreet>> {
    let streets = get_combined_streets_by_municipality(code).await?;
    let complete_ids = get_complete_ids(code).await?;
    let split_streets = get_split_streets(code).await?;
    let mut manual_actions = get_manual_actions(code).await?;
    Ok(streets
        .into_iter()
        .filter(|street| !street.is_errored)
        .map(|street| {
            let manual_actions = street
                .id
                .and_then(|id| manual_actions.remove(&id))
                .unwrap_or_default();
            ListedCombinedStreet {
                confirmed: street.id.is_some_and(|id| complete_ids.contains(&id)),
                split_from: street.id.and_then(|id| split_streets.get(&id).cloned()),
                is_confirmed_by_user: manual_actions
                    .iter()
                    .any(|action| action == CONFIRMED_DESCRIPTION),
                manual_actions,
                street,
            }
        })
        .collect())
}

/// Lock the validation session of the municipality `code`. Several municipalities can be selected in the
/// UI, each with its panel, but the socket holds one session: when it is the one of another municipality,
/// or when its load failed, the session of `code` is loaded and replaces it, so that no event reads or
/// changes the streets of another municipality. Fails when the validation of `code` was never started.
async fn lock_session(
    shared: &SharedSession,
    code: i32,
) -> Result<MappedMutexGuard<'_, ValidationSession>> {
    let mut guard = shared.lock().await;
    if !guard.as_ref().is_some_and(|s| s.municipality_code == code) {
        ensure!(
            get_validation_summary(code).await?.is_some(),
            "No street validation started"
        );
        *guard = Some(ValidationSession::load(code).await?);
    }
    MutexGuard::try_map(guard, Option::as_mut).map_err(|_| anyhow!("No street validation started"))
}

async fn with_session<T>(
    shared: &SharedSession,
    code: i32,
    f: impl FnOnce(&ValidationSession) -> Result<T>,
) -> Result<T> {
    f(&*lock_session(shared, code).await?)
}

/// Save the action, then return the updated summary (the street leaves the queue)
async fn apply_action(shared: &SharedSession, request: ActionRequest) -> Result<SessionSummary> {
    let code = request.municipality_code;
    let _municipality = lock_municipality(code).await;
    let mut session = lock_session(shared, code).await?;
    // Road segments of a section, whose discriminator entered by hand is wrong, are attached from its split
    // street: the section is not a street of the session
    let section = match request.action {
        StreetAction::Attach { .. } => get_split_section(code, &request.normalized).await?,
        _ => None,
    };
    let normalized = section
        .as_ref()
        .map_or(request.normalized.as_str(), |section| {
            &section.split_normalized
        });
    let name = match request.action {
        // Once corrected in its source, the name of an errored street is in no source
        StreetAction::UndoError => normalized.to_string(),
        _ => session.street(normalized)?.street.name,
    };
    let data = session.data();
    // An unsplit, unlinked, unconfirmed or no longer errored street is to check again, as a street with road
    // segments attached to another one, for its other road segments: it stays in the lists
    let undone = matches!(
        request.action,
        StreetAction::Unsplit
            | StreetAction::Unlink
            | StreetAction::Unconfirm
            | StreetAction::UndoError
            | StreetAction::Attach { .. }
    );

    match request.action {
        StreetAction::Keep => {
            ensure!(
                !session.has_invalid_parentheses(normalized),
                "Parentheses that are not a known discriminator: correct, ignore or postpone {name}"
            );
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
        StreetAction::IgnoreMunicipality => {
            save_ignored_street(&name, code, Some(DEFAULT_IGNORE_REASON)).await?
        }
        StreetAction::Error { reason } => {
            let reason = reason.as_deref().map(str::trim).filter(|r| !r.is_empty());
            save_errored_street(&name, normalized, code, reason).await?
        }
        StreetAction::Split { sections } => {
            let sections: Vec<(String, Vec<String>, Option<String>)> = sections
                .into_iter()
                .map(|s| (s.discriminator, s.segment_ids, s.qo_normalized))
                .collect();
            data.split(normalized, &sections).await?;
            link_sources(code).await?;
        }
        StreetAction::Attach { target } => {
            let rqrr_name = session
                .street(normalized)?
                .street
                .rqrr_name
                .ok_or_else(|| anyhow!("Not in the RQRR: {normalized}"))?;
            let mut segment_ids =
                get_segment_ids_along_osm_street(code, &rqrr_name, &target).await?;
            if let Some(section) = &section {
                segment_ids.retain(|id| section.segment_ids.contains(id));
            }
            data.attach(
                normalized,
                &target,
                &segment_ids,
                section.as_ref().map(|section| section.id),
            )
            .await?;
            link_sources(code).await?;
        }
        StreetAction::Unsplit => {
            delete_split(code, normalized).await?;
        }
        StreetAction::Unlink => {
            data.unlink(normalized).await?;
        }
        StreetAction::Unconfirm => {
            delete_confirmation(code, normalized).await?;
        }
        StreetAction::UndoError => {
            delete_error(code, normalized).await?;
        }
        StreetAction::Postpone => {}
    }

    refresh_completeness(code).await?;
    if undone {
        session.unpostpone(normalized);
    } else {
        session.postpone(normalized);
    }
    session.reload().await?;
    let summary = session.summary();
    update_validation_summary(code, &summary).await?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::street_validation::session::StreetSummary;
    use std::time::Duration;

    #[test]
    fn test_action_request_deserialization() {
        let request: ActionRequest = serde_json::from_value(serde_json::json!({
            "municipalityCode": 1023,
            "normalized": "chemin des caps",
            "action": "replace",
            "target": "chemin du cap",
            "similarity": [90, 80],
            "viaSearch": false,
        }))
        .unwrap();
        assert_eq!(request.municipality_code, 1023);
        assert_eq!(request.normalized, "chemin des caps");
        assert!(matches!(
            request.action,
            StreetAction::Replace { target, similarity: Some((90, 80)), via_search: false }
                if target == "chemin du cap"
        ));
    }

    #[test]
    fn test_action_request_deserialization_of_searched_street() {
        let request: ActionRequest = serde_json::from_value(serde_json::json!({
            "municipalityCode": 1023,
            "normalized": "chemin des caps",
            "action": "addAlternate",
            "target": "chemin du cap",
            "viaSearch": true,
        }))
        .unwrap();
        assert!(matches!(
            request.action,
            StreetAction::AddAlternate { target, similarity: None, via_search: true }
                if target == "chemin du cap"
        ));
    }

    #[test]
    fn test_still_fully_validated() {
        let street = |name: &str| StreetSummary {
            normalized: name.to_lowercase(),
            name: name.to_string(),
            rqrr_name: None,
            sources: vec!["OSM"],
            has_invalid_parentheses: false,
        };
        let summary = |queue: &[&str], saved_perfect_matches, fully_validated| StartSummary {
            summary: SessionSummary {
                municipality_code: 1023,
                perfect_matches_to_save: 0,
                osm_mismatched: vec![],
                to_check: vec![],
                osm_without_discriminator: vec![],
                queue: Vec::from_iter(queue.iter().map(|name| street(name))),
                fully_validated,
            },
            saved_perfect_matches,
        };
        // (description, summary saved before, streets and perfect matches of the new one, expected)
        let cases = [
            (
                "same streets",
                summary(&["Rue A"], 0, true),
                (["Rue A"], 0),
                true,
            ),
            (
                "same streets, perfect matches saved by the whole validation",
                summary(&["Rue A"], 12, true),
                (["Rue A"], 0),
                true,
            ),
            (
                "not fully validated before",
                summary(&["Rue A"], 0, false),
                (["Rue A"], 0),
                false,
            ),
            (
                "another street",
                summary(&["Rue A"], 0, true),
                (["Rue B"], 0),
                false,
            ),
            (
                "street missing before",
                summary(&[], 0, true),
                (["Rue A"], 0),
                false,
            ),
            (
                "perfect match saved",
                summary(&["Rue A"], 0, true),
                (["Rue A"], 1),
                false,
            ),
        ];
        for (description, previous, (queue, saved_perfect_matches), expected) in cases {
            let current = summary(&queue, saved_perfect_matches, false)
                .still_fully_validated(serde_json::to_value(previous).unwrap())
                .unwrap();
            assert_eq!(current.summary.fully_validated, expected, "{description}");
            assert_eq!(
                current.saved_perfect_matches, saved_perfect_matches,
                "{description}"
            );
        }
    }

    #[tokio::test]
    async fn test_lock_municipality() {
        // Codes of no municipality, not to wait for another test
        let (code, other_code) = (-1, -2);
        let waiting =
            |code| tokio::time::timeout(Duration::from_millis(20), lock_municipality(code));
        let held = lock_municipality(code).await;
        assert!(waiting(code).await.is_err(), "same municipality waits");
        assert!(waiting(other_code).await.is_ok(), "another one does not");
        drop(held);
        assert!(waiting(code).await.is_ok(), "free once released");

        // The lock of an aborted task is released
        let task = tokio::spawn(async move {
            let _held = lock_municipality(code).await;
            std::future::pending::<()>().await;
        });
        tokio::task::yield_now().await;
        assert!(waiting(code).await.is_err(), "held by the task");
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(waiting(code).await.is_ok(), "free once the task is aborted");
    }

    #[tokio::test]
    async fn test_abort_other_municipality() {
        // (municipality of the running task, municipality asked, whether the task is aborted)
        let cases = [(65005, 1042, true), (1042, 1042, false)];
        for (running_code, code, aborted) in cases {
            let running = RunningTask::default();
            let task = tokio::spawn(std::future::pending::<()>());
            track(&running, running_code, task.abort_handle());
            abort_other_municipality(&running, code);
            tokio::task::yield_now().await;
            assert_eq!(task.is_finished(), aborted, "{running_code} {code}");
            assert_eq!(
                running.lock().unwrap().is_none(),
                aborted,
                "{running_code} {code}"
            );
            task.abort();
        }
    }
}
