use anyhow::Result;
use shared::types::combined_errors::CombinedError;
use sqlx::Row;
use std::collections::HashMap;

use crate::db::get_shared_pool;

/// Get the full combined errors table name from environment
fn get_full_combined_errors_table() -> String {
    let schema = std::env::var("DB_COMBINED_SCHEMA").expect("DB_COMBINED_SCHEMA not set");
    let table = std::env::var("DB_COMBINED_TABLE_STREETS_ERRORED")
        .expect("DB_COMBINED_TABLE_STREETS_ERRORED not set");
    format!("{}.{}", schema, table)
}

/// Insert a new errored street record
pub async fn insert_errored(errored_street: &CombinedError) -> Result<i32> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_errors_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            normalized, municipality_code, borough_code, reason,
            property_registry_name, openstreetmap_name, aq_route_name,
            stat_can_oda_name, quebec_odonym_name, dgeq_odonym_no_sequence,
            in_property_registry, in_quebec_odonyms, in_openstreetmap,
            in_stat_can_oda, in_dgeq, in_adresses_quebec
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16
        )
        RETURNING id
        "#,
        table
    );

    let record = sqlx::query(&query)
        .bind(&errored_street.normalized)
        .bind(errored_street.municipality_code)
        .bind(&errored_street.borough_code)
        .bind(&errored_street.reason)
        .bind(&errored_street.property_registry_name)
        .bind(&errored_street.openstreetmap_name)
        .bind(&errored_street.aq_route_name)
        .bind(&errored_street.stat_can_oda_name)
        .bind(&errored_street.quebec_odonym_name)
        .bind(errored_street.dgeq_odonym_no_sequence)
        .bind(errored_street.in_property_registry)
        .bind(errored_street.in_quebec_odonyms)
        .bind(errored_street.in_openstreetmap)
        .bind(errored_street.in_stat_can_oda)
        .bind(errored_street.in_dgeq)
        .bind(errored_street.in_adresses_quebec)
        .fetch_one(&pool)
        .await?;

    Ok(record.get("id"))
}

/// Get all errored streets for a specific municipality
pub async fn get_errored_by_normalized_by_municipality(
    municipality_code: Option<i32>,
) -> Result<HashMap<String, CombinedError>> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_errors_table();

    let (query, bind_municipality) = if let Some(code) = municipality_code {
        // Get errored streets for specific municipality
        (
            format!(
                r#"
                SELECT id, normalized, municipality_code, borough_code, reason,
                       property_registry_name, openstreetmap_name, aq_route_name,
                       stat_can_oda_name, quebec_odonym_name, dgeq_odonym_no_sequence,
                       in_property_registry, in_quebec_odonyms, in_openstreetmap,
                       in_stat_can_oda, in_dgeq, in_adresses_quebec
                FROM {}
                WHERE municipality_code = $1
                ORDER BY normalized
                "#,
                table
            ),
            Some(code),
        )
    } else {
        // Get all errored streets
        (
            format!(
                r#"
                SELECT id, normalized, municipality_code, borough_code, reason,
                       property_registry_name, openstreetmap_name, aq_route_name,
                       stat_can_oda_name, quebec_odonym_name, dgeq_odonym_no_sequence,
                       in_property_registry, in_quebec_odonyms, in_openstreetmap,
                       in_stat_can_oda, in_dgeq, in_adresses_quebec
                FROM {}
                ORDER BY normalized
                "#,
                table
            ),
            None,
        )
    };

    let rows = if let Some(code) = bind_municipality {
        sqlx::query(&query).bind(code).fetch_all(&pool).await?
    } else {
        sqlx::query(&query).fetch_all(&pool).await?
    };

    // Convert rows to CombinedError objects and create HashMap
    let mut errored_map: HashMap<String, CombinedError> = HashMap::new();
    for row in rows {
        let errored = CombinedError {
            id: row.get("id"),
            normalized: row.get("normalized"),
            municipality_code: row.get("municipality_code"),
            borough_code: row.get("borough_code"),
            reason: row.get("reason"),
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
        };
        errored_map.insert(errored.normalized.clone(), errored);
    }

    Ok(errored_map)
}

/// Delete errored street by normalized name for a specific municipality
pub async fn delete_errored_by_normalized(normalized: &str, municipality_code: i32) -> Result<u64> {
    let pool = get_shared_pool(None, Some(false)).await;
    let table = get_full_combined_errors_table();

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
