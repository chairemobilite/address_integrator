use anyhow::Result;
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::CombinedStreet;
use sqlx::postgres::PgRow;
use sqlx::Row;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Insert a new combined street record into the database
pub async fn insert_combined_street(street: &CombinedStreet) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            municipality_code, borough_code, street_name, normalized_street_name,
            generic, specific, determinant, orientation, postal_full_name,
            sign_name, postal_municipality_name, alt_names, is_number, "number",
            number_suffix, property_registry_street_name, openstreetmap_street_name,
            aq_route_street_name, stat_can_oda_street_name, quebec_odonym_name,
            dgeq_odonym_no_sequence, in_property_registry, in_quebec_odonyms,
            in_openstreetmap, in_stat_can_oda, in_dgeq, in_adresses_quebec, note
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
            $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28
        )
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&query)
        .bind(street.municipality_code)
        .bind(&street.borough_code)
        .bind(&street.street_name)
        .bind(&street.normalized_street_name)
        .bind(&street.generic)
        .bind(&street.specific)
        .bind(&street.determinant)
        .bind(&street.orientation)
        .bind(&street.postal_full_name)
        .bind(&street.sign_name)
        .bind(&street.postal_municipality_name)
        .bind(street.alt_names.as_deref())
        .bind(street.is_number)
        .bind(street.number)
        .bind(&street.number_suffix)
        .bind(&street.property_registry_street_name)
        .bind(&street.openstreetmap_street_name)
        .bind(&street.aq_route_street_name)
        .bind(&street.stat_can_oda_street_name)
        .bind(&street.quebec_odonym_name)
        .bind(street.dgeq_odonym_no_sequence)
        .bind(street.in_property_registry)
        .bind(street.in_quebec_odonyms)
        .bind(street.in_openstreetmap)
        .bind(street.in_stat_can_oda)
        .bind(street.in_dgeq)
        .bind(street.in_adresses_quebec)
        .bind(&street.note)
        .fetch_one(pool)
        .await?;

    Ok(record.get("id"))
}

/// Record a street validation action in the database
pub async fn record_combined_street_validation(action: &CombinedStreetValidation) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            combined_street_id, action, action_details, core_similarity_percentage,
            global_similarity_percentage, municipality_code, related_to_property_registry,
            related_to_quebec_odonyms, related_to_openstreetmap, related_to_stat_can_oda,
            related_to_dgeq, related_to_adresses_quebec, old_name, new_name
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&query)
        .bind(action.combined_street_id)
        .bind(&action.action)
        .bind(&action.action_details)
        .bind(action.core_similarity_percentage)
        .bind(action.global_similarity_percentage)
        .bind(action.municipality_code)
        .bind(action.related_to_property_registry)
        .bind(action.related_to_quebec_odonyms)
        .bind(action.related_to_openstreetmap)
        .bind(action.related_to_stat_can_oda)
        .bind(action.related_to_dgeq)
        .bind(action.related_to_adresses_quebec)
        .bind(&action.old_name)
        .bind(&action.new_name)
        .fetch_one(pool)
        .await?;

    Ok(record.get("id"))
}

pub async fn get_combined_street_validations_by_municipality(
    municipality_code: i32,
) -> Result<Vec<CombinedStreetValidation>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT id, combined_street_id, action, action_details, 
        core_similarity_percentage, global_similarity_percentage, 
        municipality_code, related_to_property_registry,
        related_to_quebec_odonyms, related_to_openstreetmap, 
        related_to_stat_can_oda, related_to_dgeq, 
        related_to_adresses_quebec, old_name, new_name
        FROM {}
        WHERE municipality_code = $1
        ORDER BY old_name
        "#,
        table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(pool)
        .await?;

    // Convert rows to CombinedStreetValidation objects
    let validations = rows
        .into_iter()
        .map(|row: PgRow| CombinedStreetValidation {
            id: row.get("id"),
            combined_street_id: row.get("combined_street_id"),
            action: row.get("action"),
            action_details: row.get("action_details"),
            core_similarity_percentage: row.get("core_similarity_percentage"),
            global_similarity_percentage: row.get("global_similarity_percentage"),
            municipality_code: row.get("municipality_code"),
            related_to_property_registry: row.get("related_to_property_registry"),
            related_to_quebec_odonyms: row.get("related_to_quebec_odonyms"),
            related_to_openstreetmap: row.get("related_to_openstreetmap"),
            related_to_stat_can_oda: row.get("related_to_stat_can_oda"),
            related_to_dgeq: row.get("related_to_dgeq"),
            related_to_adresses_quebec: row.get("related_to_adresses_quebec"),
            old_name: row.get("old_name"),
            new_name: row.get("new_name"),
        })
        .collect();

    Ok(validations)
}

pub async fn get_combined_street_validation_by_id(
    id: i32,
) -> Result<Option<CombinedStreetValidation>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT id, combined_street_id, action, action_details, 
        core_similarity_percentage, global_similarity_percentage, 
        municipality_code, related_to_property_registry,
        related_to_quebec_odonyms, related_to_openstreetmap, 
        related_to_stat_can_oda, related_to_dgeq, 
        related_to_adresses_quebec, old_name, new_name
        FROM {}
        WHERE id = $1
        "#,
        table
    );

    let maybe_row = sqlx::query(&query).bind(id).fetch_optional(pool).await?;

    // Convert the optional row to an optional CombinedStreetValidation
    let validation = maybe_row.map(|row: PgRow| CombinedStreetValidation {
        id: row.get("id"),
        combined_street_id: row.get("combined_street_id"),
        action: row.get("action"),
        action_details: row.get("action_details"),
        core_similarity_percentage: row.get("core_similarity_percentage"),
        global_similarity_percentage: row.get("global_similarity_percentage"),
        municipality_code: row.get("municipality_code"),
        related_to_property_registry: row.get("related_to_property_registry"),
        related_to_quebec_odonyms: row.get("related_to_quebec_odonyms"),
        related_to_openstreetmap: row.get("related_to_openstreetmap"),
        related_to_stat_can_oda: row.get("related_to_stat_can_oda"),
        related_to_dgeq: row.get("related_to_dgeq"),
        related_to_adresses_quebec: row.get("related_to_adresses_quebec"),
        old_name: row.get("old_name"),
        new_name: row.get("new_name"),
    });

    Ok(validation)
}
