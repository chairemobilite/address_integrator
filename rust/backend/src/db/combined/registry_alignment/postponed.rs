//! Units whose addresses are to validate again later, e.g. a building probably demolished: the same decision as in the
//! address validation (`AddressAction::Postpone`), taken on all the addresses of a unit

use std::collections::HashMap;

use anyhow::{ensure, Result};
use serde::Serialize;

use super::civics::unit_street_sql;
use super::points::ensure_reference;
use crate::db::combined::address_decisions::{
    decide_address, undo_address_action, AddressAction, DecidedAddress, PrAddressKey,
};
use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::decision_versions::revalidate_sql;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_addresses_table as get_full_pr_addresses_table;

/// Decision postponing the addresses of a unit
#[derive(Debug, PartialEq, Serialize)]
pub struct Postponed {
    pub reason: Option<String>,
    /// Whether the unit changed since: it is to validate again
    pub revalidate: bool,
}

/// Postpone the addresses of units, until the property registry changes these units. Without effect on a unit without
/// civic number when another one has one.
///
/// * `ids` - `id_provinc` of the units
/// * `reason` - The one of an address already postponed is kept without it
/// * `reference` - See `points::save_points`
///
/// # Errors
///
/// When the property registry is a copy, where the points saved in the versions of the units are not the ones of the
/// reference, or when no unit has an address with a civic number
pub async fn postpone_units(ids: &[String], reason: Option<&str>, reference: bool) -> Result<()> {
    ensure_reference(reference)?;
    // The name and the number which identify the address in the address validation
    let (street, street_joins) = unit_street_sql("a");
    let addresses = addresses_of(
        &format!(
            "SELECT DISTINCT a.id_provinc::text, a.address_civic_number_start, {street} \
             FROM {} a {street_joins} WHERE a.id_provinc IN (SELECT unnest($1::text[])) \
             AND a.address_civic_number_start > 0 AND a.address_street_name <> ''",
            get_full_pr_addresses_table()
        ),
        ids,
    )
    .await?;
    ensure!(!addresses.is_empty(), "Address not found");
    for address in &addresses {
        decide_address(address, AddressAction::Postpone, reason, None, None).await?;
    }
    Ok(())
}

/// No longer postpone the addresses of units: their other decisions are kept
///
/// * `ids` - `id_provinc` of the units
/// * `reference` - See `points::save_points`
///
/// # Errors
///
/// When the property registry is a copy
pub async fn undo_postponed_units(ids: &[String], reference: bool) -> Result<()> {
    ensure_reference(reference)?;
    let addresses = addresses_of(
        &format!(
            "SELECT source_id, civic_number, source_street_name FROM {} \
             WHERE {POSTPONED_SQL} AND source_id IN (SELECT unnest($1::text[]))",
            get_full_combined_address_decisions_table()
        ),
        ids,
    )
    .await?;
    for address in &addresses {
        undo_address_action(address).await?;
    }
    Ok(())
}

/// SQL condition of the decisions postponing a property registry address
const POSTPONED_SQL: &str = "source = 'pr' AND action = 'postpone'";

/// Property registry addresses given by a query on the ids of units ($1): id, civic number and street name
async fn addresses_of(sql: &str, ids: &[String]) -> Result<Vec<DecidedAddress>> {
    let rows: Vec<(String, i32, String)> = sqlx::query_as(sql)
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

/// Decisions postponing these units, by `id_provinc`. A unit with an address to validate again is to validate again.
pub(super) async fn postponed_units(ids: &[&str]) -> Result<HashMap<String, Postponed>> {
    let rows: Vec<(String, Option<String>, bool)> = sqlx::query_as(&format!(
        "SELECT source_id, string_agg(DISTINCT reason, '; '), bool_or({}) FROM {} d \
         WHERE {POSTPONED_SQL} AND source_id IN (SELECT unnest($1::text[])) GROUP BY source_id",
        revalidate_sql("d"),
        get_full_combined_address_decisions_table()
    ))
    .bind(ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let postponed =
        (rows.into_iter()).map(|(id, reason, revalidate)| (id, Postponed { reason, revalidate }));
    Ok(postponed.collect())
}

/// SQL of the `id_provinc` of the units postponed, without those to validate again, to use as a subquery
pub(super) fn postponed_ids_sql() -> String {
    format!(
        "SELECT source_id FROM {} d WHERE {POSTPONED_SQL} AND NOT ({})",
        get_full_combined_address_decisions_table(),
        revalidate_sql("d")
    )
}
