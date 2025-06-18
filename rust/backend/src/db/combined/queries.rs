use anyhow::Result;
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPool, Pool, Postgres};

#[derive(Debug, Serialize, Deserialize)]
pub struct StreetValidationAction {
    pub id: Option<i32>,
    pub combined_street_id: Option<i32>,

    // Street name components
    pub full_street_name: String,
    pub normalized_street_name: String,
    pub generic: Option<String>,
    pub specific: String,
    pub determinant: Option<String>,
    pub orientation: Option<String>,
    pub is_number: bool,
    pub number: Option<i32>,
    pub number_suffix: Option<String>,

    // Street names as foreign keys
    pub property_registry_street_name: Option<String>,
    pub openstreetmap_street_name: Option<String>,
    pub openstreetmap_alt_names: Option<Vec<String>>,

    // Other sources use IDs as foreign keys
    pub quebec_odonym_id: Option<i32>,
    pub stat_can_oda_id: Option<i32>,
    pub dgeq_id: Option<i32>,
    pub adresses_quebec_id: Option<i32>,

    // Original street names from each source (for reference)
    pub quebec_odonym_original_name: Option<String>,
    pub stat_can_oda_original_name: Option<String>,
    pub dgeq_original_name: Option<String>,
    pub adresses_quebec_original_name: Option<String>,

    // Source presence flags
    pub in_property_registry: bool,
    pub in_quebec_odonyms: bool,
    pub in_openstreetmap: bool,
    pub in_stat_can_oda: bool,
    pub in_dgeq: bool,
    pub in_adresses_quebec: bool,

    // Action details
    pub action: String,
    pub action_details: Option<String>,
    pub matched_with_street_id: Option<i32>,
    pub core_similarity_percentage: Option<f32>,
    pub global_similarity_percentage: Option<f32>,

    // Municipality info
    pub municipality_code: i32,

    // User info
    pub validated_by: Option<String>,
}

pub async fn record_street_validation_action(
    pool: &Pool<Postgres>,
    action: StreetValidationAction,
) -> Result<i32> {
    let schema = crate::db::combined::connection::get_schema();
    let table = format!("{}street_validation_actions", schema);

    let record = sqlx::query!(
        r#"
        INSERT INTO $1 (
            combined_street_id,
            full_street_name,
            normalized_street_name,
            generic,
            specific,
            determinant,
            orientation,
            is_number,
            number,
            number_suffix,
            property_registry_street_name,
            openstreetmap_street_name,
            openstreetmap_alt_names,
            quebec_odonym_id,
            stat_can_oda_id,
            dgeq_id,
            adresses_quebec_id,
            quebec_odonym_original_name,
            stat_can_oda_original_name,
            dgeq_original_name,
            adresses_quebec_original_name,
            in_property_registry,
            in_quebec_odonyms,
            in_openstreetmap,
            in_stat_can_oda,
            in_dgeq,
            in_adresses_quebec,
            action,
            action_details,
            matched_with_street_id,
            core_similarity_percentage,
            global_similarity_percentage,
            municipality_code,
            validated_by
        ) VALUES ($2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33, $34, $35)
        RETURNING id
        "#,
        table,
        action.combined_street_id,
        action.full_street_name,
        action.normalized_street_name,
        action.generic,
        action.specific,
        action.determinant,
        action.orientation,
        action.is_number,
        action.number,
        action.number_suffix,
        action.property_registry_street_name,
        action.openstreetmap_street_name,
        action.openstreetmap_alt_names,
        action.quebec_odonym_id,
        action.stat_can_oda_id,
        action.dgeq_id,
        action.adresses_quebec_id,
        action.quebec_odonym_original_name,
        action.stat_can_oda_original_name,
        action.dgeq_original_name,
        action.adresses_quebec_original_name,
        action.in_property_registry,
        action.in_quebec_odonyms,
        action.in_openstreetmap,
        action.in_stat_can_oda,
        action.in_dgeq,
        action.in_adresses_quebec,
        action.action,
        action.action_details,
        action.matched_with_street_id,
        action.core_similarity_percentage,
        action.global_similarity_percentage,
        action.municipality_code,
        action.validated_by
    )
    .fetch_one(pool)
    .await?;

    Ok(record.id)
}

pub async fn get_street_validation_actions_by_municipality(
    pool: &Pool<Postgres>,
    municipality_code: i32,
) -> Result<Vec<StreetValidationAction>> {
    let schema = crate::db::combined::connection::get_schema();
    let table = format!("{}street_validation_actions", schema);

    let actions = sqlx::query_as!(
        StreetValidationAction,
        r#"
        SELECT 
            id,
            combined_street_id,
            full_street_name,
            normalized_street_name,
            generic,
            specific,
            determinant,
            orientation,
            is_number,
            number,
            number_suffix,
            property_registry_street_name,
            openstreetmap_street_name,
            openstreetmap_alt_names,
            quebec_odonym_id,
            stat_can_oda_id,
            dgeq_id,
            adresses_quebec_id,
            quebec_odonym_original_name,
            stat_can_oda_original_name,
            dgeq_original_name,
            adresses_quebec_original_name,
            in_property_registry,
            in_quebec_odonyms,
            in_openstreetmap,
            in_stat_can_oda,
            in_dgeq,
            in_adresses_quebec,
            action,
            action_details,
            matched_with_street_id,
            core_similarity_percentage,
            global_similarity_percentage,
            municipality_code,
            validated_by
        FROM $1
        WHERE municipality_code = $2
        ORDER BY full_street_name
        "#,
        table,
        municipality_code
    )
    .fetch_all(pool)
    .await?;

    Ok(actions)
}

pub async fn get_street_validation_action_by_id(
    pool: &Pool<Postgres>,
    id: i32,
) -> Result<Option<StreetValidationAction>> {
    let schema = crate::db::combined::connection::get_schema();
    let table = format!("{}street_validation_actions", schema);

    let action = sqlx::query_as!(
        StreetValidationAction,
        r#"
        SELECT 
            id,
            combined_street_id,
            full_street_name,
            normalized_street_name,
            generic,
            specific,
            determinant,
            orientation,
            is_number,
            number,
            number_suffix,
            property_registry_street_name,
            openstreetmap_street_name,
            openstreetmap_alt_names,
            quebec_odonym_id,
            stat_can_oda_id,
            dgeq_id,
            adresses_quebec_id,
            quebec_odonym_original_name,
            stat_can_oda_original_name,
            dgeq_original_name,
            adresses_quebec_original_name,
            in_property_registry,
            in_quebec_odonyms,
            in_openstreetmap,
            in_stat_can_oda,
            in_dgeq,
            in_adresses_quebec,
            action,
            action_details,
            matched_with_street_id,
            core_similarity_percentage,
            global_similarity_percentage,
            municipality_code,
            validated_by
        FROM $1
        WHERE id = $2
        "#,
        table,
        id
    )
    .fetch_optional(pool)
    .await?;

    Ok(action)
}
