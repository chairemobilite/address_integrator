use anyhow::Result;
use shared::types::CombinedStreetMissingDiscriminator;
use sqlx::Row;
use std::collections::HashMap;

use crate::db::get_shared_pool;

/// Get the full table name for combined streets missing discriminator
fn get_full_combined_streets_missing_discriminator_table() -> String {
    let schema = std::env::var("DB_COMBINED_SCHEMA").expect("DB_COMBINED_SCHEMA not set");
    let table = std::env::var("DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR")
        .expect("DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR not set");
    format!("{}.{}", schema, table)
}

/// Insert a new missing discriminator street record
pub async fn insert_missing_discriminator(
    missing_discriminator: &CombinedStreetMissingDiscriminator,
) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_missing_discriminator_table();

    let query = format!(
        r#"
        INSERT INTO {} (normalized, municipality_code)
        VALUES ($1, $2)
        ON CONFLICT (normalized, municipality_code) DO UPDATE SET
            updated_at = NOW()
        RETURNING id
        "#,
        table
    );

    let row = sqlx::query(&query)
        .bind(&missing_discriminator.normalized)
        .bind(missing_discriminator.municipality_code)
        .fetch_one(&pool)
        .await?;

    let id: i32 = row.get("id");
    Ok(id)
}

/// Get missing discriminator streets by municipality
pub async fn get_missing_discriminator_by_normalized_by_municipality(
    municipality_code: Option<i32>,
) -> Result<HashMap<String, CombinedStreetMissingDiscriminator>> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_missing_discriminator_table();

    let (query, bind_municipality) = if let Some(_code) = municipality_code {
        (
            format!(
                r#"
                SELECT id, normalized, municipality_code
                FROM {}
                WHERE municipality_code = $1
                ORDER BY normalized
                "#,
                table
            ),
            true,
        )
    } else {
        (
            format!(
                r#"
                SELECT id, normalized, municipality_code
                FROM {}
                ORDER BY normalized
                "#,
                table
            ),
            false,
        )
    };

    let rows = if bind_municipality {
        sqlx::query(&query)
            .bind(municipality_code.unwrap())
            .fetch_all(&pool)
            .await?
    } else {
        sqlx::query(&query).fetch_all(&pool).await?
    };

    let mut missing_discriminators = HashMap::new();

    for row in rows {
        let id: i32 = row.get("id");
        let normalized: String = row.get("normalized");
        let municipality_code: i32 = row.get("municipality_code");

        let missing_discriminator = CombinedStreetMissingDiscriminator {
            id: Some(id),
            normalized: normalized.clone(),
            municipality_code,
        };

        missing_discriminators.insert(normalized, missing_discriminator);
    }

    Ok(missing_discriminators)
}

/// Delete missing discriminator by normalized name for a specific municipality
pub async fn delete_missing_discriminator_by_normalized(
    normalized: &str,
    municipality_code: i32,
) -> Result<u64> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_streets_missing_discriminator_table();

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
