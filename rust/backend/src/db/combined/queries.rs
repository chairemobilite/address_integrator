use anyhow::Result;
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::{CombinedStreet, CombinedStreetSimplified, CombinedStreetValidationSimplified};
use sqlx::postgres::PgRow;
use sqlx::Row;
use std::collections::HashMap;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Insert a new combined street record into the database
pub async fn insert_combined(street: &CombinedStreet) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            municipality_code, borough_code, corrected, normalized,
            generic, generic_normalized, specific, specific_normalized, determinant,
            determinant_normalized, orientation, orientation_normalized, postal_full_name,
            sign_name, postal_municipality_name, alt_names, is_number, number, number_suffix,
            property_registry_name, openstreetmap_name, aq_route_name,
            stat_can_oda_name, quebec_odonym_name, dgeq_odonym_no_sequence,
            in_property_registry, in_quebec_odonyms, in_openstreetmap, in_stat_can_oda,
            in_dgeq, in_adresses_quebec, note
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
            $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28,
            $29, $30, $31, $32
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
        .fetch_one(&pool)
        .await?;

    Ok(record.get("id"))
}

/// Record a street validation action in the database
pub async fn insert_validation(action: &CombinedStreetValidation) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_street_validations_table();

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

pub async fn get_validations_simplified_by_old_normalized_by_municipality(
    municipality_code: i32,
) -> Result<HashMap<String, Vec<CombinedStreetValidationSimplified>>> {
    let pool = get_shared_pool(None, Some(false)).await;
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
    let pool = get_shared_pool(None, Some(false)).await;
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
    let pool = get_shared_pool(None, Some(false)).await;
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
    let pool = get_shared_pool(None, Some(false)).await;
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
) -> Result<Vec<CombinedStreetSimplified>> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT 
            id, municipality_code, borough_code, normalized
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
        .map(|row| CombinedStreetSimplified {
            id: row.get("id"),
            municipality_code: row.get("municipality_code"),
            borough_code: row.get("borough_code"),
            normalized: row.get("normalized"),
        })
        .collect();

    Ok(streets)
}

/// Get all combined streets for a specific municipality
pub async fn get_combined_streets_by_municipality(
    municipality_code: i32,
) -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT 
            id, uuid::TEXT as uuid, municipality_code, borough_code, corrected, 
            normalized, generic, generic_normalized, specific, specific_normalized, 
            determinant, determinant_normalized, orientation, orientation_normalized, 
            postal_full_name, sign_name, postal_municipality_name, alt_names, 
            is_number, "number", number_suffix, property_registry_name, 
            openstreetmap_name, aq_route_name, stat_can_oda_name, 
            quebec_odonym_name, dgeq_odonym_no_sequence, in_property_registry, 
            in_quebec_odonyms, in_openstreetmap, in_stat_can_oda, in_dgeq, 
            in_adresses_quebec, note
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
        })
        .collect();

    Ok(streets)
}

/// Insert or update a combined street record
pub async fn upsert_combined(street: &CombinedStreet) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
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
                property_registry_name = CASE WHEN $14 IS NOT NULL THEN $14 ELSE {}.property_registry_street_name END,
                openstreetmap_name = CASE WHEN $15 IS NOT NULL THEN $15 ELSE {}.openstreetmap_name END,
                aq_route_name = CASE WHEN $16 IS NOT NULL THEN $16 ELSE {}.aq_route_name END,
                stat_can_oda_name = CASE WHEN $17 IS NOT NULL THEN $17 ELSE {}.stat_can_oda_name END,
                quebec_odonym_name = CASE WHEN $18 IS NOT NULL THEN $18 ELSE {}.quebec_odonym_name END,
                dgeq_odonym_no_sequence = CASE WHEN $19 IS NOT NULL THEN $19 ELSE {}.dgeq_odonym_no_sequence END,
                in_property_registry = CASE WHEN $20 IS TRUE THEN TRUE ELSE {}.in_property_registry END,
                in_quebec_odonyms = CASE WHEN $21 IS TRUE THEN TRUE ELSE {}.in_quebec_odonyms END,
                in_openstreetmap = CASE WHEN $22 IS TRUE THEN TRUE ELSE {}.in_openstreetmap END,
                in_stat_can_oda = CASE WHEN $23 IS TRUE THEN TRUE ELSE {}.in_stat_can_oda END,
                in_dgeq = CASE WHEN $24 IS TRUE THEN TRUE ELSE {}.in_dgeq END,
                in_adresses_quebec = CASE WHEN $25 IS TRUE THEN TRUE ELSE {}.in_adresses_quebec END,
            WHERE id = $27
            "#,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
            table,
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
            .bind(id)
            .execute(&pool)
            .await?;

        Ok(id)
    } else {
        // Street doesn't exist, insert new
        insert_combined(street).await
    }
}
