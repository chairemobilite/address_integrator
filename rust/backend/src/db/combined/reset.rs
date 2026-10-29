//! Reset of the combined streets of a municipality, to redo the validation from scratch (tests)

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;

use crate::db::combined::connection::{
    get_full_combined_addresses_table, get_full_combined_street_validation_summaries_table,
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Rows deleted by `reset_municipality`
#[derive(Debug, Clone, Serialize)]
pub struct ResetCounts {
    pub streets: i64,
    pub validations: i64,
    pub addresses: i64,
}

/// Numbers of combined streets, validations and combined addresses of the municipality
pub async fn get_reset_counts(municipality_code: i32) -> Result<ResetCounts> {
    let row = sqlx::query(&format!(
        "SELECT (SELECT COUNT(*) FROM {streets} WHERE municipality_code = $1) AS streets, \
         (SELECT COUNT(*) FROM {validations} WHERE municipality_code = $1) AS validations, \
         (SELECT COUNT(*) FROM {addresses} WHERE municipality_code = $1) AS addresses",
        streets = get_full_combined_streets_table(),
        validations = get_full_combined_street_validations_table(),
        addresses = get_full_combined_addresses_table()
    ))
    .bind(municipality_code)
    .fetch_one(&get_shared_pool(None).await)
    .await?;
    Ok(ResetCounts {
        streets: row.get("streets"),
        validations: row.get("validations"),
        addresses: row.get("addresses"),
    })
}

/// Delete the combined streets of the municipality, their validations and the validation summary. The
/// source links and the combined addresses of these streets are deleted by cascade.
/// Returns the number of combined streets deleted
pub async fn reset_municipality(municipality_code: i32) -> Result<u64> {
    let mut tx = get_shared_pool(None).await.begin().await?;
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_street_validations_table()
    ))
    .bind(municipality_code)
    .execute(&mut *tx)
    .await?;
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_street_validation_summaries_table()
    ))
    .bind(municipality_code)
    .execute(&mut *tx)
    .await?;
    let result = sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(result.rows_affected())
}
