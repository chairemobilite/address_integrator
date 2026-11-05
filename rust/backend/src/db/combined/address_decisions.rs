//! Decisions taken by hand in the address validation on the source addresses not combined automatically (see
//! `matched_addresses`): a property registry address ignored or postponed, or a RQA address whose civic suffix is
//! invalid (see `corrected_units`) put in the unit or the suffix, ignored or postponed. A postponed address is to
//! validate again later, e.g. under construction or not yet in the official data. Any address can also be
//! reported: its correction is to report to the RQA, and only reported corrections are exported (see
//! `rqa::reports`).

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Decision on a source address (`action` enum of the decisions table)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum AddressAction {
    /// Not to combine
    Ignore,
    /// To validate again later
    Postpone,
    /// Invalid RQA civic suffix which is the unit
    Unit,
    /// Invalid RQA civic suffix which is a civic suffix
    Suffix,
    /// Correction to report to the RQA (`report` column of the decisions table), kept with the other action
    Report,
}

/// Decision saved on a source address: its action, whether it is reported (see `AddressAction::Report`) and
/// its optional reason
#[derive(Debug, Clone, Serialize)]
pub struct SavedDecision {
    pub action: Option<AddressAction>,
    pub report: bool,
    pub reason: Option<String>,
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

/// Save the decision on a source address with an optional reason, replacing the previous action and reason; a
/// report is added to the previous action. A property registry address can only be ignored, postponed or
/// reported.
pub async fn decide_address(
    address: &DecidedAddress,
    action: AddressAction,
    reason: Option<&str>,
) -> Result<()> {
    // Civic number, street name and municipality code of the address, from its source table
    let select = match address {
        DecidedAddress::Pr(_) => {
            ensure!(
                matches!(
                    action,
                    AddressAction::Ignore | AddressAction::Postpone | AddressAction::Report
                ),
                "A property registry address can only be ignored, postponed or reported"
            );
            format!(
                "SELECT $3::int, $4::text, code_int FROM {} WHERE id_provinc = $2",
                get_full_property_registry_table()
            )
        }
        DecidedAddress::Rqa { .. } => format!(
            "SELECT numero_municipal, odonyme_recompose_normal, municipality_code FROM {} \
             WHERE identifiant_unique_adresse = $2 AND date_fin IS NULL",
            get_full_rqa_table()
        ),
    };
    let (source, id, civic, name) = address.key();
    let saved = sqlx::query(&format!(
        r#"
        INSERT INTO {table} AS t
            (source, source_id, civic_number, source_street_name, municipality_code, action, report, reason)
        SELECT $1, $2, s.*, NULLIF($5, 'report'), $5 = 'report', NULLIF(TRIM($6), '') FROM ({select}) s
        ON CONFLICT (source, source_id, civic_number, source_street_name) DO UPDATE
        SET action = CASE WHEN EXCLUDED.report THEN t.action ELSE EXCLUDED.action END,
            report = t.report OR EXCLUDED.report, reason = COALESCE(EXCLUDED.reason, t.reason)
        "#,
        table = get_full_combined_address_decisions_table(),
    ))
    .bind(source)
    .bind(id)
    .bind(civic)
    .bind(name)
    .bind(action)
    .bind(reason)
    .execute(&get_shared_pool(None).await)
    .await?;
    ensure!(saved.rows_affected() == 1, "Address not found");
    Ok(())
}

/// Delete the decision on a source address
pub async fn delete_address_decision(address: &DecidedAddress) -> Result<()> {
    let (source, id, civic, name) = address.key();
    sqlx::query(&format!(
        "DELETE FROM {} WHERE source = $1 AND source_id = $2 \
         AND ($3::int IS NULL OR civic_number = $3) AND ($4::text IS NULL OR source_street_name = $4)",
        get_full_combined_address_decisions_table()
    ))
    .bind(source)
    .bind(id)
    .bind(civic)
    .bind(name)
    .execute(&get_shared_pool(None).await)
    .await?;
    Ok(())
}

/// Decision row on a property registry address: source id, civic number, street name, action,
/// report, reason
type PrDecisionRow = (
    String,
    i32,
    String,
    Option<AddressAction>,
    bool,
    Option<String>,
);

/// Decisions on the property registry addresses of the municipality
pub async fn get_pr_address_decisions(municipality_code: i32) -> Result<PrAddressDecisions> {
    let rows: Vec<PrDecisionRow> = sqlx::query_as(&format!(
        "SELECT source_id, civic_number, source_street_name, action::text, report, reason FROM {} \
         WHERE source = 'pr' AND municipality_code = $1",
        get_full_combined_address_decisions_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, civic, name, action, report, reason)| {
            (
                (id, civic, name),
                SavedDecision {
                    action,
                    report,
                    reason,
                },
            )
        })
        .collect())
}
