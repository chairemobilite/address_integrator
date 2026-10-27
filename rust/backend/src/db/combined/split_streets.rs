//! Combined streets of the sections of a RQRR street in several parts without discriminator: the
//! discriminator was entered by hand and is to propose to the RQRR.

use anyhow::Result;
use sqlx::PgConnection;

use crate::db::combined::connection::get_full_combined_streets_table;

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
