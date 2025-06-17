use anyhow::Result;
use sqlx::Row;

use super::connection::{get_full_municipalities_table, get_pool};
use crate::utils::municipality::parse_municipality_code;

/// A municipality record for CLI display and operations
#[derive(Debug, Clone)]
pub struct Municipality {
    pub id: i32,
    pub code: String,
    pub code_int: Option<i32>,
    pub name: String,
}

impl Municipality {
    pub fn display_name(&self) -> String {
        format!("{} ({})", self.name, self.code)
    }
}

/// Search municipalities by name with fuzzy matching
/// Returns up to `limit` municipalities that match the search term
/// Requires at least 2 characters in the search term
/// Searches using case-insensitive LIKE pattern matching
pub async fn search_municipalities(search_term: &str, limit: usize) -> Result<Vec<Municipality>> {
    search_municipalities_with_pool(search_term, limit, None).await
}

/// Search municipalities by name with fuzzy matching with optional custom pool
/// Returns up to `limit` municipalities that match the search term
/// Requires at least 2 characters in the search term
/// Searches using case-insensitive LIKE pattern matching
pub async fn search_municipalities_with_pool(
    search_term: &str,
    limit: usize,
    custom_pool: Option<&sqlx::Pool<sqlx::Postgres>>,
) -> Result<Vec<Municipality>> {
    if search_term.len() < 2 {
        return Ok(Vec::new());
    }

    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };
    let table_name = get_full_municipalities_table();

    let query = format!(
        r#"
        SELECT id, code, code_int, name 
        FROM {} 
        WHERE LOWER(name) LIKE LOWER($1) 
        ORDER BY 
            CASE 
                WHEN LOWER(name) LIKE LOWER($2) THEN 1
                WHEN LOWER(name) LIKE LOWER($3) THEN 2
                ELSE 3
            END,
            name
        LIMIT $4
        "#,
        table_name
    );

    let search_pattern = format!("%{}%", search_term);
    let starts_with_pattern = format!("{}%", search_term);
    let exact_pattern = search_term.to_string();

    let rows = sqlx::query(&query)
        .bind(&search_pattern)
        .bind(&starts_with_pattern)
        .bind(&exact_pattern)
        .bind(limit as i64)
        .fetch_all(pool)
        .await?;

    let municipalities = rows
        .into_iter()
        .map(|row| Municipality {
            id: row.get("id"),
            code: row.get("code"),
            code_int: row.get("code_int"),
            name: row.get("name"),
        })
        .collect();

    Ok(municipalities)
}

/// Get municipality by exact code
/// Returns the municipality with the specified code, if it exists
/// Parses the input code to integer and queries against code_int to handle zero-padded values
pub async fn get_municipality_by_code(code: &str) -> Result<Option<Municipality>> {
    get_municipality_by_code_with_pool(code, None).await
}

/// Get municipality by exact code with optional custom pool
/// Returns the municipality with the specified code, if it exists
/// Parses the input code to integer and queries against code_int to handle zero-padded values
pub async fn get_municipality_by_code_with_pool(
    code: &str,
    custom_pool: Option<&sqlx::Pool<sqlx::Postgres>>,
) -> Result<Option<Municipality>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };
    let table_name = get_full_municipalities_table();

    // Parse the code to integer to handle zero-padded values
    let code_int = parse_municipality_code(code)?;

    let query = format!(
        "SELECT id, code, code_int, name FROM {} WHERE code_int = $1",
        table_name
    );

    let row = sqlx::query(&query)
        .bind(code_int)
        .fetch_optional(pool)
        .await?;

    Ok(row.map(|row| Municipality {
        id: row.get("id"),
        code: row.get("code"),
        code_int: row.get("code_int"),
        name: row.get("name"),
    }))
}

/// Get municipality by ID
/// Returns the municipality with the specified ID, if it exists
pub async fn get_municipality_by_id(id: i32) -> Result<Option<Municipality>> {
    get_municipality_by_id_with_pool(id, None).await
}

/// Get municipality by ID with optional custom pool
/// Returns the municipality with the specified ID, if it exists
pub async fn get_municipality_by_id_with_pool(
    id: i32,
    custom_pool: Option<&sqlx::Pool<sqlx::Postgres>>,
) -> Result<Option<Municipality>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };
    let table_name = get_full_municipalities_table();

    let query = format!(
        "SELECT id, code, code_int, name FROM {} WHERE id = $1",
        table_name
    );

    let row = sqlx::query(&query).bind(id).fetch_optional(pool).await?;

    Ok(row.map(|row| Municipality {
        id: row.get("id"),
        code: row.get("code"),
        code_int: row.get("code_int"),
        name: row.get("name"),
    }))
}

/// Get count of municipalities matching search term
/// Useful for providing feedback about search results before full query
pub async fn get_municipality_count(search_term: &str) -> Result<i64> {
    if search_term.len() < 2 {
        return Ok(0);
    }

    let pool = get_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        "SELECT COUNT(*) as count FROM {} WHERE LOWER(name) LIKE LOWER($1)",
        table_name
    );

    let search_pattern = format!("%{}%", search_term);
    let row = sqlx::query(&query)
        .bind(&search_pattern)
        .fetch_one(pool)
        .await?;

    Ok(row.get("count"))
}

/// Parse municipality from display name format "Name (Code)"
/// Returns tuple of (name, code) if parsing is successful
pub fn parse_municipality_from_display(display_name: &str) -> Option<(String, String)> {
    if let Some(pos) = display_name.rfind(" (") {
        let name = display_name[..pos].to_string();
        let code_part = &display_name[pos + 2..];
        if let Some(end_pos) = code_part.find(')') {
            let code = code_part[..end_pos].to_string();
            return Some((name, code));
        }
    }
    None
}

/// Get municipality from display name format "Name (Code)"
/// Convenience function that parses display name and looks up by code
pub async fn get_municipality_from_display(display_name: &str) -> Result<Option<Municipality>> {
    if let Some((_name, code)) = parse_municipality_from_display(display_name) {
        get_municipality_by_code(&code).await
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_municipality_from_display() {
        assert_eq!(
            parse_municipality_from_display("Montréal (66023)"),
            Some(("Montréal".to_string(), "66023".to_string()))
        );
        assert_eq!(
            parse_municipality_from_display("Saint-Jean-sur-Richelieu (56083)"),
            Some(("Saint-Jean-sur-Richelieu".to_string(), "56083".to_string()))
        );
        assert_eq!(parse_municipality_from_display("Invalid"), None);
        assert_eq!(parse_municipality_from_display("No code here"), None);
    }

    #[test]
    fn test_municipality_display_name() {
        let municipality = Municipality {
            id: 1,
            code: "66023".to_string(),
            code_int: Some(66023),
            name: "Montréal".to_string(),
        };
        assert_eq!(municipality.display_name(), "Montréal (66023)");
    }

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
    async fn test_get_municipality_count_empty_term() {
        let result = get_municipality_count("").await.unwrap();
        assert_eq!(result, 0);
    }

    #[tokio::test]
    async fn test_get_municipality_count_short_term() {
        let result = get_municipality_count("a").await.unwrap();
        assert_eq!(result, 0);
    }

    #[tokio::test]
    async fn test_get_municipality_by_code_with_zero_padding() {
        // Test that zero-padded codes work correctly
        // This test assumes the database might have codes like "01234" that should match input "1234"
        // Since we're using code_int, both "01234" and "1234" should resolve to the same integer value

        // This test would need actual database data to work properly
        // For now, we just test that the function doesn't crash with zero-padded input
        let result = get_municipality_by_code("01234").await;
        assert!(result.is_ok()); // Should not crash, even if no municipality found

        let result = get_municipality_by_code("1234").await;
        assert!(result.is_ok()); // Should not crash, even if no municipality found
    }
}
