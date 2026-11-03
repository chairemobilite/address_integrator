//! Decisions taken by hand in the address validation on the property registry addresses not combined
//! automatically (see `matched_addresses`), e.g. an address ignored with an optional reason.

use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;

/// Property registry address, identified by its unit, civic number and street name in the property registry
#[derive(Debug, Deserialize)]
pub struct PrAddressKey {
    pub id_provinc: String,
    pub numero: i32,
    /// Property registry street name
    pub odonyme: String,
}

/// Ignore a property registry address, with an optional reason (replaces the previous decision)
pub async fn ignore_pr_address(address: &PrAddressKey, reason: Option<&str>) -> Result<()> {
    sqlx::query(&format!(
        r#"
        INSERT INTO {table}
            (source, source_id, civic_number, source_street_name, municipality_code, action, reason)
        SELECT 'pr', $1, $2, $3, code_int, 'ignore', NULLIF(TRIM($4), '')
        FROM {units} WHERE id_provinc = $1
        ON CONFLICT (source, source_id, civic_number, source_street_name) DO UPDATE
        SET action = EXCLUDED.action, reason = EXCLUDED.reason
        "#,
        table = get_full_combined_address_decisions_table(),
        units = get_full_property_registry_table()
    ))
    .bind(&address.id_provinc)
    .bind(address.numero)
    .bind(&address.odonyme)
    .bind(reason)
    .execute(&get_shared_pool(None).await)
    .await?;
    Ok(())
}

/// Delete the decision on a property registry address
pub async fn delete_pr_address_decision(address: &PrAddressKey) -> Result<()> {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE source = 'pr' AND source_id = $1 AND civic_number = $2 \
         AND source_street_name = $3",
        get_full_combined_address_decisions_table()
    ))
    .bind(&address.id_provinc)
    .bind(address.numero)
    .bind(&address.odonyme)
    .execute(&get_shared_pool(None).await)
    .await?;
    Ok(())
}

/// Reasons (possibly empty) of the property registry addresses ignored in the municipality, by
/// (`id_provinc`, civic number, street name)
pub async fn get_ignored_pr_addresses(
    municipality_code: i32,
) -> Result<HashMap<(String, i32, String), Option<String>>> {
    let rows: Vec<(String, i32, String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT source_id, civic_number, source_street_name, reason FROM {} \
         WHERE source = 'pr' AND action = 'ignore' AND municipality_code = $1",
        get_full_combined_address_decisions_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, civic, name, reason)| ((id, civic, name), reason))
        .collect())
}
