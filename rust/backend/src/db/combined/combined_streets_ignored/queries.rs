use anyhow::Result;
use shared::types::CombinedStreetIgnored;
use sqlx::Row;
use std::collections::HashMap;

use crate::db::combined::connection::get_full_combined_streets_ignored_table;
use crate::db::get_shared_pool;

/// Get all ignored street names for a specific municipality and global ignores
pub async fn get_ignored_by_normalized_by_municipality(
    municipality_code: Option<i32>,
) -> Result<HashMap<String, CombinedStreetIgnored>> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    // Query to fetch both global ignores (municipality_code IS NULL) and municipality-specific ignores
    let query = format!(
        r#"
        SELECT 
            id,
            normalized, 
            municipality_code, 
            reason
        FROM {}
        WHERE municipality_code IS NULL OR municipality_code = $1
        "#,
        table
    );

    let mut ignored_streets = HashMap::new();
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    for row in rows {
        let id: i32 = row.get("id");
        let normalized: String = row.get("normalized");
        let municipality_code: Option<i32> = row.get("municipality_code");
        let reason: Option<String> = row.get("reason");

        ignored_streets.insert(
            normalized.clone(),
            CombinedStreetIgnored {
                id: Some(id),
                normalized,
                municipality_code,
                reason,
            },
        );
    }

    Ok(ignored_streets)
}

/// Check if a street name is in the ignored list
pub async fn is_ignored(normalized: &str, municipality_code: Option<i32>) -> Result<bool> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    // Query to check if the street name is ignored globally or for this municipality
    let query = format!(
        r#"
        SELECT COUNT(*) as count
        FROM {}
        WHERE normalized = $1
        AND (municipality_code IS NULL OR municipality_code = $2)
        "#,
        table
    );

    let row = sqlx::query(&query)
        .bind(normalized)
        .bind(municipality_code)
        .fetch_one(&pool)
        .await?;

    let count: i64 = row.get("count");
    Ok(count > 0)
}

/// Insert a new ignored street name or update if it already exists
pub async fn insert_ignored(ignored_street: &CombinedStreetIgnored) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    // Insert query with ON CONFLICT DO UPDATE
    let query = if ignored_street.municipality_code.is_some() {
        // For municipality-specific ignores
        format!(
            r#"
            INSERT INTO {} (
                normalized, 
                municipality_code, 
                reason
            ) VALUES ($1, $2, $3)
            ON CONFLICT (normalized, municipality_code) 
            WHERE municipality_code IS NOT NULL
            DO UPDATE SET 
                reason = $3,
                updated_at = NOW()
            RETURNING id
            "#,
            table
        )
    } else {
        // For global ignores
        format!(
            r#"
            INSERT INTO {} (
                normalized, 
                municipality_code, 
                reason
            ) VALUES ($1, $2, $3)
            ON CONFLICT (normalized) 
            WHERE municipality_code IS NULL
            DO UPDATE SET 
                reason = $3,
                updated_at = NOW()
            RETURNING id
            "#,
            table
        )
    };

    let row = sqlx::query(&query)
        .bind(&ignored_street.normalized)
        .bind(ignored_street.municipality_code)
        .bind(&ignored_street.reason)
        .fetch_one(&pool)
        .await?;

    let id: i32 = row.get("id");
    Ok(id)
}

/// Delete ignored street by normalized name for a specific municipality or globally
pub async fn delete_ignored_by_normalized(
    normalized: &str,
    municipality_code: Option<i32>,
) -> Result<u64> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    let query = if let Some(_code) = municipality_code {
        format!(
            r#"
            DELETE FROM {}
            WHERE normalized = $1 AND municipality_code = $2
            "#,
            table
        )
    } else {
        format!(
            r#"
            DELETE FROM {}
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
