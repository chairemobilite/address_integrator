//! Language of the combined street names (`fr` or `en`), the order of their parts when a name is rebuilt: set
//! from the normalized name (see `street_language`), or by hand

use anyhow::{ensure, Result};
use sqlx::Row;

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::get_shared_pool;
use crate::utils::street_names::street_language;

/// Languages of a combined street name
pub const STREET_LANGUAGES: [&str; 2] = ["fr", "en"];

/// Set the language of the combined streets of the municipality without one, from their normalized name: the
/// streets saved before the language was stored
///
/// * `municipality_code` - Municipality of the streets
///
/// Returns the number of streets updated.
pub async fn fill_street_languages(municipality_code: i32) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();
    let rows = sqlx::query(&format!(
        "SELECT id, normalized FROM {table} WHERE municipality_code = $1 AND language IS NULL"
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?;
    let ids: Vec<i32> = rows.iter().map(|row| row.get("id")).collect();
    let languages: Vec<&str> = rows
        .iter()
        .map(|row| street_language(row.get("normalized")))
        .collect();
    let updated = sqlx::query(&format!(
        "UPDATE {table} s SET language = v.language \
         FROM unnest($1::int[], $2::text[]) AS v(id, language) WHERE s.id = v.id"
    ))
    .bind(&ids)
    .bind(&languages)
    .execute(&pool)
    .await?;
    Ok(updated.rows_affected())
}

/// Set by hand the language of a combined street
///
/// * `id` - Id of the combined street
/// * `language` - `fr` or `en` (see `STREET_LANGUAGES`)
pub async fn set_street_language(id: i32, language: &str) -> Result<()> {
    ensure!(
        STREET_LANGUAGES.contains(&language),
        "Unknown street language: {language}"
    );
    let updated = sqlx::query(&format!(
        "UPDATE {} SET language = $2 WHERE id = $1",
        get_full_combined_streets_table()
    ))
    .bind(id)
    .bind(language)
    .execute(&get_shared_pool(None).await)
    .await?;
    ensure!(updated.rows_affected() == 1, "Combined street not found");
    Ok(())
}
