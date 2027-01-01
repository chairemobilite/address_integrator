//! Decisions on the addresses of a door, from its panel in the map editor: to validate them again later, e.g. a building
//! probably demolished, to ignore them, to report them to the RQA or to the MAMH, or a note. They are the ones of the address validation
//! (see `address_decisions`), taken on all the addresses of the door.

use std::collections::HashMap;

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

use super::civics::unit_street_sql;
use super::ignored::{ignored_rqa_addresses, ignored_units};
use super::points::ensure_reference;
use crate::db::combined::address_decisions::{
    decide_address, remove_address_note, unconfirm_osm_place, undo_address_action,
    undo_address_report, undo_no_postal_code, AddressAction, DecidedAddress, PrAddressKey,
};
use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::decision_versions::revalidate_sql;
use crate::db::combined::matched_addresses::{ignore_address, unignore_address, OsmAfterIgnore};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_addresses_table as get_full_pr_addresses_table;

/// Addresses of a door
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoorAddresses {
    /// `id_provinc` of its property registry units
    pub unit_ids: Vec<String>,
    /// `identifiant_unique_adresse` of its RQA addresses
    pub rqa_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum DoorDecision {
    /// To validate again once their source changes, or after a year: the property registry addresses, or else the RQA
    /// addresses without unit
    Postpone,
    /// Report to the RQA: of its addresses, or else of the property registry addresses it does not have (see
    /// `AddressAction::Keep`), which are then no longer postponed
    Report,
    /// Report to the MAMH, of the property registry addresses, or else of the RQA addresses it does not have
    ReportMamh,
    /// Not addresses, in any source: the property registry ones and the RQA ones, which are then no longer postponed. The
    /// editor removes them from OSM.
    Ignore,
    /// No postal code of Canada Post for the RQA addresses, e.g. of a station: `addr:postcode` is no longer expected in OSM
    NoPostalCode,
    /// The OSM nodes of the addresses are at the right place, even far from the point of their unit: of the property registry
    /// addresses and of the RQA ones
    ConfirmOsmPlace,
    /// Free text
    Note,
}

/// Decision postponing the addresses of a unit, or a RQA address
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Postponed {
    pub reason: Option<String>,
    /// Whether its source changed since, or a year passed: it is to validate again
    pub revalidate: bool,
}

/// Report or note on an address, or the reason why it is ignored
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Remark {
    pub kind: DoorDecision,
    pub text: Option<String>,
}

/// Decisions on a unit
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct UnitDecisions {
    /// None when its addresses are not postponed
    pub postponed: Option<Postponed>,
    pub remarks: Vec<Remark>,
}

/// Decisions saved on units and RQA addresses, without those having none
#[derive(Debug, Default, Serialize)]
pub struct SavedDecisions {
    /// By `id_provinc`
    pub units: HashMap<String, UnitDecisions>,
    /// By `identifiant_unique_adresse`
    pub rqa: HashMap<String, Vec<Remark>>,
    /// RQA addresses postponed, by `identifiant_unique_adresse`
    pub rqa_postponed: HashMap<String, Postponed>,
}

/// Save a decision on the addresses of a door. Without effect on a unit without civic number when another one has one.
///
/// * `text` - Reason of the decision, or text of the note. The former one is kept without it.
/// * `reference` - See `points::save_points`
///
/// # Errors
///
/// When the property registry is a copy, where the points saved in the versions of the units are not the ones of the
/// reference, when the decision is a note without text, or when no address of the door can have this decision
pub async fn decide(
    door: &DoorAddresses,
    decision: DoorDecision,
    text: Option<&str>,
    reference: bool,
) -> Result<SavedDecisions> {
    ensure_reference(reference)?;
    ensure!(
        decision != DoorDecision::Note || text.is_some_and(|text| !text.trim().is_empty()),
        "Note without text"
    );
    let of_units = unit_addresses(&door.unit_ids).await?;
    let (is_on_rqa, action) = match decision {
        DoorDecision::Postpone => (of_units.is_empty(), AddressAction::Postpone),
        DoorDecision::Report if !door.rqa_ids.is_empty() => (true, AddressAction::Report),
        DoorDecision::Report => (false, AddressAction::Keep),
        DoorDecision::ReportMamh => (of_units.is_empty(), AddressAction::ReportMamh),
        DoorDecision::ConfirmOsmPlace => return confirm_osm_place(door, of_units, text).await,
        DoorDecision::Ignore => return ignore(door, of_units, text).await,
        DoorDecision::NoPostalCode => (true, AddressAction::NoPostalCode),
        DoorDecision::Note => (of_units.is_empty(), AddressAction::Note),
    };
    let addresses = if is_on_rqa {
        Vec::from_iter(door.rqa_ids.iter().map(|id| rqa_address(id)))
    } else {
        of_units
    };
    ensure!(!addresses.is_empty(), "Address not found");
    for address in &addresses {
        decide_address(address, action, text, None, None).await?;
    }
    saved_decisions(&door.unit_ids, &door.rqa_ids).await
}

/// Confirm the place in OSM of the addresses of a door, in both sources: see `decide`
///
/// * `of_units` - Addresses of its units
async fn confirm_osm_place(
    door: &DoorAddresses,
    of_units: Vec<DecidedAddress>,
    text: Option<&str>,
) -> Result<SavedDecisions> {
    let of_rqa = door.rqa_ids.iter().map(|id| rqa_address(id));
    let addresses = Vec::from_iter(of_units.into_iter().chain(of_rqa));
    ensure!(!addresses.is_empty(), "Address not found");
    for address in &addresses {
        decide_address(address, AddressAction::ConfirmOsmPlace, text, None, None).await?;
    }
    saved_decisions(&door.unit_ids, &door.rqa_ids).await
}

/// Ignore the addresses of a door, in every source: see `decide`
///
/// * `of_units` - Addresses of its units
async fn ignore(
    door: &DoorAddresses,
    of_units: Vec<DecidedAddress>,
    text: Option<&str>,
) -> Result<SavedDecisions> {
    // The RQA ones last: an address is saved with its last street name, and the RQA one can have a section
    let of_rqa = door.rqa_ids.iter().map(|id| rqa_address(id));
    let addresses = Vec::from_iter(of_units.into_iter().chain(of_rqa));
    ensure!(!addresses.is_empty(), "Address not found");
    for address in &addresses {
        ignore_address(address, text, OsmAfterIgnore::Removed).await?;
    }
    saved_decisions(&door.unit_ids, &door.rqa_ids).await
}

/// Undo a decision on the addresses of a door: their other ones are kept
///
/// * `reference` - See `points::save_points`
///
/// # Errors
///
/// When the property registry is a copy
pub async fn undo_decision(
    door: &DoorAddresses,
    decision: DoorDecision,
    reference: bool,
) -> Result<SavedDecisions> {
    ensure_reference(reference)?;
    match decision {
        DoorDecision::Postpone => {
            for address in decided_addresses(door, POSTPONED_SQL).await? {
                undo_address_action(&address).await?;
            }
        }
        DoorDecision::Report => {
            // Kept because the RQA does not have them: no longer reported once they are no longer kept
            for address in decided_addresses(door, "action = 'keep'").await? {
                undo_address_action(&address).await?;
            }
            for address in decided_addresses(door, "report").await? {
                undo_address_report(&address, AddressAction::Report).await?;
            }
        }
        DoorDecision::ReportMamh => {
            for address in decided_addresses(door, "report_mamh").await? {
                undo_address_report(&address, AddressAction::ReportMamh).await?;
            }
        }
        DoorDecision::Ignore => {
            let of_rqa = door.rqa_ids.iter().map(|id| rqa_address(id));
            for address in (unit_addresses(&door.unit_ids).await?.into_iter()).chain(of_rqa) {
                unignore_address(&address).await?;
            }
        }
        DoorDecision::NoPostalCode => {
            for address in decided_addresses(door, "no_postal_code").await? {
                undo_no_postal_code(&address).await?;
            }
        }
        DoorDecision::ConfirmOsmPlace => {
            for address in decided_addresses(door, "osm_place_confirmed").await? {
                unconfirm_osm_place(&address).await?;
            }
        }
        DoorDecision::Note => {
            for address in decided_addresses(door, "note IS NOT NULL").await? {
                remove_address_note(&address).await?;
            }
        }
    }
    saved_decisions(&door.unit_ids, &door.rqa_ids).await
}

/// SQL condition of the decisions postponing an address
const POSTPONED_SQL: &str = "action = 'postpone'";

/// SQL condition of the decisions on units ($1) and RQA addresses ($2)
const OF_DOOR_SQL: &str = "(source, source_id) IN \
     (SELECT 'pr', unnest($1::text[]) UNION ALL SELECT 'rqa', unnest($2::text[]))";

fn rqa_address(id: &str) -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: id.to_string(),
    }
}

/// Addresses with a civic number of units, with the name and the number which identify them in the address validation
async fn unit_addresses(ids: &[String]) -> Result<Vec<DecidedAddress>> {
    let (street, street_joins) = unit_street_sql("a");
    let rows: Vec<(String, i32, String)> = sqlx::query_as(&format!(
        "SELECT DISTINCT a.id_provinc::text, a.address_civic_number_start, {street} \
         FROM {} a {street_joins} WHERE a.id_provinc IN (SELECT unnest($1::text[])) \
         AND a.address_civic_number_start > 0 AND a.address_street_name <> ''",
        get_full_pr_addresses_table()
    ))
    .bind(ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let addresses = rows.into_iter().map(|(id_provinc, numero, odonyme)| {
        DecidedAddress::Pr(PrAddressKey {
            id_provinc,
            numero,
            odonyme,
        })
    });
    Ok(addresses.collect())
}

/// Addresses of a door whose decision meets a SQL condition
async fn decided_addresses(door: &DoorAddresses, condition: &str) -> Result<Vec<DecidedAddress>> {
    let rows: Vec<(String, String, i32, String)> = sqlx::query_as(&format!(
        "SELECT source, source_id, civic_number, source_street_name FROM {} \
         WHERE {condition} AND {OF_DOOR_SQL}",
        get_full_combined_address_decisions_table()
    ))
    .bind(&door.unit_ids)
    .bind(&door.rqa_ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let addresses = rows.into_iter().map(|(source, id, numero, odonyme)| {
        if source == "rqa" {
            return rqa_address(&id);
        }
        DecidedAddress::Pr(PrAddressKey {
            id_provinc: id,
            numero,
            odonyme,
        })
    });
    Ok(addresses.collect())
}

/// Decisions saved on units and RQA addresses. A unit with an address to validate again is to validate again.
pub(super) async fn saved_decisions(
    unit_ids: &[String],
    rqa_ids: &[String],
) -> Result<SavedDecisions> {
    let pool = get_shared_pool().await;
    let table = get_full_combined_address_decisions_table();
    let postponed_sql = format!(
        "SELECT source, source_id, string_agg(DISTINCT reason, '; '), bool_or({}) FROM {table} d \
         WHERE {POSTPONED_SQL} AND {OF_DOOR_SQL} GROUP BY source, source_id",
        revalidate_sql("d")
    );
    // The reason of a kept address is the one of its report
    let remarks_sql = format!(
        "SELECT DISTINCT source, source_id, kind, text FROM {table} d \
         CROSS JOIN LATERAL (VALUES \
             ('report', report, COALESCE(report_reason, CASE WHEN action = 'keep' THEN reason END)), \
             ('report_mamh', report_mamh, report_mamh_reason), \
             ('no_postal_code', no_postal_code, no_postal_code_reason), \
             ('confirm_osm_place', osm_place_confirmed, osm_place_confirmed_reason), \
             ('note', note IS NOT NULL, note)) AS remarks (kind, is_saved, text) \
         WHERE is_saved AND {OF_DOOR_SQL} ORDER BY kind, text"
    );
    let (postponed, remarks) = tokio::try_join!(
        sqlx::query_as::<_, (String, String, Option<String>, bool)>(&postponed_sql)
            .bind(unit_ids)
            .bind(rqa_ids)
            .fetch_all(&pool),
        sqlx::query_as::<_, (String, String, DoorDecision, Option<String>)>(&remarks_sql)
            .bind(unit_ids)
            .bind(rqa_ids)
            .fetch_all(&pool)
    )?;
    let (ignored_units, ignored_rqa) = tokio::try_join!(
        ignored_units(Some(unit_ids)),
        ignored_rqa_addresses(rqa_ids)
    )?;
    let mut saved = SavedDecisions::default();
    for (source, id, reason, revalidate) in postponed {
        let postponed = Postponed { reason, revalidate };
        if source == "rqa" {
            saved.rqa_postponed.insert(id, postponed);
        } else {
            saved.units.entry(id).or_default().postponed = Some(postponed);
        }
    }
    for (source, id, kind, text) in remarks {
        let of_address = match source.as_str() {
            "rqa" => saved.rqa.entry(id).or_default(),
            _ => &mut saved.units.entry(id).or_default().remarks,
        };
        of_address.push(Remark { kind, text });
    }
    let ignored = |text| Remark {
        kind: DoorDecision::Ignore,
        text,
    };
    for (id, reason) in ignored_units {
        let of_unit = saved.units.entry(id).or_default();
        of_unit.remarks.push(ignored(reason));
    }
    for (id, reason) in ignored_rqa {
        saved.rqa.entry(id).or_default().push(ignored(reason));
    }
    Ok(saved)
}

/// SQL of the `id_provinc` of the units postponed, without those to validate again, to use as a subquery
pub(super) fn postponed_ids_sql() -> String {
    postponed_source_ids_sql("pr")
}

/// SQL of the ids of the addresses of a source (`pr` or `rqa`) postponed, without those to validate again, to use as a
/// subquery
pub(super) fn postponed_source_ids_sql(source: &str) -> String {
    format!(
        "SELECT source_id FROM {} d WHERE source = '{source}' AND {POSTPONED_SQL} AND NOT ({})",
        get_full_combined_address_decisions_table(),
        revalidate_sql("d")
    )
}
