use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm};
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::{CombinedStreet, CombinedStreetSimplified, CombinedStreetValidationSimplified};
use sqlx::postgres::{PgConnection, PgRow};
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Insert a new combined street record into the database
pub async fn insert_combined(street: &CombinedStreet, conn: &mut PgConnection) -> Result<i32> {
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            municipality_code, borough_code, corrected, normalized,
            generic, generic_normalized, specific, specific_normalized, determinant,
            determinant_normalized, orientation, orientation_normalized,
            discriminator, discriminator_normalized,
            postal_full_name, sign_name, postal_municipality_name, alt_names,
            is_number, number, number_suffix,
            pr_name, osm_name, rqa_name,
            oda_name, qo_name, dgeq_odonym_no_sequence,
            is_in_pr, is_in_qo, is_in_osm, is_in_oda,
            is_in_dgeq, is_in_rqa, note,
            is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator,
            rqrr_name, is_in_rqrr
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
            $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28,
            $29, $30, $31, $32, $33, $34, $35, $36, $37, $38, $39, $40, $41
        )
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&query)
        .bind(street.municipality_code)
        .bind(&street.borough_code)
        .bind(&street.corrected)
        .bind(&street.normalized)
        .bind(&street.generic)
        .bind(&street.generic_normalized)
        .bind(&street.specific)
        .bind(&street.specific_normalized)
        .bind(&street.determinant)
        .bind(&street.determinant_normalized)
        .bind(&street.orientation)
        .bind(&street.orientation_normalized)
        .bind(&street.discriminator)
        .bind(&street.discriminator_normalized)
        .bind(&street.postal_full_name)
        .bind(&street.sign_name)
        .bind(&street.postal_municipality_name)
        .bind(street.alt_names.as_deref())
        .bind(street.is_number)
        .bind(street.number)
        .bind(&street.number_suffix)
        .bind(&street.pr_name)
        .bind(&street.osm_name)
        .bind(&street.rqa_name)
        .bind(&street.oda_name)
        .bind(&street.qo_name)
        .bind(street.dgeq_odonym_no_sequence)
        .bind(street.is_in_pr)
        .bind(street.is_in_qo)
        .bind(street.is_in_osm)
        .bind(street.is_in_oda)
        .bind(street.is_in_dgeq)
        .bind(street.is_in_rqa)
        .bind(&street.note)
        .bind(street.is_ignored)
        .bind(&street.ignored_reason)
        .bind(street.is_errored)
        .bind(&street.error_reason)
        .bind(street.is_missing_discriminator)
        .bind(&street.rqrr_name)
        .bind(street.is_in_rqrr)
        .fetch_one(conn)
        .await?;

    Ok(record.get("id"))
}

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

/// Get all combined streets for a specific municipality (simplified for validation)
pub async fn get_combineds_simplified_by_municipality(
    municipality_code: i32,
) -> Result<HashMap<String, CombinedStreetSimplified>> {
    // key: normalized (including old_normalized), value: CombinedStreetSimplified
    let pool = get_shared_pool(None).await;
    let combined_table = get_full_combined_streets_table();
    let validations_table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT
            c.id,
            c.municipality_code,
            c.borough_code,
            c.normalized,
            v.old_normalized,
            v.action
        FROM {} c
		RIGHT JOIN {} v
		ON v.combined_street_id = c.id
        WHERE c.municipality_code = $1
        ORDER BY normalized
        "#,
        combined_table, validations_table,
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    // Convert rows to CombinedStreet objects
    let mut combineds: HashMap<String, CombinedStreetSimplified> = HashMap::new();
    for row in rows {
        let combined = CombinedStreetSimplified {
            id: row.get("id"),
            municipality_code: row.get("municipality_code"),
            borough_code: row.get("borough_code"),
            normalized: row.get("normalized"),
            old_normalized: row.get("old_normalized"),
            action: row.get("action"),
        };
        combineds.insert(combined.normalized.clone(), combined);
    }

    Ok(combineds)
}

/// Get all combined streets for a specific municipality
pub async fn get_combined_streets_by_municipality(
    municipality_code: i32,
) -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT 
            id, uuid::TEXT as uuid, municipality_code, borough_code, corrected,
            normalized, generic, generic_normalized, specific, specific_normalized,
            determinant, determinant_normalized, orientation, orientation_normalized,
            discriminator, discriminator_normalized,
            postal_full_name, sign_name, postal_municipality_name, alt_names,
            is_number, "number", number_suffix, pr_name,
            osm_name, rqa_name, oda_name,
            qo_name, dgeq_odonym_no_sequence, is_in_pr,
            is_in_qo, is_in_osm, is_in_oda, is_in_dgeq,
            is_in_rqa, note,
            is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator,
            rqrr_name, is_in_rqrr
        FROM {}
        WHERE municipality_code = $1
        ORDER BY normalized
        "#,
        table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    // Convert rows to CombinedStreet objects
    let streets = rows
        .into_iter()
        .map(|row| CombinedStreet {
            id: row.get("id"),
            uuid: row.get("uuid"),
            municipality_code: row.get("municipality_code"),
            borough_code: row.get("borough_code"),
            corrected: row.get("corrected"),
            normalized: row.get("normalized"),
            generic: row.get("generic"),
            generic_normalized: row.get("generic_normalized"),
            specific: row.get("specific"),
            specific_normalized: row.get("specific_normalized"),
            determinant: row.get("determinant"),
            determinant_normalized: row.get("determinant_normalized"),
            orientation: row.get("orientation"),
            orientation_normalized: row.get("orientation_normalized"),
            discriminator: row.get("discriminator"),
            discriminator_normalized: row.get("discriminator_normalized"),
            postal_full_name: row.get("postal_full_name"),
            sign_name: row.get("sign_name"),
            postal_municipality_name: row.get("postal_municipality_name"),
            alt_names: row.get("alt_names"),
            is_number: row.get("is_number"),
            number: row.get("number"),
            number_suffix: row.get("number_suffix"),
            pr_name: row.get("pr_name"),
            osm_name: row.get("osm_name"),
            rqa_name: row.get("rqa_name"),
            oda_name: row.get("oda_name"),
            qo_name: row.get("qo_name"),
            dgeq_odonym_no_sequence: row.get("dgeq_odonym_no_sequence"),
            is_in_pr: row.get("is_in_pr"),
            is_in_qo: row.get("is_in_qo"),
            is_in_osm: row.get("is_in_osm"),
            is_in_oda: row.get("is_in_oda"),
            is_in_dgeq: row.get("is_in_dgeq"),
            is_in_rqa: row.get("is_in_rqa"),
            rqrr_name: row.get("rqrr_name"),
            is_in_rqrr: row.get("is_in_rqrr"),
            note: row.get("note"),
            is_ignored: row.get("is_ignored"),
            ignored_reason: row.get("ignored_reason"),
            is_errored: row.get("is_errored"),
            error_reason: row.get("error_reason"),
            is_missing_discriminator: row.get("is_missing_discriminator"),
        })
        .collect();

    Ok(streets)
}

/// Get all global ignore/error/missing discriminator records (municipality_code IS NULL)
pub async fn get_global_ignored_combined_streets() -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT 
            id, uuid::TEXT as uuid, municipality_code, borough_code, corrected,
            normalized, generic, generic_normalized, specific, specific_normalized,
            determinant, determinant_normalized, orientation, orientation_normalized,
            discriminator, discriminator_normalized,
            postal_full_name, sign_name, postal_municipality_name, alt_names,
            is_number, "number", number_suffix, pr_name,
            osm_name, rqa_name, oda_name,
            qo_name, dgeq_odonym_no_sequence, is_in_pr,
            is_in_qo, is_in_osm, is_in_oda, is_in_dgeq,
            is_in_rqa, note,
            is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator,
            rqrr_name, is_in_rqrr
        FROM {}
        WHERE municipality_code IS NULL
        AND is_ignored = true
        ORDER BY normalized
        "#,
        table
    );

    let rows = sqlx::query(&query).fetch_all(&pool).await?;

    let streets = rows
        .into_iter()
        .map(|row| CombinedStreet {
            id: row.get("id"),
            uuid: row.get("uuid"),
            municipality_code: row.get("municipality_code"),
            borough_code: row.get("borough_code"),
            corrected: row.get("corrected"),
            normalized: row.get("normalized"),
            generic: row.get("generic"),
            generic_normalized: row.get("generic_normalized"),
            specific: row.get("specific"),
            specific_normalized: row.get("specific_normalized"),
            determinant: row.get("determinant"),
            determinant_normalized: row.get("determinant_normalized"),
            orientation: row.get("orientation"),
            orientation_normalized: row.get("orientation_normalized"),
            discriminator: row.get("discriminator"),
            discriminator_normalized: row.get("discriminator_normalized"),
            postal_full_name: row.get("postal_full_name"),
            sign_name: row.get("sign_name"),
            postal_municipality_name: row.get("postal_municipality_name"),
            alt_names: row.get("alt_names"),
            is_number: row.get("is_number"),
            number: row.get("number"),
            number_suffix: row.get("number_suffix"),
            pr_name: row.get("pr_name"),
            osm_name: row.get("osm_name"),
            rqa_name: row.get("rqa_name"),
            oda_name: row.get("oda_name"),
            qo_name: row.get("qo_name"),
            dgeq_odonym_no_sequence: row.get("dgeq_odonym_no_sequence"),
            is_in_pr: row.get("is_in_pr"),
            is_in_qo: row.get("is_in_qo"),
            is_in_osm: row.get("is_in_osm"),
            is_in_oda: row.get("is_in_oda"),
            is_in_dgeq: row.get("is_in_dgeq"),
            is_in_rqa: row.get("is_in_rqa"),
            rqrr_name: row.get("rqrr_name"),
            is_in_rqrr: row.get("is_in_rqrr"),
            note: row.get("note"),
            is_ignored: row.get("is_ignored"),
            ignored_reason: row.get("ignored_reason"),
            is_errored: row.get("is_errored"),
            error_reason: row.get("error_reason"),
            is_missing_discriminator: row.get("is_missing_discriminator"),
        })
        .collect();

    Ok(streets)
}

/// Insert or update a combined street record
pub async fn upsert_combined(street: &CombinedStreet) -> Result<(i32, &'static str)> {
    let mut conn = get_shared_pool(None).await.acquire().await?;
    upsert_combined_with_connection(street, &mut conn).await
}

/// Insert or update a combined street record on the given connection (or transaction)
pub async fn upsert_combined_with_connection(
    street: &CombinedStreet,
    conn: &mut PgConnection,
) -> Result<(i32, &'static str)> {
    let table = get_full_combined_streets_table();

    // Check if street already exists for this municipality and normalized name
    let check_query = format!(
        r#"
        SELECT id FROM {}
        WHERE municipality_code = $1 AND normalized = $2
        LIMIT 1
        "#,
        table
    );

    let maybe_existing = sqlx::query(&check_query)
        .bind(street.municipality_code)
        .bind(&street.normalized)
        .fetch_optional(&mut *conn)
        .await?;

    if let Some(row) = maybe_existing {
        // Street exists, update it
        let id: i32 = row.get("id");
        let update_query = format!(
            r#"
            UPDATE {} SET
                borough_code = COALESCE($1, borough_code),
                corrected = COALESCE($2, corrected),
                generic = COALESCE($3, generic),
                generic_normalized = COALESCE($4, generic_normalized),
                specific = COALESCE($5, specific),
                specific_normalized = COALESCE($6, specific_normalized),
                determinant = COALESCE($7, determinant),
                determinant_normalized = COALESCE($8, determinant_normalized),
                orientation = COALESCE($9, orientation),
                orientation_normalized = COALESCE($10, orientation_normalized),
                discriminator = COALESCE($11, discriminator),
                discriminator_normalized = COALESCE($12, discriminator_normalized),
                postal_full_name = COALESCE($13, postal_full_name),
                sign_name = COALESCE($14, sign_name),
                postal_municipality_name = COALESCE($15, postal_municipality_name),
                alt_names = COALESCE($16, alt_names),
                is_number = COALESCE($17, is_number),
                "number" = COALESCE($18, "number"),
                number_suffix = COALESCE($19, number_suffix),
                pr_name = COALESCE($20, pr_name),
                osm_name = COALESCE($21, osm_name),
                rqa_name = COALESCE($22, rqa_name),
                oda_name = COALESCE($23, oda_name),
                qo_name = COALESCE($24, qo_name),
                dgeq_odonym_no_sequence = COALESCE($25, dgeq_odonym_no_sequence),
                is_in_pr = CASE WHEN $26 THEN TRUE ELSE is_in_pr END,
                is_in_qo = CASE WHEN $27 THEN TRUE ELSE is_in_qo END,
                is_in_osm = CASE WHEN $28 THEN TRUE ELSE is_in_osm END,
                is_in_oda = CASE WHEN $29 THEN TRUE ELSE is_in_oda END,
                is_in_dgeq = CASE WHEN $30 THEN TRUE ELSE is_in_dgeq END,
                is_in_rqa = CASE WHEN $31 THEN TRUE ELSE is_in_rqa END,
                note = COALESCE($32, note),
                is_ignored = COALESCE($33, is_ignored),
                ignored_reason = COALESCE($34, ignored_reason),
                is_errored = COALESCE($35, is_errored),
                error_reason = COALESCE($36, error_reason),
                is_missing_discriminator = COALESCE($37, is_missing_discriminator),
                rqrr_name = COALESCE($39, rqrr_name),
                is_in_rqrr = CASE WHEN $40 THEN TRUE ELSE is_in_rqrr END
            WHERE id = $38
            "#,
            table
        );

        sqlx::query(&update_query)
            .bind(&street.borough_code)
            .bind(&street.corrected)
            .bind(&street.generic)
            .bind(&street.generic_normalized)
            .bind(&street.specific)
            .bind(&street.specific_normalized)
            .bind(&street.determinant)
            .bind(&street.determinant_normalized)
            .bind(&street.orientation)
            .bind(&street.orientation_normalized)
            .bind(&street.discriminator)
            .bind(&street.discriminator_normalized)
            .bind(&street.postal_full_name)
            .bind(&street.sign_name)
            .bind(&street.postal_municipality_name)
            .bind(&street.alt_names)
            .bind(street.is_number)
            .bind(street.number)
            .bind(&street.number_suffix)
            .bind(&street.pr_name)
            .bind(&street.osm_name)
            .bind(&street.rqa_name)
            .bind(&street.oda_name)
            .bind(&street.qo_name)
            .bind(street.dgeq_odonym_no_sequence)
            .bind(street.is_in_pr)
            .bind(street.is_in_qo)
            .bind(street.is_in_osm)
            .bind(street.is_in_oda)
            .bind(street.is_in_dgeq)
            .bind(street.is_in_rqa)
            .bind(&street.note)
            .bind(street.is_ignored)
            .bind(&street.ignored_reason)
            .bind(street.is_errored)
            .bind(&street.error_reason)
            .bind(street.is_missing_discriminator)
            .bind(id)
            .bind(&street.rqrr_name)
            .bind(street.is_in_rqrr)
            .execute(&mut *conn)
            .await?;

        Ok((id, "update"))
    } else {
        // Street doesn't exist, insert new
        let id = insert_combined(street, conn).await?;
        Ok((id, "insert"))
    }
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

/// Delete the combined streets of the municipality saved automatically with `details` (perfect
/// matches) for these old normalized names, unless they also have another validation
/// Returns the number of combined streets deleted
pub async fn delete_automatic_combined(
    municipality_code: i32,
    old_normalizeds: &[String],
    details: &str,
) -> Result<u64> {
    let query = format!(
        r#"
        WITH deleted AS (
            DELETE FROM {validations}
            WHERE municipality_code = $1 AND old_normalized = ANY($2) AND action_details = $3
            RETURNING combined_street_id
        )
        DELETE FROM {streets} s
        WHERE s.id IN (SELECT combined_street_id FROM deleted)
            AND NOT EXISTS (
                SELECT 1 FROM {validations} v
                WHERE v.combined_street_id = s.id AND v.action_details IS DISTINCT FROM $3
            )
        "#,
        validations = get_full_combined_street_validations_table(),
        streets = get_full_combined_streets_table(),
    );
    let result = sqlx::query(&query)
        .bind(municipality_code)
        .bind(old_normalizeds)
        .bind(details)
        .execute(&get_shared_pool(None).await)
        .await?;
    Ok(result.rows_affected())
}

/// Delete combined street by normalized name for a specific municipality
pub async fn delete_combined_by_normalized(
    normalized: &str,
    municipality_code: i32,
) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        DELETE FROM {}
        WHERE normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}

/// Mark a street as ignored
pub async fn mark_street_ignored(
    normalized: &str,
    municipality_code: i32,
    reason: Option<&str>,
) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        UPDATE {} SET
            is_ignored = true,
            ignored_reason = $3
        WHERE normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .bind(reason)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}

/// Mark a street as errored
pub async fn mark_street_errored(
    normalized: &str,
    municipality_code: i32,
    reason: Option<&str>,
) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        UPDATE {} SET
            is_errored = true,
            error_reason = $3
        WHERE normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .bind(reason)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}

/// Mark a street as missing discriminator
pub async fn mark_street_missing_discriminator(
    normalized: &str,
    municipality_code: i32,
) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        UPDATE {} SET
            is_missing_discriminator = true
        WHERE normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}

/// Check if a street is ignored
pub async fn is_street_ignored(normalized: &str, municipality_code: i32) -> Result<bool> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT is_ignored FROM {}
        WHERE normalized = $1 AND municipality_code = $2
        LIMIT 1
        "#,
        table
    );

    let row = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .fetch_optional(&pool)
        .await?;

    Ok(row.map(|r| r.get::<bool, _>("is_ignored")).unwrap_or(false))
}

/// Check if a street is errored
pub async fn is_street_errored(normalized: &str, municipality_code: i32) -> Result<bool> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT is_errored FROM {}
        WHERE normalized = $1 AND municipality_code = $2
        LIMIT 1
        "#,
        table
    );

    let row = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .fetch_optional(&pool)
        .await?;

    Ok(row.map(|r| r.get::<bool, _>("is_errored")).unwrap_or(false))
}

/// Check if a street is missing discriminator
pub async fn is_street_missing_discriminator(
    normalized: &str,
    municipality_code: i32,
) -> Result<bool> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT is_missing_discriminator FROM {}
        WHERE normalized = $1 AND municipality_code = $2
        LIMIT 1
        "#,
        table
    );

    let row = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .fetch_optional(&pool)
        .await?;

    Ok(row
        .map(|r| r.get::<bool, _>("is_missing_discriminator"))
        .unwrap_or(false))
}

/// Create a minimal combined street record for status-only entries
/// This is used when we have ignored/errored/missing_discriminator entries
/// that don't yet exist in combined_streets
pub async fn create_minimal_combined_street(
    normalized: &str,
    municipality_code: i32,
    borough_code: Option<&str>,
) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    // Check if record already exists
    let existing_query = format!(
        r#"
        SELECT id FROM {}
        WHERE normalized = $1 AND municipality_code = $2
        LIMIT 1
        "#,
        table
    );

    if let Some(row) = sqlx::query(&existing_query)
        .bind(normalized)
        .bind(municipality_code)
        .fetch_optional(&pool)
        .await?
    {
        // Record already exists, return its ID
        return Ok(row.get("id"));
    }

    // Create minimal record with required fields
    let insert_query = format!(
        r#"
        INSERT INTO {} (
            municipality_code, borough_code, normalized
        ) VALUES (
            $1, $2, $3
        )
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&insert_query)
        .bind(municipality_code)
        .bind(borough_code)
        .bind(normalized)
        .fetch_one(&pool)
        .await?;

    Ok(record.get("id"))
}

/// Get streets that exist in status tables but not in combined_streets
/// This helps identify orphaned status entries that need minimal records created
pub async fn get_orphaned_status_entries(
    municipality_code: Option<i32>,
) -> Result<Vec<(String, i32, Option<String>)>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    // Build the environment variable names for the status tables
    let ignored_table = format!(
        "{}.{}",
        std::env::var("DB_COMBINED_SCHEMA").expect("DB_COMBINED_SCHEMA not set"),
        std::env::var("DB_COMBINED_TABLE_STREETS_IGNORED")
            .expect("DB_COMBINED_TABLE_STREETS_IGNORED not set")
    );
    let errored_table = format!(
        "{}.{}",
        std::env::var("DB_COMBINED_SCHEMA").expect("DB_COMBINED_SCHEMA not set"),
        std::env::var("DB_COMBINED_TABLE_STREETS_ERRORED")
            .expect("DB_COMBINED_TABLE_STREETS_ERRORED not set")
    );
    let missing_discriminator_table = format!(
        "{}.{}",
        std::env::var("DB_COMBINED_SCHEMA").expect("DB_COMBINED_SCHEMA not set"),
        std::env::var("DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR")
            .expect("DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR not set")
    );

    let municipality_filter = if municipality_code.is_some() {
        "AND (status.municipality_code = $1 OR status.municipality_code IS NULL)"
    } else {
        ""
    };

    let query = format!(
        r#"
        WITH status_entries AS (
            SELECT normalized, municipality_code, 'ignored' as status_type, NULL::text as borough_code
            FROM "{}" 
            WHERE municipality_code IS NOT NULL
            
            UNION ALL
            
            SELECT normalized, municipality_code, 'errored' as status_type, borough_code
            FROM "{}"
            
            UNION ALL
            
            SELECT normalized, municipality_code, 'missing_discriminator' as status_type, NULL::text as borough_code  
            FROM "{}"
        )
        SELECT DISTINCT status.normalized, status.municipality_code, status.borough_code
        FROM status_entries status
        LEFT JOIN {} c ON (
            c.normalized = status.normalized AND 
            c.municipality_code = status.municipality_code
        )
        WHERE c.id IS NULL {}
        ORDER BY status.municipality_code, status.normalized
        "#,
        ignored_table, errored_table, missing_discriminator_table, table, municipality_filter
    );

    let rows = if let Some(code) = municipality_code {
        sqlx::query(&query).bind(code).fetch_all(&pool).await?
    } else {
        sqlx::query(&query).fetch_all(&pool).await?
    };

    let orphaned_entries = rows
        .into_iter()
        .map(|row| {
            let normalized: String = row.get("normalized");
            let municipality_code: i32 = row.get("municipality_code");
            let borough_code: Option<String> = row.get("borough_code");
            (normalized, municipality_code, borough_code)
        })
        .collect();

    Ok(orphaned_entries)
}

/// Create or update a combined street record with status flags
/// This is a convenience function that handles both creating missing records
/// and setting status flags in one operation
pub async fn upsert_combined_street_with_status(
    normalized: &str,
    municipality_code: i32,
    borough_code: Option<&str>,
    is_ignored: bool,
    ignored_reason: Option<&str>,
    is_errored: bool,
    error_reason: Option<&str>,
    is_missing_discriminator: bool,
) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    // First, ensure the record exists
    let id = create_minimal_combined_street(normalized, municipality_code, borough_code).await?;

    // Then update the status flags
    let update_query = format!(
        r#"
        UPDATE {} SET
            is_ignored = $2,
            ignored_reason = $3,
            is_errored = $4,
            error_reason = $5,
            is_missing_discriminator = $6
        WHERE id = $1
        "#,
        table
    );

    sqlx::query(&update_query)
        .bind(id)
        .bind(is_ignored)
        .bind(ignored_reason)
        .bind(is_errored)
        .bind(error_reason)
        .bind(is_missing_discriminator)
        .execute(&pool)
        .await?;

    Ok(id)
}

/// Upsert a street as ignored globally (updates existing records to NULL municipality_code, or creates new global ignore record)
pub async fn upsert_street_ignored_globally(normalized: &str, reason: Option<&str>) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    // First, try to update existing records to set municipality_code = NULL
    let update_query = format!(
        r#"
        UPDATE {} SET
            is_ignored = true,
            ignored_reason = $2,
            municipality_code = NULL
        WHERE normalized = $1
        "#,
        table
    );

    let update_result = sqlx::query(&update_query)
        .bind(normalized)
        .bind(reason)
        .execute(&pool)
        .await?;

    let updated_rows = update_result.rows_affected();

    // If no existing records were found, create a new global ignore record
    if updated_rows == 0 {
        let insert_query = format!(
            r#"
            INSERT INTO {} (
                municipality_code, normalized, is_ignored, ignored_reason
            ) VALUES (
                NULL, $1, true, $2
            )
            "#,
            table
        );

        sqlx::query(&insert_query)
            .bind(normalized)
            .bind(reason)
            .execute(&pool)
            .await?;

        Ok(1) // Return 1 to indicate one record was created
    } else {
        Ok(updated_rows)
    }
}

/// Remove ignore status from a street (handles both global and municipality-specific ignores)
pub async fn remove_ignore_status(normalized: &str, municipality_code: Option<i32>) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = if let Some(_code) = municipality_code {
        // Remove ignore status for specific municipality
        format!(
            r#"
            UPDATE {} SET
                is_ignored = false,
                ignored_reason = NULL
            WHERE normalized = $1 AND municipality_code = $2
            "#,
            table
        )
    } else {
        // Remove ignore status for global ignores (municipality_code IS NULL)
        format!(
            r#"
            UPDATE {} SET
                is_ignored = false,
                ignored_reason = NULL
            WHERE normalized = $1 AND municipality_code IS NULL
            "#,
            table
        )
    };

    let result = if let Some(code) = municipality_code {
        sqlx::query(&query)
            .bind(normalized)
            .bind(code)
            .execute(&pool)
            .await?
    } else {
        sqlx::query(&query).bind(normalized).execute(&pool).await?
    };

    Ok(result.rows_affected())
}

/// Remove error status from a street
pub async fn remove_error_status(normalized: &str, municipality_code: i32) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        UPDATE {} SET
            is_errored = false,
            error_reason = NULL
        WHERE normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}

/// Remove missing discriminator status from a street
pub async fn remove_missing_discriminator_status(
    normalized: &str,
    municipality_code: i32,
) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        UPDATE {} SET
            is_missing_discriminator = false
        WHERE normalized = $1 AND municipality_code = $2
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
}

/// Clear all statuses and validation actions for a street
/// This removes ignore, error, missing discriminator statuses and all validation records
pub async fn clear_all_street_statuses(normalized: &str, municipality_code: i32) -> Result<()> {
    // Remove ignore status (both global and municipality-specific)
    remove_ignore_status(normalized, Some(municipality_code)).await?;
    remove_ignore_status(normalized, None).await?;

    // Remove error status
    remove_error_status(normalized, municipality_code).await?;

    // Remove missing discriminator status
    remove_missing_discriminator_status(normalized, municipality_code).await?;

    // Delete all validation records for this street
    delete_validations_by_old_normalized(normalized, municipality_code).await?;

    Ok(())
}

/// Check if a street name has any globally ignored entries that didn't get migrated
/// This helps identify global ignores that need manual intervention
pub async fn get_unmatched_global_ignores() -> Result<Vec<(String, Option<String>)>> {
    let pool = get_shared_pool(None).await;

    // Build the environment variable names for the ignored table
    let ignored_table = format!(
        "{}.{}",
        std::env::var("DB_COMBINED_SCHEMA").expect("DB_COMBINED_SCHEMA not set"),
        std::env::var("DB_COMBINED_TABLE_STREETS_IGNORED")
            .expect("DB_COMBINED_TABLE_STREETS_IGNORED not set")
    );
    let combined_table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT DISTINCT i.normalized, i.reason
        FROM "{}" i
        LEFT JOIN {} c ON c.normalized = i.normalized
        WHERE i.municipality_code IS NULL 
        AND c.id IS NULL
        ORDER BY i.normalized
        "#,
        ignored_table, combined_table
    );

    let rows = sqlx::query(&query).fetch_all(&pool).await?;

    let unmatched = rows
        .into_iter()
        .map(|row| {
            let normalized: String = row.get("normalized");
            let reason: Option<String> = row.get("reason");
            (normalized, reason)
        })
        .collect();

    Ok(unmatched)
}

/// Update osm_name columns in combined_streets based on current OSM data
/// This function:
/// 1. Sets osm_name for combined_streets that match OSM data but don't have it set
/// 2. Clears osm_name for combined_streets that no longer exist in OSM data
/// 3. Updates is_in_osm flag accordingly
pub async fn update_osm_names_in_combined_streets(
    municipality_code: i32,
) -> Result<(usize, usize)> {
    let pool = get_shared_pool(None).await;
    let combined_table = get_full_combined_streets_table();

    // Get current OSM street data for this municipality
    let osm_streets = crate::db::openstreetmap::queries::fetch_streets_by_municipality_code(
        municipality_code,
        false,
    )
    .await?;

    if osm_streets.is_empty() {
        return Ok((0, 0));
    }

    // Create a map of normalized -> street_name for OSM data
    let mut osm_normalized_to_name: HashMap<String, String> = HashMap::new();
    for osm_street in &osm_streets {
        let parsed_street =
            crate::utils::street_names::parse_street(&osm_street.street_name, municipality_code)?;
        osm_normalized_to_name.insert(parsed_street.normalized, osm_street.street_name.clone());
    }

    // 1. Update combined_streets that should have osm_name set
    let update_query = format!(
        r#"
        UPDATE {} 
        SET 
            osm_name = $2,
            is_in_osm = true
        WHERE 
            municipality_code = $1 
            AND normalized = $3
            AND (osm_name IS NULL OR osm_name != $2 OR is_in_osm = false)
        "#,
        combined_table
    );

    let mut updated_count = 0;
    for (normalized, osm_name) in &osm_normalized_to_name {
        let rows_affected = sqlx::query(&update_query)
            .bind(municipality_code)
            .bind(osm_name)
            .bind(normalized)
            .execute(&pool)
            .await?
            .rows_affected();

        updated_count += rows_affected as usize;
    }

    // 2. Clear osm_name for streets that no longer exist in OSM
    // Only do this if we have OSM data (to avoid clearing due to import errors)
    let cleared_count = if !osm_normalized_to_name.is_empty() {
        let placeholders: Vec<String> = (0..osm_normalized_to_name.len())
            .map(|i| format!("${}", i + 2))
            .collect();

        let clear_query = format!(
            r#"
            UPDATE {} 
            SET 
                osm_name = NULL,
                is_in_osm = false
            WHERE 
                municipality_code = $1 
                AND osm_name IS NOT NULL
                AND normalized NOT IN ({})
            "#,
            combined_table,
            placeholders.join(", ")
        );

        let mut query_builder = sqlx::query(&clear_query).bind(municipality_code);
        for normalized in osm_normalized_to_name.keys() {
            query_builder = query_builder.bind(normalized);
        }

        query_builder.execute(&pool).await?.rows_affected() as usize
    } else {
        0
    };

    // Step 3: Update validation records to set related_to_osm = true
    // for ALL streets that have is_in_osm = true but validation records don't reflect this
    let validations_table = get_full_combined_street_validations_table();
    let update_validations_query = format!(
        r#"
        UPDATE {} cv
        SET 
            related_to_osm = true
        FROM {} cs
        WHERE 
            cv.combined_street_id = cs.id
            AND cs.municipality_code = $1
            AND cs.is_in_osm = true
            AND cv.related_to_osm = false
        "#,
        validations_table, combined_table
    );

    let validations_updated = sqlx::query(&update_validations_query)
        .bind(municipality_code)
        .execute(&pool)
        .await?
        .rows_affected() as usize;

    if validations_updated > 0 {
        println!(
            "   Updated {} validation record(s) to reflect OSM presence",
            validations_updated
        );
    }

    Ok((updated_count, cleared_count))
}

/// Clean up obsolete validation actions for OSM-only streets that no longer exist
/// This function identifies combined_streets records that:
/// 1. Only exist in OSM (not in other sources)  
/// 2. Have validation actions (ignored, errored, etc.)
/// 3. No longer exist in current OSM data
/// And removes them to prevent cluttering the validation interface
pub async fn cleanup_obsolete_osm_validations(municipality_code: i32) -> Result<usize> {
    let pool = get_shared_pool(None).await;
    let combined_table = get_full_combined_streets_table();

    // Get current OSM street data for this municipality
    let osm_streets = crate::db::openstreetmap::queries::fetch_streets_by_municipality_code(
        municipality_code,
        false,
    )
    .await?;

    // Create a set of normalized names that currently exist in OSM
    let mut current_osm_normalized: HashSet<String> = HashSet::new();
    for osm_street in &osm_streets {
        let parsed_street =
            crate::utils::street_names::parse_street(&osm_street.street_name, municipality_code)?;
        current_osm_normalized.insert(parsed_street.normalized);
    }

    let validations_table = get_full_combined_street_validations_table();

    // Create normalized names list for SQL query
    let osm_normalized_list: Vec<String> = current_osm_normalized.into_iter().collect();

    // Only proceed if we have current OSM data to compare against
    if osm_normalized_list.is_empty() {
        println!(
            "   No current OSM data found for municipality {}",
            municipality_code
        );
        return Ok(0);
    }

    println!("   Found {} current OSM streets", osm_normalized_list.len());

    // Create placeholders for the normalized names
    let placeholders: Vec<String> = (0..osm_normalized_list.len())
        .map(|i| format!("${}", i + 2))
        .collect();

    // Find normalized names that will be deleted (those not in current OSM data)
    let current_osm_set: HashSet<String> = osm_normalized_list.iter().cloned().collect();

    // Get all normalized names from combined_streets that could be affected
    let all_combined_query = format!(
        r#"
        SELECT DISTINCT normalized
        FROM {} cs
        WHERE cs.municipality_code = $1
            AND cs.is_in_osm = true
            AND cs.is_in_dgeq = false
            AND cs.is_in_pr = false
            AND cs.is_in_rqa = false
            AND cs.is_in_qo = false
            AND cs.is_in_oda = false
        ORDER BY normalized
        "#,
        combined_table
    );

    let all_normalized: Vec<String> = sqlx::query_scalar(&all_combined_query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    println!(
        "   Found {} OSM-only combined_streets records",
        all_normalized.len()
    );

    // Find which ones will be deleted (not in current OSM)
    let to_delete: Vec<String> = all_normalized
        .into_iter()
        .filter(|normalized| !current_osm_set.contains(normalized))
        .collect();

    println!(
        "   {} streets would be deleted (not in current OSM)",
        to_delete.len()
    );

    // Also check for obsolete validation actions
    let obsolete_validations_query = format!(
        r#"
        SELECT csv.id, csv.old_normalized, csv.action
        FROM {} csv
        WHERE csv.municipality_code = $1
            AND csv.related_to_osm = true
            AND csv.related_to_dgeq = false
            AND csv.related_to_pr = false
            AND csv.related_to_rqa = false
            AND csv.related_to_rqrr = false
            AND csv.related_to_qo = false
            AND csv.related_to_oda = false
            AND csv.old_normalized IS NOT NULL
        ORDER BY csv.old_normalized
        "#,
        validations_table
    );

    let obsolete_validations: Vec<(i32, String, String)> =
        sqlx::query_as(&obsolete_validations_query)
            .bind(municipality_code)
            .fetch_all(&pool)
            .await?;

    let obsolete_validation_ids: Vec<i32> = obsolete_validations
        .iter()
        .filter(|(_, old_normalized, _)| !current_osm_set.contains(old_normalized))
        .map(|(id, _, _)| *id)
        .collect();

    println!(
        "   Found {} obsolete validation actions (original street names no longer in OSM)",
        obsolete_validation_ids.len()
    );

    if !obsolete_validation_ids.is_empty() {
        println!("   Obsolete validation actions:");
        for (id, old_normalized, action) in &obsolete_validations {
            if !current_osm_set.contains(old_normalized) {
                println!(
                    "     - ID {}: {} '{}' (no longer in OSM)",
                    id, action, old_normalized
                );
            }
        }
    }

    if to_delete.is_empty() && obsolete_validation_ids.is_empty() {
        println!("   All OSM-only combined_streets still exist in current OSM data");
        return Ok(0);
    }

    // Show user what will be deleted
    println!(
        "   Will delete {} obsolete OSM validation(s):",
        to_delete.len()
    );
    for normalized in &to_delete {
        println!("     • {}", normalized);
    }
    println!();

    // Ask for confirmation
    let theme = ColorfulTheme::default();
    let confirmed = Confirm::with_theme(&theme)
        .with_prompt("Delete these obsolete validation records?")
        .default(false)
        .interact()?;

    if !confirmed {
        println!("   Cleanup cancelled by user");
        return Ok(0);
    }

    // Execute both deletes in a single transaction for consistency
    let mut transaction = pool.begin().await?;

    // First delete obsolete validation records for OSM-only streets that no longer exist
    let delete_validations_query = format!(
        r#"
        DELETE FROM {} cv
        WHERE cv.municipality_code = $1
            AND cv.related_to_osm = true
            AND cv.related_to_dgeq = false
            AND cv.related_to_pr = false
            AND cv.related_to_rqa = false
            AND cv.related_to_rqrr = false
            AND cv.related_to_qo = false
            AND cv.related_to_oda = false
            AND cv.old_normalized NOT IN ({})
        "#,
        validations_table,
        placeholders.join(", ")
    );

    let mut validation_query = sqlx::query(&delete_validations_query).bind(municipality_code);
    for normalized in &osm_normalized_list {
        validation_query = validation_query.bind(normalized);
    }

    let validations_deleted = validation_query
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Then delete obsolete combined_streets records for OSM-only streets that no longer exist
    let delete_combined_query = format!(
        r#"
        DELETE FROM {} cs
        WHERE cs.municipality_code = $1
            AND cs.is_in_osm = true
            AND cs.is_in_dgeq = false
            AND cs.is_in_pr = false
            AND cs.is_in_rqa = false
            AND cs.is_in_qo = false
            AND cs.is_in_oda = false
            AND cs.normalized NOT IN ({})
        "#,
        combined_table,
        placeholders.join(", ")
    );

    let mut combined_query = sqlx::query(&delete_combined_query).bind(municipality_code);
    for normalized in &osm_normalized_list {
        combined_query = combined_query.bind(normalized);
    }

    let combined_deleted = combined_query
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Commit the transaction
    transaction.commit().await?;

    let deleted_count = combined_deleted as usize;

    if deleted_count > 0 || validations_deleted > 0 {
        println!(
            "   Cleaned up {} obsolete OSM street(s), {} related validation records",
            deleted_count, validations_deleted
        );
    }

    Ok(deleted_count)
}

/// Get combined streets with "keep" validation action for a specific municipality
pub async fn get_combined_streets_with_keep_action(
    municipality_code: i32,
) -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool(None).await;
    let streets_table = get_full_combined_streets_table();
    let validations_table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT DISTINCT
            s.id, s.uuid::TEXT as uuid, s.municipality_code, s.borough_code, s.corrected,
            s.normalized, s.generic, s.generic_normalized, s.specific, s.specific_normalized,
            s.determinant, s.determinant_normalized, s.orientation, s.orientation_normalized,
            s.discriminator, s.discriminator_normalized,
            s.postal_full_name, s.sign_name, s.postal_municipality_name, s.alt_names,
            s.is_number, s."number", s.number_suffix, s.pr_name,
            s.osm_name, s.rqa_name, s.oda_name,
            s.qo_name, s.dgeq_odonym_no_sequence, s.is_in_pr,
            s.is_in_qo, s.is_in_osm, s.is_in_oda, s.is_in_dgeq,
            s.is_in_rqa, s.note,
            s.is_ignored, s.ignored_reason, s.is_errored, s.error_reason, s.is_missing_discriminator,
            s.rqrr_name, s.is_in_rqrr
        FROM {} s
        LEFT JOIN {} v ON s.id = v.combined_street_id
        WHERE s.municipality_code = $1
            AND (v.action = 'keep' OR (s.is_missing_discriminator IS TRUE AND v.action IS NULL))
            AND s.is_ignored IS FALSE
            AND s.is_errored IS FALSE
            /* AND s.is_missing_discriminator IS FALSE */ /* For now we accept with missing discriminators since DGEQ will include the correct postal municipality name */
        ORDER BY s.specific_normalized, s.normalized
        "#,
        streets_table, validations_table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    // Convert rows to CombinedStreet objects
    let streets = rows
        .into_iter()
        .map(|row| CombinedStreet {
            id: row.get("id"),
            uuid: row.get("uuid"),
            municipality_code: row.get("municipality_code"),
            borough_code: row.get("borough_code"),
            corrected: row.get("corrected"),
            normalized: row.get("normalized"),
            generic: row.get("generic"),
            generic_normalized: row.get("generic_normalized"),
            specific: row.get("specific"),
            specific_normalized: row.get("specific_normalized"),
            determinant: row.get("determinant"),
            determinant_normalized: row.get("determinant_normalized"),
            orientation: row.get("orientation"),
            orientation_normalized: row.get("orientation_normalized"),
            discriminator: row.get("discriminator"),
            discriminator_normalized: row.get("discriminator_normalized"),
            postal_full_name: row.get("postal_full_name"),
            sign_name: row.get("sign_name"),
            postal_municipality_name: row.get("postal_municipality_name"),
            alt_names: row.get("alt_names"),
            is_number: row.get("is_number"),
            number: row.get("number"),
            number_suffix: row.get("number_suffix"),
            pr_name: row.get("pr_name"),
            osm_name: row.get("osm_name"),
            rqa_name: row.get("rqa_name"),
            oda_name: row.get("oda_name"),
            qo_name: row.get("qo_name"),
            dgeq_odonym_no_sequence: row.get("dgeq_odonym_no_sequence"),
            is_in_pr: row.get("is_in_pr"),
            is_in_qo: row.get("is_in_qo"),
            is_in_osm: row.get("is_in_osm"),
            is_in_oda: row.get("is_in_oda"),
            is_in_dgeq: row.get("is_in_dgeq"),
            is_in_rqa: row.get("is_in_rqa"),
            rqrr_name: row.get("rqrr_name"),
            is_in_rqrr: row.get("is_in_rqrr"),
            note: row.get("note"),
            is_ignored: row.get("is_ignored"),
            ignored_reason: row.get("ignored_reason"),
            is_errored: row.get("is_errored"),
            error_reason: row.get("error_reason"),
            is_missing_discriminator: row.get("is_missing_discriminator"),
        })
        .collect();

    Ok(streets)
}
