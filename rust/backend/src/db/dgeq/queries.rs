use anyhow::Result;
use sqlx::Row;

use super::connection::{get_full_municipalities_table, get_pool};

/// A simplified municipality record for autocomplete
#[derive(Debug, Clone)]
pub struct Municipality {
    pub no_sequence: i32,
    pub name: String,
    pub sortable_name: String,
    pub code: Option<String>,
}

/// Search municipalities by name or code prefix with autocomplete functionality
/// Returns up to `limit` municipalities that match the search term
/// Requires at least 2 characters in the search term
/// Searches in: name, sortable_name, and code fields
pub async fn search_municipalities(search_term: &str, limit: usize) -> Result<Vec<Municipality>> {
    if search_term.len() < 2 {
        return Ok(Vec::new());
    }

    let pool = get_pool().await;
    let table_name = get_full_municipalities_table();

    // Search name, sortable_name, and code fields, case-insensitive
    // Use ILIKE for case-insensitive pattern matching
    let query = format!(
        r#"
        SELECT no_sequence, name, sortable_name, code
        FROM {}
        WHERE LOWER(name) LIKE LOWER($1) 
           OR LOWER(sortable_name) LIKE LOWER($1)
           OR LOWER(COALESCE(code, '')) LIKE LOWER($1)
        ORDER BY 
            CASE 
                WHEN LOWER(COALESCE(code, '')) LIKE LOWER($2) THEN 1
                WHEN LOWER(name) LIKE LOWER($2) THEN 2
                WHEN LOWER(sortable_name) LIKE LOWER($2) THEN 3
                ELSE 4
            END,
            CASE 
                WHEN code IS NOT NULL THEN code
                ELSE name
            END
        LIMIT $3
        "#,
        table_name
    );

    let search_pattern = format!("{}%", search_term);
    let exact_pattern = format!("{}", search_term);

    let rows = sqlx::query(&query)
        .bind(&search_pattern)
        .bind(&exact_pattern)
        .bind(limit as i64)
        .fetch_all(pool)
        .await?;

    let municipalities = rows
        .into_iter()
        .map(|row| Municipality {
            no_sequence: row.get("no_sequence"),
            name: row.get("name"),
            sortable_name: row.get("sortable_name"),
            code: row.get("code"),
        })
        .collect();

    Ok(municipalities)
}

/// Search municipalities specifically by code prefix
/// Returns up to `limit` municipalities that match the code search term
/// Requires at least 2 characters in the search term
pub async fn search_municipalities_by_code(
    search_term: &str,
    limit: usize,
) -> Result<Vec<Municipality>> {
    if search_term.len() < 2 {
        return Ok(Vec::new());
    }

    let pool = get_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        r#"
        SELECT no_sequence, name, sortable_name, code
        FROM {}
        WHERE LOWER(COALESCE(code, '')) LIKE LOWER($1)
        ORDER BY 
            CASE 
                WHEN LOWER(COALESCE(code, '')) = LOWER($2) THEN 1
                WHEN LOWER(COALESCE(code, '')) LIKE LOWER($3) THEN 2
                ELSE 3
            END,
            code,
            name
        LIMIT $4
        "#,
        table_name
    );

    let search_pattern = format!("{}%", search_term);
    let exact_pattern = search_term.to_string();

    let rows = sqlx::query(&query)
        .bind(&search_pattern)
        .bind(&exact_pattern)
        .bind(&search_pattern)
        .bind(limit as i64)
        .fetch_all(pool)
        .await?;

    let municipalities = rows
        .into_iter()
        .map(|row| Municipality {
            no_sequence: row.get("no_sequence"),
            name: row.get("name"),
            sortable_name: row.get("sortable_name"),
            code: row.get("code"),
        })
        .collect();

    Ok(municipalities)
}

/// Get a municipality by its sequence number
pub async fn get_municipality_by_sequence(no_sequence: i32) -> Result<Option<Municipality>> {
    let pool = get_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        r#"
        SELECT no_sequence, name, sortable_name, code
        FROM {}
        WHERE no_sequence = $1
        "#,
        table_name
    );

    let row = sqlx::query(&query)
        .bind(no_sequence)
        .fetch_optional(pool)
        .await?;

    Ok(row.map(|row| Municipality {
        no_sequence: row.get("no_sequence"),
        name: row.get("name"),
        sortable_name: row.get("sortable_name"),
        code: row.get("code"),
    }))
}

/// Get a municipality by its exact code
pub async fn get_municipality_by_code(code: &str) -> Result<Option<Municipality>> {
    let pool = get_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        r#"
        SELECT no_sequence, name, sortable_name, code
        FROM {}
        WHERE LOWER(COALESCE(code, '')) = LOWER($1)
        "#,
        table_name
    );

    let row = sqlx::query(&query).bind(code).fetch_optional(pool).await?;

    Ok(row.map(|row| Municipality {
        no_sequence: row.get("no_sequence"),
        name: row.get("name"),
        sortable_name: row.get("sortable_name"),
        code: row.get("code"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_search_municipalities_empty_term() {
        let result = search_municipalities("", 10).await.unwrap();
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_search_municipalities_short_term() {
        let result = search_municipalities("a", 10).await.unwrap();
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_search_municipalities_by_code_empty_term() {
        let result = search_municipalities_by_code("", 10).await.unwrap();
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_search_municipalities_by_code_short_term() {
        let result = search_municipalities_by_code("1", 10).await.unwrap();
        assert!(result.is_empty());
    }

    // Note: These tests would require a test database with actual data
    // For now, they just test the basic functionality without database connection
}
