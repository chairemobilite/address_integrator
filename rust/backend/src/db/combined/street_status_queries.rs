//! Status queries on the combined streets: ignored, errored and missing discriminator flags

use anyhow::Result;

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::combined::validations_queries::delete_validations_by_old_normalized;
use crate::db::get_shared_pool;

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
