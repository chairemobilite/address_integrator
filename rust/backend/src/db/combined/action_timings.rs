//! Durations of the actions timed by hand in the validation UI, by type of action (e.g. correcting a
//! street name in OSM), for their mean and median durations

use anyhow::{ensure, Result};

use super::connection::get_full_combined_action_timings_table;
use crate::db::get_shared_pool;

/// Save the duration of a timed action
///
/// * `action` - Type of action chosen in the UI, not blank
/// * `duration_seconds` - Duration of the action, in seconds, not negative
///
/// Returns an error for a blank action or a negative duration.
pub async fn save_action_timing(action: &str, duration_seconds: i32) -> Result<()> {
    ensure!(!action.trim().is_empty(), "The type of action is missing");
    ensure!(
        duration_seconds >= 0,
        "Negative duration: {duration_seconds} s"
    );
    sqlx::query(&format!(
        "INSERT INTO {} (action, duration_seconds) VALUES ($1, $2)",
        get_full_combined_action_timings_table()
    ))
    .bind(action)
    .bind(duration_seconds)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}
