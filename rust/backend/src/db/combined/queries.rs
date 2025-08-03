use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm};
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::{CombinedStreet, CombinedStreetSimplified, CombinedStreetValidationSimplified};
use sqlx::postgres::PgRow;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Insert a new combined street record into the database
pub async fn insert_combined(
    street: &CombinedStreet,
    pool: &sqlx::Pool<sqlx::Postgres>,
) -> Result<i32> {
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
            property_registry_name, openstreetmap_name, aq_route_name,
            stat_can_oda_name, quebec_odonym_name, dgeq_odonym_no_sequence,
            in_property_registry, in_quebec_odonyms, in_openstreetmap, in_stat_can_oda,
            in_dgeq, in_adresses_quebec, note,
            is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
            $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28,
            $29, $30, $31, $32, $33, $34, $35, $36, $37, $38, $39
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
        .bind(&street.property_registry_name)
        .bind(&street.openstreetmap_name)
        .bind(&street.aq_route_name)
        .bind(&street.stat_can_oda_name)
        .bind(&street.quebec_odonym_name)
        .bind(street.dgeq_odonym_no_sequence)
        .bind(street.in_property_registry)
        .bind(street.in_quebec_odonyms)
        .bind(street.in_openstreetmap)
        .bind(street.in_stat_can_oda)
        .bind(street.in_dgeq)
        .bind(street.in_adresses_quebec)
        .bind(&street.note)
        .bind(street.is_ignored)
        .bind(&street.ignored_reason)
        .bind(street.is_errored)
        .bind(&street.error_reason)
        .bind(street.is_missing_discriminator)
        .fetch_one(pool)
        .await?;

    Ok(record.get("id"))
}

/// Record a street validation action in the database
pub async fn insert_validation(action: &CombinedStreetValidation) -> Result<i32> {
    let table = get_full_combined_street_validations_table();
    let pool = get_shared_pool(None).await;

    let query = format!(
        r#"
        INSERT INTO {} (
            combined_street_id, action, action_details, specific_similarity_percentage,
            global_similarity_percentage, municipality_code, related_to_property_registry,
            related_to_quebec_odonyms, related_to_openstreetmap, related_to_stat_can_oda,
            related_to_dgeq, related_to_adresses_quebec, old_normalized, new_normalized
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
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
        .bind(action.related_to_property_registry)
        .bind(action.related_to_quebec_odonyms)
        .bind(action.related_to_openstreetmap)
        .bind(action.related_to_stat_can_oda)
        .bind(action.related_to_dgeq)
        .bind(action.related_to_adresses_quebec)
        .bind(&action.old_normalized)
        .bind(&action.new_normalized)
        .fetch_one(&pool)
        .await?;

    Ok(record.get("id"))
}

/// Insert or update a validation record
pub async fn upsert_validation(action: &CombinedStreetValidation) -> Result<(i32, &'static str)> {
    let table = get_full_combined_street_validations_table();
    let pool = get_shared_pool(None).await;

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
        .fetch_optional(&pool)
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
                related_to_property_registry = CASE WHEN $5 THEN TRUE ELSE related_to_property_registry END,
                related_to_quebec_odonyms = CASE WHEN $6 THEN TRUE ELSE related_to_quebec_odonyms END,
                related_to_openstreetmap = CASE WHEN $7 THEN TRUE ELSE related_to_openstreetmap END,
                related_to_stat_can_oda = CASE WHEN $8 THEN TRUE ELSE related_to_stat_can_oda END,
                related_to_dgeq = CASE WHEN $9 THEN TRUE ELSE related_to_dgeq END,
                related_to_adresses_quebec = CASE WHEN $10 THEN TRUE ELSE related_to_adresses_quebec END,
                new_normalized = COALESCE($11, new_normalized)
            WHERE id = $12
            "#,
            table
        );

        sqlx::query(&update_query)
            .bind(&action.action)
            .bind(&action.action_details)
            .bind(action.specific_similarity_percentage)
            .bind(action.global_similarity_percentage)
            .bind(action.related_to_property_registry)
            .bind(action.related_to_quebec_odonyms)
            .bind(action.related_to_openstreetmap)
            .bind(action.related_to_stat_can_oda)
            .bind(action.related_to_dgeq)
            .bind(action.related_to_adresses_quebec)
            .bind(&action.new_normalized)
            .bind(id)
            .execute(&pool)
            .await?;

        Ok((id, "update"))
    } else {
        // Validation doesn't exist, insert new
        let id = insert_validation(action).await?;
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
        v.municipality_code, v.related_to_property_registry,
        v.related_to_quebec_odonyms, v.related_to_openstreetmap, 
        v.related_to_stat_can_oda, v.related_to_dgeq, 
        v.related_to_adresses_quebec, v.old_normalized, v.new_normalized,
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
            related_to_property_registry: row.get("related_to_property_registry"),
            related_to_quebec_odonyms: row.get("related_to_quebec_odonyms"),
            related_to_openstreetmap: row.get("related_to_openstreetmap"),
            related_to_stat_can_oda: row.get("related_to_stat_can_oda"),
            related_to_dgeq: row.get("related_to_dgeq"),
            related_to_adresses_quebec: row.get("related_to_adresses_quebec"),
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
        municipality_code, related_to_property_registry,
        related_to_quebec_odonyms, related_to_openstreetmap, 
        related_to_stat_can_oda, related_to_dgeq, 
        related_to_adresses_quebec, old_normalized, new_normalized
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
        related_to_property_registry: row.get("related_to_property_registry"),
        related_to_quebec_odonyms: row.get("related_to_quebec_odonyms"),
        related_to_openstreetmap: row.get("related_to_openstreetmap"),
        related_to_stat_can_oda: row.get("related_to_stat_can_oda"),
        related_to_dgeq: row.get("related_to_dgeq"),
        related_to_adresses_quebec: row.get("related_to_adresses_quebec"),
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
        municipality_code, related_to_property_registry,
        related_to_quebec_odonyms, related_to_openstreetmap, 
        related_to_stat_can_oda, related_to_dgeq, 
        related_to_adresses_quebec, old_normalized, new_normalized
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
        related_to_property_registry: row.get("related_to_property_registry"),
        related_to_quebec_odonyms: row.get("related_to_quebec_odonyms"),
        related_to_openstreetmap: row.get("related_to_openstreetmap"),
        related_to_stat_can_oda: row.get("related_to_stat_can_oda"),
        related_to_dgeq: row.get("related_to_dgeq"),
        related_to_adresses_quebec: row.get("related_to_adresses_quebec"),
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
            is_number, "number", number_suffix, property_registry_name,
            openstreetmap_name, aq_route_name, stat_can_oda_name,
            quebec_odonym_name, dgeq_odonym_no_sequence, in_property_registry,
            in_quebec_odonyms, in_openstreetmap, in_stat_can_oda, in_dgeq,
            in_adresses_quebec, note,
            is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator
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
            property_registry_name: row.get("property_registry_name"),
            openstreetmap_name: row.get("openstreetmap_name"),
            aq_route_name: row.get("aq_route_name"),
            stat_can_oda_name: row.get("stat_can_oda_name"),
            quebec_odonym_name: row.get("quebec_odonym_name"),
            dgeq_odonym_no_sequence: row.get("dgeq_odonym_no_sequence"),
            in_property_registry: row.get("in_property_registry"),
            in_quebec_odonyms: row.get("in_quebec_odonyms"),
            in_openstreetmap: row.get("in_openstreetmap"),
            in_stat_can_oda: row.get("in_stat_can_oda"),
            in_dgeq: row.get("in_dgeq"),
            in_adresses_quebec: row.get("in_adresses_quebec"),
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
            is_number, "number", number_suffix, property_registry_name,
            openstreetmap_name, aq_route_name, stat_can_oda_name,
            quebec_odonym_name, dgeq_odonym_no_sequence, in_property_registry,
            in_quebec_odonyms, in_openstreetmap, in_stat_can_oda, in_dgeq,
            in_adresses_quebec, note,
            is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator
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
            property_registry_name: row.get("property_registry_name"),
            openstreetmap_name: row.get("openstreetmap_name"),
            aq_route_name: row.get("aq_route_name"),
            stat_can_oda_name: row.get("stat_can_oda_name"),
            quebec_odonym_name: row.get("quebec_odonym_name"),
            dgeq_odonym_no_sequence: row.get("dgeq_odonym_no_sequence"),
            in_property_registry: row.get("in_property_registry"),
            in_quebec_odonyms: row.get("in_quebec_odonyms"),
            in_openstreetmap: row.get("in_openstreetmap"),
            in_stat_can_oda: row.get("in_stat_can_oda"),
            in_dgeq: row.get("in_dgeq"),
            in_adresses_quebec: row.get("in_adresses_quebec"),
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
    let pool = get_shared_pool(None).await;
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
        .fetch_optional(&pool)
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
                property_registry_name = COALESCE($20, property_registry_name),
                openstreetmap_name = COALESCE($21, openstreetmap_name),
                aq_route_name = COALESCE($22, aq_route_name),
                stat_can_oda_name = COALESCE($23, stat_can_oda_name),
                quebec_odonym_name = COALESCE($24, quebec_odonym_name),
                dgeq_odonym_no_sequence = COALESCE($25, dgeq_odonym_no_sequence),
                in_property_registry = CASE WHEN $26 THEN TRUE ELSE in_property_registry END,
                in_quebec_odonyms = CASE WHEN $27 THEN TRUE ELSE in_quebec_odonyms END,
                in_openstreetmap = CASE WHEN $28 THEN TRUE ELSE in_openstreetmap END,
                in_stat_can_oda = CASE WHEN $29 THEN TRUE ELSE in_stat_can_oda END,
                in_dgeq = CASE WHEN $30 THEN TRUE ELSE in_dgeq END,
                in_adresses_quebec = CASE WHEN $31 THEN TRUE ELSE in_adresses_quebec END,
                note = COALESCE($32, note),
                is_ignored = COALESCE($33, is_ignored),
                ignored_reason = COALESCE($34, ignored_reason),
                is_errored = COALESCE($35, is_errored),
                error_reason = COALESCE($36, error_reason),
                is_missing_discriminator = COALESCE($37, is_missing_discriminator)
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
            .bind(&street.property_registry_name)
            .bind(&street.openstreetmap_name)
            .bind(&street.aq_route_name)
            .bind(&street.stat_can_oda_name)
            .bind(&street.quebec_odonym_name)
            .bind(street.dgeq_odonym_no_sequence)
            .bind(street.in_property_registry)
            .bind(street.in_quebec_odonyms)
            .bind(street.in_openstreetmap)
            .bind(street.in_stat_can_oda)
            .bind(street.in_dgeq)
            .bind(street.in_adresses_quebec)
            .bind(&street.note)
            .bind(street.is_ignored)
            .bind(&street.ignored_reason)
            .bind(street.is_errored)
            .bind(&street.error_reason)
            .bind(street.is_missing_discriminator)
            .bind(id)
            .execute(&pool)
            .await?;

        Ok((id, "update"))
    } else {
        // Street doesn't exist, insert new
        let id = insert_combined(street, &pool).await?;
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
            ignored_reason = $3,
            updated_at = NOW()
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
            error_reason = $3,
            updated_at = NOW()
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
            is_missing_discriminator = true,
            updated_at = NOW()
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
            is_missing_discriminator = $6,
            updated_at = NOW()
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

/// Mark a street as ignored globally (for all municipalities where it exists)
pub async fn mark_street_ignored_globally(normalized: &str, reason: Option<&str>) -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        UPDATE {} SET
            is_ignored = true,
            ignored_reason = $2,
            updated_at = NOW()
        WHERE normalized = $1
        "#,
        table
    );

    let result = sqlx::query(&query)
        .bind(normalized)
        .bind(reason)
        .execute(&pool)
        .await?;

    Ok(result.rows_affected())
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

/// Create a global ignored street record (municipality_code = NULL)
pub async fn create_global_ignored_street(normalized: &str, reason: Option<&str>) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            municipality_code, corrected, normalized, is_number,
            in_property_registry, in_quebec_odonyms, in_openstreetmap,
            in_stat_can_oda, in_dgeq, in_adresses_quebec,
            is_ignored, ignored_reason, is_errored, is_missing_discriminator
        ) VALUES (
            NULL, $1, $2, false, false, false, false, false, false, false,
            true, $3, false, false
        )
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&query)
        .bind(normalized) // Use normalized as corrected for global ignores
        .bind(normalized)
        .bind(reason)
        .fetch_one(&pool)
        .await?;

    Ok(record.get("id"))
}

/// Update openstreetmap_name columns in combined_streets based on current OSM data
/// This function:
/// 1. Sets openstreetmap_name for combined_streets that match OSM data but don't have it set
/// 2. Clears openstreetmap_name for combined_streets that no longer exist in OSM data
/// 3. Updates in_openstreetmap flag accordingly
pub async fn update_openstreetmap_names_in_combined_streets(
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

    // 1. Update combined_streets that should have openstreetmap_name set
    let update_query = format!(
        r#"
        UPDATE {} 
        SET 
            openstreetmap_name = $2,
            in_openstreetmap = true
        WHERE 
            municipality_code = $1 
            AND normalized = $3
            AND (openstreetmap_name IS NULL OR openstreetmap_name != $2 OR in_openstreetmap = false)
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

    // 2. Clear openstreetmap_name for streets that no longer exist in OSM
    // Only do this if we have OSM data (to avoid clearing due to import errors)
    if !osm_normalized_to_name.is_empty() {
        let placeholders: Vec<String> = (0..osm_normalized_to_name.len())
            .map(|i| format!("${}", i + 2))
            .collect();

        let clear_query = format!(
            r#"
            UPDATE {} 
            SET 
                openstreetmap_name = NULL,
                in_openstreetmap = false
            WHERE 
                municipality_code = $1 
                AND openstreetmap_name IS NOT NULL
                AND normalized NOT IN ({})
            "#,
            combined_table,
            placeholders.join(", ")
        );

        let mut query_builder = sqlx::query(&clear_query).bind(municipality_code);
        for normalized in osm_normalized_to_name.keys() {
            query_builder = query_builder.bind(normalized);
        }

        let cleared_count = query_builder.execute(&pool).await?.rows_affected() as usize;

        (updated_count, cleared_count)
    } else {
        (updated_count, 0)
    };

    // Step 3: Update validation records to set related_to_openstreetmap = true
    // for ALL streets that have in_openstreetmap = true but validation records don't reflect this
    let validations_table = get_full_combined_street_validations_table();
    let update_validations_query = format!(
        r#"
        UPDATE {} cv
        SET 
            related_to_openstreetmap = true
        FROM {} cs
        WHERE 
            cv.combined_street_id = cs.id
            AND cs.municipality_code = $1
            AND cs.in_openstreetmap = true
            AND cv.related_to_openstreetmap = false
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

    Ok((updated_count, 0))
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
            AND cs.in_openstreetmap = true
            AND cs.in_dgeq = false
            AND cs.in_property_registry = false
            AND cs.in_adresses_quebec = false
            AND cs.in_quebec_odonyms = false
            AND cs.in_stat_can_oda = false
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
            AND csv.related_to_openstreetmap = true
            AND csv.related_to_dgeq = false
            AND csv.related_to_property_registry = false
            AND csv.related_to_adresses_quebec = false
            AND csv.related_to_quebec_odonyms = false
            AND csv.related_to_stat_can_oda = false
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
            AND cv.related_to_openstreetmap = true
            AND cv.related_to_dgeq = false
            AND cv.related_to_property_registry = false
            AND cv.related_to_adresses_quebec = false
            AND cv.related_to_quebec_odonyms = false
            AND cv.related_to_stat_can_oda = false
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
            AND cs.in_openstreetmap = true
            AND cs.in_dgeq = false
            AND cs.in_property_registry = false
            AND cs.in_adresses_quebec = false
            AND cs.in_quebec_odonyms = false
            AND cs.in_stat_can_oda = false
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
