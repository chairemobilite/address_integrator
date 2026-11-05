//! Queries on the combined street validations table (`CombinedStreetValidation`)

use anyhow::Result;
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::CombinedStreetValidationSimplified;
use sqlx::postgres::{PgConnection, PgRow};
use sqlx::Row;
use std::collections::HashMap;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Record a street validation action in the database
pub async fn insert_validation(
    action: &CombinedStreetValidation,
    conn: &mut PgConnection,
) -> Result<i32> {
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            combined_street_id, action, action_details, specific_similarity_percentage,
            global_similarity_percentage, municipality_code, related_to_pr,
            related_to_qo, related_to_osm, related_to_oda,
            related_to_dgeq, related_to_rqa, old_normalized, new_normalized, related_to_rqrr
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&query)
        .bind(action.combined_street_id)
        .bind(&action.action)
        .bind(&action.action_details)
        .bind(action.specific_similarity_percentage)
        .bind(action.global_similarity_percentage)
        .bind(action.municipality_code)
        .bind(action.related_to_pr)
        .bind(action.related_to_qo)
        .bind(action.related_to_osm)
        .bind(action.related_to_oda)
        .bind(action.related_to_dgeq)
        .bind(action.related_to_rqa)
        .bind(&action.old_normalized)
        .bind(&action.new_normalized)
        .bind(action.related_to_rqrr)
        .fetch_one(conn)
        .await?;

    Ok(record.get("id"))
}

/// Insert or update a validation record
pub async fn upsert_validation(action: &CombinedStreetValidation) -> Result<(i32, &'static str)> {
    let mut conn = get_shared_pool(None).await.acquire().await?;
    upsert_validation_with_connection(action, &mut conn).await
}

/// Insert or update a validation record on the given connection (or transaction)
pub async fn upsert_validation_with_connection(
    action: &CombinedStreetValidation,
    conn: &mut PgConnection,
) -> Result<(i32, &'static str)> {
    let table = get_full_combined_street_validations_table();

    // Check if validation already exists for this combination
    let check_query = format!(
        r#"
        SELECT id FROM {}
        WHERE combined_street_id = $1 AND municipality_code = $2 AND old_normalized = $3
        LIMIT 1
        "#,
        table
    );

    let maybe_existing = sqlx::query(&check_query)
        .bind(action.combined_street_id)
        .bind(action.municipality_code)
        .bind(&action.old_normalized)
        .fetch_optional(&mut *conn)
        .await?;

    if let Some(row) = maybe_existing {
        // Validation exists, update it
        let id: i32 = row.get("id");
        let update_query = format!(
            r#"
            UPDATE {} SET
                action = COALESCE($1, action),
                action_details = COALESCE($2, action_details),
                specific_similarity_percentage = COALESCE($3, specific_similarity_percentage),
                global_similarity_percentage = COALESCE($4, global_similarity_percentage),
                related_to_pr = CASE WHEN $5 THEN TRUE ELSE related_to_pr END,
                related_to_qo = CASE WHEN $6 THEN TRUE ELSE related_to_qo END,
                related_to_osm = CASE WHEN $7 THEN TRUE ELSE related_to_osm END,
                related_to_oda = CASE WHEN $8 THEN TRUE ELSE related_to_oda END,
                related_to_dgeq = CASE WHEN $9 THEN TRUE ELSE related_to_dgeq END,
                related_to_rqa = CASE WHEN $10 THEN TRUE ELSE related_to_rqa END,
                new_normalized = COALESCE($11, new_normalized),
                related_to_rqrr = CASE WHEN $13 THEN TRUE ELSE related_to_rqrr END
            WHERE id = $12
            "#,
            table
        );

        sqlx::query(&update_query)
            .bind(&action.action)
            .bind(&action.action_details)
            .bind(action.specific_similarity_percentage)
            .bind(action.global_similarity_percentage)
            .bind(action.related_to_pr)
            .bind(action.related_to_qo)
            .bind(action.related_to_osm)
            .bind(action.related_to_oda)
            .bind(action.related_to_dgeq)
            .bind(action.related_to_rqa)
            .bind(&action.new_normalized)
            .bind(id)
            .bind(action.related_to_rqrr)
            .execute(&mut *conn)
            .await?;

        Ok((id, "update"))
    } else {
        // Validation doesn't exist, insert new
        let id = insert_validation(action, conn).await?;
        Ok((id, "insert"))
    }
}

pub async fn get_validations_simplified_by_old_normalized_by_municipality(
    municipality_code: i32,
) -> Result<HashMap<String, Vec<CombinedStreetValidationSimplified>>> {
    let pool = get_shared_pool(None).await;
    let validations_table = get_full_combined_street_validations_table();
    let streets_table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT v.id,
        v.combined_street_id,
        v.action,
        v.old_normalized,
        v.new_normalized,
        s.normalized
        FROM {} v
        LEFT JOIN {} s ON v.combined_street_id = s.id
        WHERE v.municipality_code = $1
        ORDER BY s.normalized
        "#,
        validations_table, streets_table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    // Create a HashMap to group validations by normalized street name
    let mut simplified_validations_simplified_by_old_normalized: HashMap<
        String,
        Vec<CombinedStreetValidationSimplified>,
    > = HashMap::new();

    // Process each row and group by normalized street name
    for row in rows {
        let validation = CombinedStreetValidationSimplified {
            id: row.get("id"),
            combined_street_id: row.get("combined_street_id"),
            action: row.get("action"),
            municipality_code,
            old_normalized: row.get("old_normalized"),
            new_normalized: row.get("new_normalized"),
        };

        // Get the normalized street name
        let old_normalized: Option<String> = row.get("old_normalized");

        // If we have a combined_street_id but no normalized, that's an error
        let key = if validation.combined_street_id.is_some() {
            old_normalized.ok_or_else(|| {
                anyhow::anyhow!(
                    "Missing normalized for validation ID {} with combined_street_id {}",
                    validation.id.unwrap(),
                    validation.combined_street_id.unwrap()
                )
            })?
        } else {
            // If there's no combined_street_id, that's an error - throw it
            return Err(anyhow::anyhow!(
                "Missing combined_street_id for validation ID {}",
                validation.id.unwrap()
            ));
        };

        // Add the validation to the appropriate group
        simplified_validations_simplified_by_old_normalized
            .entry(key)
            .or_default()
            .push(validation);
    }

    Ok(simplified_validations_simplified_by_old_normalized)
}

pub async fn get_validations_by_old_normalized_by_municipality(
    municipality_code: i32,
) -> Result<HashMap<String, Vec<CombinedStreetValidation>>> {
    let pool = get_shared_pool(None).await;
    let validations_table = get_full_combined_street_validations_table();
    let streets_table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT v.id, v.combined_street_id, v.action, v.action_details, 
        v.specific_similarity_percentage, v.global_similarity_percentage, 
        v.municipality_code, v.related_to_pr,
        v.related_to_qo, v.related_to_osm, 
        v.related_to_oda, v.related_to_dgeq, 
        v.related_to_rqa, v.related_to_rqrr, v.old_normalized, v.new_normalized,
        s.normalized
        FROM {} v
        LEFT JOIN {} s ON v.combined_street_id = s.id
        WHERE v.municipality_code = $1
        ORDER BY s.normalized
        "#,
        validations_table, streets_table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    // Create a HashMap to group validations by normalized street name
    let mut validations_by_old_normalized: HashMap<String, Vec<CombinedStreetValidation>> =
        HashMap::new();

    // Process each row and group by normalized street name
    for row in rows {
        let validation = CombinedStreetValidation {
            id: row.get("id"),
            combined_street_id: row.get("combined_street_id"),
            action: row.get("action"),
            action_details: row.get("action_details"),
            specific_similarity_percentage: row.get("specific_similarity_percentage"),
            global_similarity_percentage: row.get("global_similarity_percentage"),
            municipality_code: row.get("municipality_code"),
            related_to_pr: row.get("related_to_pr"),
            related_to_qo: row.get("related_to_qo"),
            related_to_osm: row.get("related_to_osm"),
            related_to_oda: row.get("related_to_oda"),
            related_to_dgeq: row.get("related_to_dgeq"),
            related_to_rqa: row.get("related_to_rqa"),
            related_to_rqrr: row.get("related_to_rqrr"),
            old_normalized: row.get("old_normalized"),
            new_normalized: row.get("new_normalized"),
        };

        // Get the normalized street name
        let old_normalized: Option<String> = row.get("old_normalized");

        // If we have a combined_street_id but no normalized, that's an error
        let key = if validation.combined_street_id.is_some() {
            old_normalized.ok_or_else(|| {
                anyhow::anyhow!(
                    "Missing normalized for validation ID {} with combined_street_id {}",
                    validation.id.unwrap(),
                    validation.combined_street_id.unwrap()
                )
            })?
        } else {
            // If there's no combined_street_id, that's an error - throw it
            return Err(anyhow::anyhow!(
                "Missing combined_street_id for validation ID {}",
                validation.id.unwrap()
            ));
        };

        // Add the validation to the appropriate group
        validations_by_old_normalized
            .entry(key)
            .or_default()
            .push(validation);
    }

    Ok(validations_by_old_normalized)
}

pub async fn get_simplified_validation_by_id(id: i32) -> Result<Option<CombinedStreetValidation>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT id, combined_street_id, action, action_details, 
        specific_similarity_percentage, global_similarity_percentage, 
        municipality_code, related_to_pr,
        related_to_qo, related_to_osm, 
        related_to_oda, related_to_dgeq, 
        related_to_rqa, related_to_rqrr, old_normalized, new_normalized
        FROM {}
        WHERE id = $1
        "#,
        table
    );

    let maybe_row = sqlx::query(&query).bind(id).fetch_optional(&pool).await?;

    // Convert the optional row to an optional CombinedStreetValidation
    let validation = maybe_row.map(|row: PgRow| CombinedStreetValidation {
        id: row.get("id"),
        combined_street_id: row.get("combined_street_id"),
        action: row.get("action"),
        action_details: row.get("action_details"),
        specific_similarity_percentage: row.get("specific_similarity_percentage"),
        global_similarity_percentage: row.get("global_similarity_percentage"),
        municipality_code: row.get("municipality_code"),
        related_to_pr: row.get("related_to_pr"),
        related_to_qo: row.get("related_to_qo"),
        related_to_osm: row.get("related_to_osm"),
        related_to_oda: row.get("related_to_oda"),
        related_to_dgeq: row.get("related_to_dgeq"),
        related_to_rqa: row.get("related_to_rqa"),
        related_to_rqrr: row.get("related_to_rqrr"),
        old_normalized: row.get("old_normalized"),
        new_normalized: row.get("new_normalized"),
    });

    Ok(validation)
}

pub async fn get_validation_by_id(id: i32) -> Result<Option<CombinedStreetValidation>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT id, combined_street_id, action, action_details, 
        specific_similarity_percentage, global_similarity_percentage, 
        municipality_code, related_to_pr,
        related_to_qo, related_to_osm, 
        related_to_oda, related_to_dgeq, 
        related_to_rqa, related_to_rqrr, old_normalized, new_normalized
        FROM {}
        WHERE id = $1
        "#,
        table
    );

    let maybe_row = sqlx::query(&query).bind(id).fetch_optional(&pool).await?;

    // Convert the optional row to an optional CombinedStreetValidation
    let validation = maybe_row.map(|row: PgRow| CombinedStreetValidation {
        id: row.get("id"),
        combined_street_id: row.get("combined_street_id"),
        action: row.get("action"),
        action_details: row.get("action_details"),
        specific_similarity_percentage: row.get("specific_similarity_percentage"),
        global_similarity_percentage: row.get("global_similarity_percentage"),
        municipality_code: row.get("municipality_code"),
        related_to_pr: row.get("related_to_pr"),
        related_to_qo: row.get("related_to_qo"),
        related_to_osm: row.get("related_to_osm"),
        related_to_oda: row.get("related_to_oda"),
        related_to_dgeq: row.get("related_to_dgeq"),
        related_to_rqa: row.get("related_to_rqa"),
        related_to_rqrr: row.get("related_to_rqrr"),
        old_normalized: row.get("old_normalized"),
        new_normalized: row.get("new_normalized"),
    });

    Ok(validation)
}

/// Delete combined street validations by old_normalized for a specific municipality
pub async fn delete_validations_by_old_normalized(
    old_normalized: &str,
    municipality_code: i32,
) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        DELETE FROM {}
        WHERE old_normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(old_normalized)
        .bind(municipality_code)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}
