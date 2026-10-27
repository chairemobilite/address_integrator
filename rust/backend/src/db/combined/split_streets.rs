//! Combined streets of the sections of a RQRR street in several parts without discriminator: the
//! discriminator was entered by hand and is to propose to the RQRR.

use anyhow::Result;
use sqlx::{PgConnection, Row};
use std::collections::HashMap;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Mark the combined street as a section with a discriminator to propose to the RQRR, made of the RQRR
/// road segments `segment_ids` (`identifiant_unique_reseau_routier`). `proposed_qo`: the discriminator is
/// also to propose to Odonymie Québec, which has the name without it.
pub async fn set_proposed_section(
    combined_street_id: i32,
    segment_ids: &[String],
    proposed_qo: bool,
    conn: &mut PgConnection,
) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {} SET proposed_rqrr_discriminator = true, rqrr_segment_ids = $2, \
         proposed_qo_discriminator = $3 WHERE id = $1",
        get_full_combined_streets_table()
    ))
    .bind(combined_street_id)
    .bind(segment_ids)
    .bind(proposed_qo)
    .execute(conn)
    .await?;
    Ok(())
}

/// Normalized name of the split street of each section of the municipality, by combined street id
pub async fn get_split_streets(municipality_code: i32) -> Result<HashMap<i32, String>> {
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT v.combined_street_id, v.old_normalized FROM {} v JOIN {} c ON c.id = v.combined_street_id \
         WHERE c.municipality_code = $1 AND c.proposed_rqrr_discriminator AND v.old_normalized IS NOT NULL",
        get_full_combined_street_validations_table(),
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| (row.get("combined_street_id"), row.get("old_normalized")))
        .collect())
}

/// Undo the split of the street `normalized` (without discriminator): delete its sections, their
/// validations and their linked property registry features
/// Returns the number of sections deleted
pub async fn delete_split(municipality_code: i32, normalized: &str) -> Result<u64> {
    let result = sqlx::query(&format!(
        r#"
        WITH sections AS (
            SELECT v.combined_street_id AS id FROM {validations} v JOIN {streets} c ON c.id = v.combined_street_id
            WHERE v.municipality_code = $1 AND v.old_normalized = $2 AND c.proposed_rqrr_discriminator
        ), deleted_validations AS (
            DELETE FROM {validations} WHERE combined_street_id IN (SELECT id FROM sections)
        )
        DELETE FROM {streets} WHERE id IN (SELECT id FROM sections)
        "#,
        validations = get_full_combined_street_validations_table(),
        streets = get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .bind(normalized)
    .execute(&get_shared_pool(None).await)
    .await?;
    Ok(result.rows_affected())
}
