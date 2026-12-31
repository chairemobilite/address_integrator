//! Summary of the last street validation of each municipality, as sent to the UI, to show it when the UI
//! opens without running the validation again

use anyhow::Result;
use serde::Serialize;
use sqlx::{PgExecutor, Row};

use crate::db::combined::connection::get_full_combined_street_validation_summaries_table;
use crate::db::get_shared_pool;

/// Save the summary of the municipality, replacing the previous one
pub async fn save_validation_summary(
    municipality_code: i32,
    summary: &impl Serialize,
) -> Result<()> {
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, summary) VALUES ($1, $2::jsonb) \
         ON CONFLICT (municipality_code) DO UPDATE SET summary = EXCLUDED.summary",
        get_full_combined_street_validation_summaries_table()
    ))
    .bind(municipality_code)
    .bind(serde_json::to_string(summary)?)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// Replace the fields of the saved summary of the municipality by those of `summary`, keeping the others
/// (e.g. the perfect matches saved at start, not in the summary of an action)
pub async fn update_validation_summary(
    municipality_code: i32,
    summary: &impl Serialize,
) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {} SET summary = summary || $2::jsonb WHERE municipality_code = $1",
        get_full_combined_street_validation_summaries_table()
    ))
    .bind(municipality_code)
    .bind(serde_json::to_string(summary)?)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// Saved summary of the municipality, `None` when no validation was run since the last reset
pub async fn get_validation_summary(municipality_code: i32) -> Result<Option<serde_json::Value>> {
    let row = sqlx::query(&format!(
        "SELECT summary::text FROM {} WHERE municipality_code = $1",
        get_full_combined_street_validation_summaries_table()
    ))
    .bind(municipality_code)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    row.map(|row| Ok(serde_json::from_str(row.get::<&str, _>(0))?))
        .transpose()
}

/// Delete the saved summaries of the municipalities, for their street names to be validated again: their combined
/// streets and the decisions taken on them are kept
/// Returns the codes of the municipalities which had one, sorted
pub async fn delete_validation_summaries(
    municipality_codes: &[i32],
    executor: impl PgExecutor<'_>,
) -> Result<Vec<i32>> {
    let mut deleted: Vec<i32> = sqlx::query_scalar(&format!(
        "DELETE FROM {} WHERE municipality_code IN (SELECT unnest($1::int[])) RETURNING municipality_code",
        get_full_combined_street_validation_summaries_table()
    ))
    .bind(municipality_codes)
    .fetch_all(executor)
    .await?;
    deleted.sort_unstable();
    Ok(deleted)
}
