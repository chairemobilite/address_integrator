//! Decisions taken by hand in the address validation on the source addresses not combined automatically (see
//! `matched_addresses`): a property registry address postponed, or a RQA address whose civic suffix is
//! invalid (see `corrected_units`) put in the unit or the suffix, or postponed. An ignored address is ignored in
//! every source, not only on its source address (see `matched_addresses::ignore_address`). A postponed address is to
//! validate again later, e.g. under construction or not yet in the official data: once its source changes, or after
//! a year (see `decision_versions`). The property registry address of
//! a combined address can have its OSM address accepted: the point of its unit is to correct in the corrected
//! property registry of the Chaire Mobilité (see `pr_reports`), or its RQA address accepted when the point of its unit
//! is on the wrong lot. A civic number of a property registry range missing
//! in the RQA can be kept as a combined address, and is reported. Any address can also be
//! reported: its correction is to report to the RQA, and only reported corrections are exported (see
//! `rqa::reports`). The error of a property registry address can be reported to the MAMH the same way (see
//! `mamh_reports`). The OSM address of a combined address can be accepted as it is, whatever its differences
//! with the combined address, until it changes in OSM (see `AddressAction::ForceOsm`).

use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::decision_versions::{osm_version_sql, revalidate_sql, source_version_sql};
use crate::db::combined::matched_addresses::{ignore_address, unignore_address, OsmAfterIgnore};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::property_registry::nearby_streets::forget_nearby_streets;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Decision on a source address (`action` enum of the decisions table)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum AddressAction {
    /// Not to combine: its civic number is ignored on its street in every source, apart from the decisions on the
    /// source addresses (see `matched_addresses::ignore_address`)
    Ignore,
    /// To validate again later
    Postpone,
    /// Invalid RQA civic suffix which is the unit
    Unit,
    /// Invalid RQA civic suffix which is a civic suffix
    Suffix,
    /// The OSM address (`accepted_osm_id`) of a combined address is on the right point, the point of its property
    /// registry unit is to correct in the corrected property registry of the Chaire Mobilité; kept with the other
    /// action, which the address can need to be combined (e.g. `AddressAction::AcceptOutOfSequence`)
    AcceptOsmButUpdatePr,
    /// A property registry address missing in the RQA kept as a combined address, reported to the RQA: a civic
    /// number of a civic number range (see `matched_addresses::RangeSummary`), or an address the RQA lacks (see
    /// `matched_addresses::Unmatched::NotInRqa`), e.g. seen on the imagery and added in OSM, or whose civic number
    /// the RQA has for another unit only (see `matched_addresses::Unmatched::RqaOfOtherUnit`)
    Keep,
    /// The RQA address (`accepted_rqa_id`) of a property registry address whose unit point is on the wrong lot (see
    /// `matched_addresses::Unmatched::PrOnOtherStreet`) is on the right point, the point of its unit is to correct in
    /// the corrected property registry of the Chaire Mobilité
    AcceptRqa,
    /// The RQA address (`accepted_rqa_id`) with the same civic number on another street name is the RQA address of
    /// a property registry address missing in the RQA on its street (see `matched_addresses::Unmatched::NotInRqa`):
    /// combined on the RQA street name, the street name being wrong in the property registry (e.g. Chemin MARCONI
    /// for Chemin du Marconi)
    AcceptRqaStreet,
    /// A RQA address without property registry address is combined at its RQA point, without the property registry
    /// as source (see `matched_addresses::PrAddress::from_rqa`)
    AcceptWithoutPr,
    /// A property registry address whose civic number is out of the sequence of its street (see
    /// `matched_addresses::Unmatched::CivicOutOfSequence`) is right after all: combined
    AcceptOutOfSequence,
    /// Correction to report to the RQA (`report` column of the decisions table), kept with the other action
    Report,
    /// Error of a property registry address (street name, civic number or point), or RQA address the property
    /// registry lacks, to report to the MAMH, which produces the property registry (`report_mamh` column of the
    /// decisions table), kept with the other action
    ReportMamh,
    /// The OSM address (`forced_osm_id`) of a combined address is accepted as it is, whatever its differences with
    /// the combined address (point, address tags, section of the street), e.g. an `addr:city` checked by hand for
    /// an address without RQA postal code; kept with the other action, until the OSM address changes (see
    /// `decision_versions`), except by the tags added from the address validation (see
    /// `update_forced_osm_versions`). Its missing address tags with a known value are still to add. The decision of
    /// a combined address with a civic suffix of the RQA (see `matched_addresses::RqaSuffix`) is on its RQA address,
    /// the other ones on their property registry address.
    ForceOsm,
    /// Free text (`note` column of the decisions table), kept with the other action: the address stays to validate
    Note,
    /// A RQA address which has no postal code of Canada Post, e.g. a station, whatever the RQA has (`no_postal_code` column
    /// of the decisions table): its `addr:postcode` is neither added nor expected in OSM. Kept with the other action.
    NoPostalCode,
    /// The OSM address is at the right place, even far from the point of its unit, e.g. one of several addresses of the unit,
    /// or several times in OSM (`osm_place_confirmed` column of the decisions table): it is no longer to correct, but its
    /// tags are still checked. Unlike with `AddressAction::AcceptOsmButUpdatePr`, the point of the unit is not to correct.
    /// Kept with the other action.
    ConfirmOsmPlace,
}

/// OSM address accepted as it is by hand (see `AddressAction::ForceOsm`)
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ForcedOsm {
    /// OSM id, e.g. `node/123`
    pub osm_id: String,
    /// Version of the OSM address when it was accepted (see `decision_versions::osm_version_sql`)
    pub version: String,
}

/// Decision saved on a source address: its action, whether it is reported (see `AddressAction::Report`) and
/// its optional reason
#[derive(Debug, Clone, Serialize)]
pub struct SavedDecision {
    pub action: Option<AddressAction>,
    pub report: bool,
    /// Error of the property registry address to report to the MAMH (see `AddressAction::ReportMamh`)
    pub report_mamh: bool,
    /// Reason of the action
    pub reason: Option<String>,
    /// Reason of the report to the RQA
    pub report_reason: Option<String>,
    /// Reason of the report to the MAMH
    pub report_mamh_reason: Option<String>,
    /// OSM id of the OSM address whose point is accepted (see `AddressAction::AcceptOsmButUpdatePr`)
    pub accepted_osm_id: Option<String>,
    /// Reason of the accepted point of the OSM address
    pub accepted_osm_reason: Option<String>,
    /// `identifiant_unique_adresse` of the accepted RQA address, with `AddressAction::AcceptRqa` and
    /// `AddressAction::AcceptRqaStreet` only
    pub accepted_rqa_id: Option<String>,
    /// OSM address accepted as it is (see `AddressAction::ForceOsm`)
    pub forced_osm: Option<ForcedOsm>,
    /// Reason of the OSM address accepted as it is
    pub forced_osm_reason: Option<String>,
    /// Whether its OSM address is at the right place (see `AddressAction::ConfirmOsmPlace`)
    pub osm_place_confirmed: bool,
    /// Postponed address whose source changed since, or postponed for a year (see `decision_versions`), to validate again: its action is
    /// none, its reason kept
    pub revalidate: bool,
    /// (longitude, latitude) of the point of its unit moved by hand on a copy of the property registry (see
    /// `move_pr_address`), none for an address to validate again
    pub moved: Option<(f64, f64)>,
}

/// Property registry address, identified by its unit, civic number and street name in the property registry
#[derive(Debug, Deserialize)]
pub struct PrAddressKey {
    pub id_provinc: String,
    pub numero: i32,
    /// Property registry street name
    pub odonyme: String,
}

/// Source address of a decision
#[derive(Debug, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum DecidedAddress {
    Pr(PrAddressKey),
    Rqa { identifiant_unique_adresse: String },
}

/// Decision with its optional reason, by (`id_provinc`, civic number, street name) of the property registry
/// addresses
pub type PrAddressDecisions = HashMap<(String, i32, String), SavedDecision>;

impl DecidedAddress {
    /// Source, id, and for a property registry address its civic number and street name (a RQA id is unique)
    fn key(&self) -> (&'static str, &str, Option<i32>, Option<&str>) {
        match self {
            DecidedAddress::Pr(pr) => ("pr", &pr.id_provinc, Some(pr.numero), Some(&pr.odonyme)),
            DecidedAddress::Rqa {
                identifiant_unique_adresse,
            } => ("rqa", identifiant_unique_adresse, None, None),
        }
    }
}

/// Save the decision on a source address with an optional reason, replacing the previous action and its reason
/// (the reason of an action saved again without one is kept); a report (to the RQA or the MAMH), the accepted point
/// of an OSM address (see `AddressAction::AcceptOsmButUpdatePr`) or an OSM address accepted as it is (with its
/// version, see `AddressAction::ForceOsm`) is added to the previous action, and a kept address is reported to the
/// RQA, until another action replaces the kept one. The reason given with one of them is its own, kept apart from the one
/// of the action, as are the ones of an address without postal code and of a confirmed place, and the text of a note. The version of the source address is saved with the action (see
/// `decision_versions`). A property registry address can only have a note, be ignored, postponed, reported (to the RQA or
/// the MAMH), kept, accepted out of sequence, or have its OSM or RQA address accepted or its place in OSM confirmed.
/// An ignored address is saved apart, for every source (see `ignore_address`); any other action than a report, a note,
/// an address without postal code, a confirmed place or an accepted OSM address (its point, or as it is) replaces it: the address is no longer ignored.
///
/// * `address` - Source address
/// * `action` - Decision
/// * `reason` - Optional reason, or text of the note, which is required
/// * `accepted_osm_id` - OSM id of the accepted OSM address, required with `AddressAction::AcceptOsmButUpdatePr`
///   and `AddressAction::ForceOsm` only
/// * `accepted_rqa_id` - Id of the accepted RQA address, required with `AddressAction::AcceptRqa` only
pub async fn decide_address(
    address: &DecidedAddress,
    action: AddressAction,
    reason: Option<&str>,
    accepted_osm_id: Option<&str>,
    accepted_rqa_id: Option<&str>,
) -> Result<()> {
    ensure!(
        matches!(
            action,
            AddressAction::AcceptOsmButUpdatePr | AddressAction::ForceOsm
        ) == accepted_osm_id.is_some(),
        "The accepted OSM id is required with the accept_osm_but_update_pr and force_osm decisions only"
    );
    ensure!(
        matches!(
            action,
            AddressAction::AcceptRqa | AddressAction::AcceptRqaStreet
        ) == accepted_rqa_id.is_some(),
        "The accepted RQA id is required with the accept_rqa and accept_rqa_street decisions only"
    );
    if action == AddressAction::Ignore {
        return ignore_address(address, reason, OsmAfterIgnore::Kept).await;
    }
    // Civic number, street name and municipality code of the address, from its source table
    let select = match address {
        DecidedAddress::Pr(_) => {
            ensure!(
                matches!(
                    action,
                    AddressAction::Postpone
                        | AddressAction::Report
                        | AddressAction::AcceptOsmButUpdatePr
                        | AddressAction::Keep
                        | AddressAction::AcceptRqa
                        | AddressAction::AcceptRqaStreet
                        | AddressAction::AcceptOutOfSequence
                        | AddressAction::ReportMamh
                        | AddressAction::ForceOsm
                        | AddressAction::Note
                        | AddressAction::ConfirmOsmPlace
                ),
                "A property registry address can only have a note, be ignored, postponed, reported (to the RQA or the \
                 MAMH), kept, accepted out of sequence, or have its OSM or RQA address accepted or its place in OSM \
                 confirmed"
            );
            format!(
                "SELECT $3::int, $4::text, code_int FROM {} WHERE id_provinc = $2",
                get_full_property_registry_table()
            )
        }
        DecidedAddress::Rqa { .. } => {
            format!(
                "SELECT numero_municipal, odonyme_recompose_normal, municipality_code FROM {} \
             WHERE identifiant_unique_adresse = $2 AND NOT {}",
                get_full_rqa_table(),
                is_ended_sql("date_fin")
            )
        }
    };
    let (source, id, civic, name) = address.key();
    if let DecidedAddress::Rqa { .. } = address {
        delete_outdated_rqa_decisions(id).await?;
    }
    // The OSM address accepted as it is goes in its own columns, with its version: none when it is not in OSM,
    // the decision is then not saved
    let saved = sqlx::query(&format!(
        r#"
        INSERT INTO {table} AS t
            (source, source_id, civic_number, source_street_name, municipality_code, action, report, report_mamh,
             reason, report_reason, report_mamh_reason, forced_osm_reason, accepted_osm_reason, accepted_osm_id,
             accepted_rqa_id, source_version, forced_osm_id, forced_osm_version, note, postponed_at,
             no_postal_code, no_postal_code_reason, osm_place_confirmed, osm_place_confirmed_reason)
        SELECT $1, $2, s.*,
            CASE WHEN $5 IN {kept_apart} THEN NULL ELSE $5 END,
            $5 IN ('report', 'keep'), $5 = 'report_mamh',
            CASE WHEN $5 NOT IN {kept_apart} THEN NULLIF(TRIM($6), '') END,
            CASE WHEN $5 = 'report' THEN NULLIF(TRIM($6), '') END,
            CASE WHEN $5 = 'report_mamh' THEN NULLIF(TRIM($6), '') END,
            CASE WHEN $5 = 'force_osm' THEN NULLIF(TRIM($6), '') END,
            CASE WHEN $5 = 'accept_osm_but_update_pr' THEN NULLIF(TRIM($6), '') END,
            CASE WHEN $5 = 'accept_osm_but_update_pr' THEN $7 END, $8, {version}, o.osm_id, o.version,
            CASE WHEN $5 = 'note' THEN NULLIF(TRIM($6), '') END,
            CASE WHEN $5 = 'postpone' THEN now() END,
            $5 = 'no_postal_code', CASE WHEN $5 = 'no_postal_code' THEN NULLIF(TRIM($6), '') END,
            $5 = 'confirm_osm_place', CASE WHEN $5 = 'confirm_osm_place' THEN NULLIF(TRIM($6), '') END
        FROM ({select}) s
        LEFT JOIN LATERAL (SELECT a.osm_id, {osm_version} AS version FROM {osm} a
            WHERE $5 = 'force_osm' AND a.osm_id = $7 LIMIT 1) o ON true
        WHERE $5 <> 'force_osm' OR o.osm_id IS NOT NULL
        ON CONFLICT (source, source_id, civic_number, source_street_name) DO UPDATE
        SET action = COALESCE(EXCLUDED.action, t.action),
            accepted_osm_id = COALESCE(EXCLUDED.accepted_osm_id, t.accepted_osm_id),
            accepted_osm_reason = COALESCE(EXCLUDED.accepted_osm_reason, t.accepted_osm_reason),
            accepted_rqa_id = CASE WHEN EXCLUDED.action IS NULL THEN t.accepted_rqa_id
                ELSE EXCLUDED.accepted_rqa_id END,
            source_version = CASE WHEN EXCLUDED.action IS NULL THEN t.source_version
                ELSE EXCLUDED.source_version END,
            report = CASE WHEN t.action = 'keep' AND EXCLUDED.action <> 'keep' THEN EXCLUDED.report
                ELSE t.report OR EXCLUDED.report END,
            report_mamh = t.report_mamh OR EXCLUDED.report_mamh,
            reason = CASE WHEN EXCLUDED.action IS NULL THEN t.reason
                WHEN EXCLUDED.action IS DISTINCT FROM t.action THEN EXCLUDED.reason
                ELSE COALESCE(EXCLUDED.reason, t.reason) END,
            forced_osm_reason = COALESCE(EXCLUDED.forced_osm_reason, t.forced_osm_reason),
            report_reason = CASE WHEN t.action = 'keep' AND EXCLUDED.action <> 'keep' THEN EXCLUDED.report_reason
                ELSE COALESCE(EXCLUDED.report_reason, t.report_reason) END,
            report_mamh_reason = COALESCE(EXCLUDED.report_mamh_reason, t.report_mamh_reason),
            forced_osm_id = COALESCE(EXCLUDED.forced_osm_id, t.forced_osm_id),
            forced_osm_version = CASE WHEN EXCLUDED.forced_osm_id IS NULL THEN t.forced_osm_version
                ELSE EXCLUDED.forced_osm_version END,
            note = COALESCE(EXCLUDED.note, t.note),
            postponed_at = CASE WHEN EXCLUDED.action IS NULL THEN t.postponed_at
                ELSE EXCLUDED.postponed_at END,
            no_postal_code = t.no_postal_code OR EXCLUDED.no_postal_code,
            no_postal_code_reason = COALESCE(EXCLUDED.no_postal_code_reason, t.no_postal_code_reason),
            osm_place_confirmed = t.osm_place_confirmed OR EXCLUDED.osm_place_confirmed,
            osm_place_confirmed_reason =
                COALESCE(EXCLUDED.osm_place_confirmed_reason, t.osm_place_confirmed_reason)
        "#,
        table = get_full_combined_address_decisions_table(),
        kept_apart = KEPT_APART_SQL,
        version = source_version_sql("$1::text", "$2::text"),
        osm_version = osm_version_sql("a"),
        osm = get_full_osm_addresses_table(),
    ))
    .bind(source)
    .bind(id)
    .bind(civic)
    .bind(name)
    .bind(action)
    .bind(reason)
    .bind(accepted_osm_id)
    .bind(accepted_rqa_id)
    .execute(&get_shared_pool().await)
    .await?;
    ensure!(saved.rows_affected() == 1, "Address not found");
    if !matches!(
        action,
        AddressAction::Report
            | AddressAction::ReportMamh
            | AddressAction::ForceOsm
            | AddressAction::AcceptOsmButUpdatePr
            | AddressAction::Note
            | AddressAction::NoPostalCode
            | AddressAction::ConfirmOsmPlace
    ) {
        unignore_address(address).await?;
    }
    Ok(())
}

/// Delete the decisions on a RQA address saved with a civic number or a street name it no longer has: a decision
/// is saved with those of its address, which the RQA can change in a new version without changing its id. A new
/// decision would then be a second one on this id, which the address validation reads as the only one (see
/// `matched_addresses::rqa`).
///
/// * `id` - `identifiant_unique_adresse` of the RQA address
async fn delete_outdated_rqa_decisions(id: &str) -> Result<()> {
    sqlx::query(&format!(
        "DELETE FROM {} d USING {} a WHERE d.source = 'rqa' AND d.source_id = $1 \
         AND a.identifiant_unique_adresse = $1 AND NOT {} \
         AND (d.civic_number, d.source_street_name) \
             IS DISTINCT FROM (a.numero_municipal, a.odonyme_recompose_normal)",
        get_full_combined_address_decisions_table(),
        get_full_rqa_table(),
        is_ended_sql("a.date_fin")
    ))
    .bind(id)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// Fail when a moved point is not a point in WGS84 degrees
pub(crate) fn ensure_point((lon, lat): (f64, f64)) -> Result<()> {
    ensure!(
        (-180.0..=180.0).contains(&lon) && (-90.0..=90.0).contains(&lat),
        "Invalid moved point: {lon}, {lat}"
    );
    Ok(())
}

/// Save the point of the unit of a property registry address moved by hand on its door. In the reference property
/// registry (see `property_registry::connection::is_reference`), the point of the unit is corrected, with
/// `geog_changed_entrance_aligned`: all its addresses move, and the previous point is not kept (the original
/// property registry has it). In a copy, nothing is written in the property registry, which would differ from
/// the reference: the point is saved in the decisions table (`moved_geog`), with the version of the unit (see
/// `decision_versions`); the unit is on it in the address validation (see `matched_addresses`), and it is one of
/// the corrections to apply to the reference (see `pr_reports`).
///
/// * `address` - Property registry address
/// * `building_units` - `id_provinc` of the other units of its building with the same address, moved with it (see
///   `merge_building_units`)
/// * `(lon, lat)` - Moved point, in WGS84 degrees
/// * `reference` - Whether the property registry read is the reference one
pub async fn move_pr_address(
    address: &PrAddressKey,
    building_units: &[String],
    (lon, lat): (f64, f64),
    reference: bool,
) -> Result<()> {
    ensure_point((lon, lat))?;
    let sql = if reference {
        format!(
            "UPDATE {} SET geog = ST_Point($2, $3, 4326)::geography, geog_changed_entrance_aligned = true \
             WHERE id_provinc = ANY($1::text[]) AND $4::int IS NOT NULL AND $5::text IS NOT NULL",
            get_full_property_registry_table()
        )
    } else {
        format!(
            "INSERT INTO {table} AS t (source, source_id, civic_number, source_street_name, municipality_code, \
             moved_geog, source_version) \
             SELECT 'pr', u.id_provinc, $4, $5, u.code_int, ST_Point($2, $3, 4326)::geography, {version} \
             FROM {units} u WHERE u.id_provinc = ANY($1::text[]) \
             ON CONFLICT (source, source_id, civic_number, source_street_name) DO UPDATE \
             SET moved_geog = EXCLUDED.moved_geog, source_version = EXCLUDED.source_version",
            table = get_full_combined_address_decisions_table(),
            units = get_full_property_registry_table(),
            version = source_version_sql("'pr'", "u.id_provinc"),
        )
    };
    let ids: Vec<&String> = std::iter::once(&address.id_provinc)
        .chain(building_units)
        .collect();
    let mut transaction = get_shared_pool().await.begin().await?;
    let saved = sqlx::query(&sql)
        .bind(&ids)
        .bind(lon)
        .bind(lat)
        .bind(address.numero)
        .bind(&address.odonyme)
        .execute(&mut *transaction)
        .await?;
    ensure!(
        saved.rows_affected() == ids.len() as u64,
        "Property registry unit not found"
    );
    transaction.commit().await?;
    if reference {
        // The point of the unit changed: the streets near it are to search again
        forget_nearby_streets();
    }
    Ok(())
}

/// Save the point of a current RQA address moved by hand on its door (`moved_geog` of the decisions table): the
/// points of the RQA are not on the doors, unlike those of the property registry units. The address is combined on
/// this point until it is in OSM (see `matched_addresses`), and its node to add in OSM is on it. The version of the
/// RQA address is saved with the point (see `decision_versions`): the address is to validate again once the RQA
/// changes it. The other action and the reports of the address are kept. An accepted address is no longer
/// ignored (see `unignore_address`), as with any other action.
///
/// * `id` - `identifiant_unique_adresse` of the RQA address
/// * `(lon, lat)` - Moved point, in WGS84 degrees
/// * `accept` - Whether the address is also accepted without property registry address (see
///   `AddressAction::AcceptWithoutPr`): a RQA address without property registry address is accepted by its move
pub async fn move_rqa_address(id: &str, (lon, lat): (f64, f64), accept: bool) -> Result<()> {
    ensure_point((lon, lat))?;
    delete_outdated_rqa_decisions(id).await?;
    let saved = sqlx::query(&format!(
        "INSERT INTO {table} AS t (source, source_id, civic_number, source_street_name, municipality_code, \
         action, moved_geog, source_version) \
         SELECT 'rqa', $1, numero_municipal, odonyme_recompose_normal, municipality_code, $4, \
         ST_Point($2, $3, 4326)::geography, {version} FROM {rqa} \
         WHERE identifiant_unique_adresse = $1 AND NOT {ended} \
         ON CONFLICT (source, source_id, civic_number, source_street_name) DO UPDATE \
         SET action = COALESCE(EXCLUDED.action, t.action), moved_geog = EXCLUDED.moved_geog, \
         source_version = EXCLUDED.source_version",
        table = get_full_combined_address_decisions_table(),
        rqa = get_full_rqa_table(),
        ended = is_ended_sql("date_fin"),
        version = source_version_sql("'rqa'", "$1::text"),
    ))
    .bind(id)
    .bind(lon)
    .bind(lat)
    .bind(accept.then_some(AddressAction::AcceptWithoutPr))
    .execute(&get_shared_pool().await)
    .await?;
    ensure!(saved.rows_affected() == 1, "Address not found");
    if accept {
        unignore_address(&DecidedAddress::Rqa {
            identifiant_unique_adresse: id.to_string(),
        })
        .await?;
    }
    Ok(())
}

/// SQL list of the decisions saved apart from the action, in their own columns
const KEPT_APART_SQL: &str =
    "('report', 'report_mamh', 'force_osm', 'accept_osm_but_update_pr', 'note', \
     'no_postal_code', 'confirm_osm_place')";

/// SQL condition of the decisions on a source address: its source `$1`, id `$2`, and for a property registry
/// address its civic number `$3` and street name `$4` (see `DecidedAddress::key`)
const DECIDED_ADDRESS_SQL: &str = "source = $1 AND source_id = $2 \
     AND ($3::int IS NULL OR civic_number = $3) AND ($4::text IS NULL OR source_street_name = $4)";

/// Delete the decision on a source address, which is no longer ignored either (see `unignore_address`)
pub async fn delete_address_decision(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    sqlx::query(&format!(
        "DELETE FROM {} WHERE {DECIDED_ADDRESS_SQL}",
        get_full_combined_address_decisions_table()
    ))
    .bind(source)
    .bind(id)
    .bind(civic)
    .bind(name)
    .execute(&get_shared_pool().await)
    .await?;
    unignore_address(address).await
}

/// Remove the action of the decision on a source address, with its reason, replaced by another one saved apart
/// (see `ignore_address`): its reports, its moved point and its accepted OSM address (its point, or as it is) are
/// kept, a decision without them is deleted. The report to the RQA of a kept address (see `AddressAction::Keep`)
/// is removed with its reason: the address is reported because it is kept.
pub(in crate::db::combined) async fn clear_address_action(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "UPDATE {table} SET report = false, report_reason = NULL \
             WHERE {DECIDED_ADDRESS_SQL} AND action = 'keep'"
        ),
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} \
             AND NOT report AND NOT report_mamh AND moved_geog IS NULL AND forced_osm_id IS NULL \
             AND accepted_osm_id IS NULL AND note IS NULL AND NOT no_postal_code \
             AND NOT osm_place_confirmed"
        ),
        format!(
            "UPDATE {table} SET action = NULL, reason = NULL, accepted_rqa_id = NULL \
             WHERE {DECIDED_ADDRESS_SQL}"
        ),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// No longer accept as it is the OSM address of a source address (see `AddressAction::ForceOsm`): its reason is
/// removed, its action, its reports, its moved point and the accepted point of its OSM address are kept, a decision
/// without them is deleted
pub async fn unforce_osm_address(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} \
             AND action IS NULL AND NOT report AND NOT report_mamh AND moved_geog IS NULL \
             AND accepted_osm_id IS NULL AND note IS NULL AND NOT no_postal_code \
             AND NOT osm_place_confirmed"
        ),
        format!(
            "UPDATE {table} SET forced_osm_id = NULL, forced_osm_version = NULL, forced_osm_reason = NULL \
             WHERE {DECIDED_ADDRESS_SQL}"
        ),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// OSM addresses among `osm_ids` accepted as they are by hand (see `AddressAction::ForceOsm`) and unchanged in OSM
/// since
pub async fn unchanged_forced_osm(osm_ids: &[String]) -> Result<Vec<ForcedOsm>> {
    let rows: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT DISTINCT d.forced_osm_id, d.forced_osm_version FROM {} d JOIN {} a ON a.osm_id = d.forced_osm_id \
         WHERE d.forced_osm_id IN (SELECT unnest($1::text[])) AND d.forced_osm_version = {}",
        get_full_combined_address_decisions_table(),
        get_full_osm_addresses_table(),
        osm_version_sql("a")
    ))
    .bind(osm_ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(osm_id, version)| ForcedOsm { osm_id, version })
        .collect())
}

/// Keep OSM addresses accepted as they are by hand once missing tags were added to them from the address
/// validation: the decisions get their new version
///
/// * `forced` - The accepted OSM addresses, with their version before (see `unchanged_forced_osm`)
pub async fn update_forced_osm_versions(forced: &[ForcedOsm]) -> Result<()> {
    let osm_ids: Vec<&str> = forced.iter().map(|osm| osm.osm_id.as_str()).collect();
    let versions: Vec<&str> = forced.iter().map(|osm| osm.version.as_str()).collect();
    sqlx::query(&format!(
        "UPDATE {} d SET forced_osm_version = {} \
         FROM unnest($1::text[], $2::text[]) AS t(osm_id, version) \
         WHERE d.forced_osm_id = t.osm_id AND d.forced_osm_version = t.version",
        get_full_combined_address_decisions_table(),
        osm_version_sql("t")
    ))
    .bind(&osm_ids)
    .bind(&versions)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// No longer accept the point of the OSM address of a source address (see `AddressAction::AcceptOsmButUpdatePr`):
/// its reason is removed, its action, its reports, its moved point and its OSM address accepted as it is are kept, a
/// decision without them is deleted
pub async fn unaccept_osm_address(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} \
             AND action IS NULL AND NOT report AND NOT report_mamh AND moved_geog IS NULL \
             AND forced_osm_id IS NULL AND note IS NULL AND NOT no_postal_code \
             AND NOT osm_place_confirmed"
        ),
        format!(
            "UPDATE {table} SET accepted_osm_id = NULL, accepted_osm_reason = NULL \
             WHERE {DECIDED_ADDRESS_SQL}"
        ),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// Cancel the action of the decision on a source address, ignored or not: its reports, its moved point and its
/// accepted OSM address are kept, except the report to the RQA of a kept address (see `clear_address_action`)
pub async fn undo_address_action(address: &DecidedAddress) -> Result<()> {
    clear_address_action(address).await?;
    unignore_address(address).await
}

/// No longer report a source address to the RQA or to the MAMH: the reason of the report is removed, its action, its
/// other report, its moved point and its accepted OSM address (its point, or as it is) are kept, a decision without
/// them is deleted
///
/// * `address` - Source address
/// * `report` - `AddressAction::Report` (to the RQA) or `AddressAction::ReportMamh`
pub async fn undo_address_report(address: &DecidedAddress, report: AddressAction) -> Result<()> {
    let (flag, other_flag) = match report {
        AddressAction::Report => ("report", "report_mamh"),
        AddressAction::ReportMamh => ("report_mamh", "report"),
        _ => bail!("Not a report: {report:?}"),
    };
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} AND action IS NULL AND NOT {other_flag} \
             AND moved_geog IS NULL AND forced_osm_id IS NULL AND accepted_osm_id IS NULL AND note IS NULL AND NOT no_postal_code \
             AND NOT osm_place_confirmed"
        ),
        format!(
            "UPDATE {table} SET {flag} = false, {flag}_reason = NULL WHERE {DECIDED_ADDRESS_SQL}"
        ),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// Remove the note on a source address (see `AddressAction::Note`): its decision is kept, a note alone is deleted
pub async fn remove_address_note(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} \
             AND action IS NULL AND NOT report AND NOT report_mamh AND moved_geog IS NULL \
             AND forced_osm_id IS NULL AND accepted_osm_id IS NULL AND NOT no_postal_code \
             AND NOT osm_place_confirmed"
        ),
        format!("UPDATE {table} SET note = NULL WHERE {DECIDED_ADDRESS_SQL}"),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// A RQA address has a postal code again (see `AddressAction::NoPostalCode`): the reason is removed, its decision is
/// kept, a decision without anything else is deleted
pub async fn undo_no_postal_code(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} \
             AND action IS NULL AND NOT report AND NOT report_mamh AND moved_geog IS NULL \
             AND forced_osm_id IS NULL AND accepted_osm_id IS NULL AND note IS NULL \
             AND NOT osm_place_confirmed"
        ),
        format!(
            "UPDATE {table} SET no_postal_code = false, no_postal_code_reason = NULL \
             WHERE {DECIDED_ADDRESS_SQL}"
        ),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// The place of the OSM address of a source address is no longer confirmed (see `AddressAction::ConfirmOsmPlace`): the
/// reason is removed, its decision is kept, a decision without anything else is deleted
pub async fn unconfirm_osm_place(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    let table = get_full_combined_address_decisions_table();
    for sql in [
        format!(
            "DELETE FROM {table} WHERE {DECIDED_ADDRESS_SQL} \
             AND action IS NULL AND NOT report AND NOT report_mamh AND moved_geog IS NULL \
             AND forced_osm_id IS NULL AND accepted_osm_id IS NULL AND note IS NULL AND NOT no_postal_code"
        ),
        format!(
            "UPDATE {table} SET osm_place_confirmed = false, osm_place_confirmed_reason = NULL \
             WHERE {DECIDED_ADDRESS_SQL}"
        ),
    ] {
        sqlx::query(&sql)
            .bind(source)
            .bind(id)
            .bind(civic)
            .bind(name)
            .execute(&get_shared_pool().await)
            .await?;
    }
    Ok(())
}

/// Decisions on the property registry addresses of the municipality, without the action of the postponed addresses
/// to validate again (see `SavedDecision::revalidate`)
pub async fn get_pr_address_decisions(municipality_code: i32) -> Result<PrAddressDecisions> {
    let rows = sqlx::query(&format!(
        "SELECT source_id, civic_number, source_street_name, action::text AS action, report, report_mamh, reason, \
         report_reason, report_mamh_reason, accepted_osm_id, accepted_rqa_id, {revalidate} AS revalidate, \
         ST_X(moved_geog::geometry) AS moved_lon, ST_Y(moved_geog::geometry) AS moved_lat, forced_osm_id, \
         forced_osm_version, forced_osm_reason, accepted_osm_reason, osm_place_confirmed FROM {table} d \
         WHERE source = 'pr' AND municipality_code = $1",
        revalidate = revalidate_sql("d"),
        table = get_full_combined_address_decisions_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let revalidate: bool = r.get("revalidate");
            (
                (
                    r.get("source_id"),
                    r.get("civic_number"),
                    r.get("source_street_name"),
                ),
                SavedDecision {
                    action: r
                        .get::<Option<AddressAction>, _>("action")
                        .filter(|_| !revalidate),
                    revalidate,
                    report: r.get("report"),
                    report_mamh: r.get("report_mamh"),
                    reason: r.get("reason"),
                    report_reason: r.get("report_reason"),
                    report_mamh_reason: r.get("report_mamh_reason"),
                    accepted_osm_id: r.get("accepted_osm_id"),
                    accepted_osm_reason: r.get("accepted_osm_reason"),
                    accepted_rqa_id: r.get("accepted_rqa_id"),
                    forced_osm: r
                        .get::<Option<String>, _>("forced_osm_id")
                        .zip(r.get::<Option<String>, _>("forced_osm_version"))
                        .map(|(osm_id, version)| ForcedOsm { osm_id, version }),
                    forced_osm_reason: r.get("forced_osm_reason"),
                    osm_place_confirmed: r.get("osm_place_confirmed"),
                    moved: r
                        .get::<Option<f64>, _>("moved_lon")
                        .zip(r.get::<Option<f64>, _>("moved_lat"))
                        .filter(|_| !revalidate),
                },
            )
        })
        .collect())
}
