use anyhow::Result;
use sqlx::Row;

use super::connection::get_full_desofficialized_table;
use crate::db::get_shared_pool;

/// Official names, sorted, of the former municipalities merged into the municipality: the desofficialized
/// toponyms of an entity type starting with « Municipalité », except the regional county municipalities
pub async fn get_former_municipalities(municipality_code: i32) -> Result<Vec<String>> {
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT former_official_name FROM {} WHERE code_int = $1 \
         AND entity_type LIKE 'Municipalité%' AND entity_type <> 'Municipalité régionale de comté' \
         ORDER BY former_official_name",
        get_full_desofficialized_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}
