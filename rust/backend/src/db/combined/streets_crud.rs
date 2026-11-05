use anyhow::Result;
use shared::types::{CombinedStreet, CombinedStreetSimplified};
use sqlx::postgres::PgConnection;
use sqlx::Row;
use std::collections::HashMap;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Columns selected for a full `CombinedStreet` (matching its `FromRow` fields)
const COMBINED_STREET_COLUMNS: &str = r#"
    id, uuid::TEXT AS uuid, municipality_code, borough_code, corrected,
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
"#;

/// SELECT list of a full `CombinedStreet`
///
/// * `prefix` - Table alias with its dot (`"s."`), or `""` without alias
fn combined_street_columns(prefix: &str) -> String {
    COMBINED_STREET_COLUMNS
        .split(',')
        .map(|column| format!("{prefix}{}", column.trim()))
        .collect::<Vec<_>>()
        .join(", ")
}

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
        SELECT {}
        FROM {}
        WHERE municipality_code = $1
        ORDER BY normalized
        "#,
        combined_street_columns(""),
        table
    );

    let streets = sqlx::query_as::<_, CombinedStreet>(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    Ok(streets)
}

/// Get all global ignore/error/missing discriminator records (municipality_code IS NULL)
pub async fn get_global_ignored_combined_streets() -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool(None).await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT {}
        FROM {}
        WHERE municipality_code IS NULL
        AND is_ignored = true
        ORDER BY normalized
        "#,
        combined_street_columns(""),
        table
    );

    let streets = sqlx::query_as::<_, CombinedStreet>(&query)
        .fetch_all(&pool)
        .await?;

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

/// Get combined streets with "keep" validation action for a specific municipality
pub async fn get_combined_streets_with_keep_action(
    municipality_code: i32,
) -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool(None).await;
    let streets_table = get_full_combined_streets_table();
    let validations_table = get_full_combined_street_validations_table();

    let query = format!(
        r#"
        SELECT DISTINCT {}
        FROM {} s
        LEFT JOIN {} v ON s.id = v.combined_street_id
        WHERE s.municipality_code = $1
            AND (v.action = 'keep' OR (s.is_missing_discriminator IS TRUE AND v.action IS NULL))
            AND s.is_ignored IS FALSE
            AND s.is_errored IS FALSE
            /* AND s.is_missing_discriminator IS FALSE */ /* For now we accept with missing discriminators since DGEQ will include the correct postal municipality name */
        ORDER BY s.specific_normalized, s.normalized
        "#,
        combined_street_columns("s."),
        streets_table,
        validations_table
    );

    let streets = sqlx::query_as::<_, CombinedStreet>(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    Ok(streets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combined_street_columns() {
        let cases = [
            ("", "id", "uuid::TEXT AS uuid", "is_in_rqrr"),
            ("s.", "s.id", "s.uuid::TEXT AS uuid", "s.is_in_rqrr"),
        ];
        for (prefix, first, second, last) in cases {
            let columns = combined_street_columns(prefix);
            let columns: Vec<&str> = columns.split(", ").collect();
            assert_eq!(columns.len(), 43, "prefix {prefix:?}");
            assert_eq!(columns[0], first, "prefix {prefix:?}");
            assert_eq!(columns[1], second, "prefix {prefix:?}");
            assert_eq!(columns[42], last, "prefix {prefix:?}");
        }
    }
}
