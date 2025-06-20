use anyhow::Result;
use shared::types::CombinedStreetIgnored;
use sqlx::Row;
use std::collections::HashMap;

use crate::db::combined::connection::get_full_combined_streets_ignored_table;
use crate::db::get_shared_pool;

/// Get all ignored street names for a specific municipality and global ignores
pub async fn get_ignored_street_names_by_street_name_by_municipality(
    municipality_code: Option<i32>,
) -> Result<HashMap<String, CombinedStreetIgnored>> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    // Query to fetch both global ignores (municipality_code IS NULL) and municipality-specific ignores
    let query = format!(
        r#"
        SELECT 
            id,
            homogenized_street_name, 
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
        let homogenized_street_name: String = row.get("homogenized_street_name");
        let municipality_code: Option<i32> = row.get("municipality_code");
        let reason: Option<String> = row.get("reason");

        ignored_streets.insert(
            homogenized_street_name.clone(),
            CombinedStreetIgnored {
                id: Some(id),
                homogenized_street_name,
                municipality_code,
                reason,
            },
        );
    }

    Ok(ignored_streets)
}

/// Check if a street name is in the ignored list
pub async fn is_street_name_ignored(
    homogenized_street_name: &str,
    municipality_code: Option<i32>,
) -> Result<bool> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    // Query to check if the street name is ignored globally or for this municipality
    let query = format!(
        r#"
        SELECT COUNT(*) as count
        FROM {}
        WHERE homogenized_street_name = $1
        AND (municipality_code IS NULL OR municipality_code = $2)
        "#,
        table
    );

    let row = sqlx::query(&query)
        .bind(homogenized_street_name)
        .bind(municipality_code)
        .fetch_one(&pool)
        .await?;

    let count: i64 = row.get("count");
    Ok(count > 0)
}

/// Insert a new ignored street name or update if it already exists
pub async fn insert_ignored_street_name(ignored_street: &CombinedStreetIgnored) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_ignored_table();

    // Insert query with ON CONFLICT DO UPDATE
    let query = if ignored_street.municipality_code.is_some() {
        // For municipality-specific ignores
        format!(
            r#"
            INSERT INTO {} (
                homogenized_street_name, 
                municipality_code, 
                reason
            ) VALUES ($1, $2, $3)
            ON CONFLICT (homogenized_street_name, municipality_code) 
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
                homogenized_street_name, 
                municipality_code, 
                reason
            ) VALUES ($1, $2, $3)
            ON CONFLICT (homogenized_street_name) 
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
        .bind(&ignored_street.homogenized_street_name)
        .bind(ignored_street.municipality_code)
        .bind(&ignored_street.reason)
        .fetch_one(&pool)
        .await?;

    let id: i32 = row.get("id");
    Ok(id)
}
