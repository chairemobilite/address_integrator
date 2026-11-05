//! Status queries on the combined streets: ignored, errored and missing discriminator flags

use anyhow::Result;
use sqlx::Row;

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::combined::validations_queries::delete_validations_by_old_normalized;
use crate::db::get_shared_pool;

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
