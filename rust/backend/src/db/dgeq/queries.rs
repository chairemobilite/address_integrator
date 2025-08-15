use anyhow::Result;
use sqlx::{Pool, Postgres, Row};

use crate::db::dgeq::connection::{
    get_full_addresses_table, get_full_municipalities_table, get_full_odonyms_table,
    get_full_postal_codes_table,
};
use crate::db::get_shared_pool;

/// A simplified municipality record for autocomplete
#[derive(Debug, Clone)]
pub struct Municipality {
    pub no_sequence: i32,
    pub name: String,
    pub sortable_name: String,
    pub code: Option<String>,
}

/// Postal information for an address from DGEQ
#[derive(Debug, Clone)]
pub struct PostalAddressInfo {
    pub postal_code: Option<String>,
    pub postal_municipality_name: Option<String>,
}

/// Search municipalities by name or code prefix with autocomplete functionality
/// Returns up to `limit` municipalities that match the search term
/// Requires at least 2 characters in the search term
/// Searches in: name, sortable_name, and code fields
pub async fn search_municipalities(search_term: &str, limit: usize) -> Result<Vec<Municipality>> {
    if search_term.len() < 2 {
        return Ok(Vec::new());
    }

    let pool = get_shared_pool(None).await;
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
        .fetch_all(&pool)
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

    let pool = get_shared_pool(None).await;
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
        .fetch_all(&pool)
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
    let pool = get_shared_pool(None).await;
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
        .fetch_optional(&pool)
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
    let pool = get_shared_pool(None).await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        r#"
        SELECT no_sequence, name, sortable_name, code
        FROM {}
        WHERE LOWER(COALESCE(code, '')) = LOWER($1)
        "#,
        table_name
    );

    let row = sqlx::query(&query).bind(code).fetch_optional(&pool).await?;

    Ok(row.map(|row| Municipality {
        no_sequence: row.get("no_sequence"),
        name: row.get("name"),
        sortable_name: row.get("sortable_name"),
        code: row.get("code"),
    }))
}

/// Simple street name record from DGEQ
#[derive(Debug, Clone)]
pub struct DgeqStreet {
    pub municipality_code: i32, // Municipality code from municipalities table
    pub street_name: String,    // Using full_name_normal from odonyms
    pub dgeq_odonym_no_sequence: i32, // Using no_sequence from odonyms
    pub address_count: Option<i32>, // Count of addresses for this street
}

/// Fetch street names from DGEQ by municipality code
pub async fn fetch_streets_by_municipality_code(municipality_code: i32) -> Result<Vec<DgeqStreet>> {
    let pool = get_shared_pool(None).await;

    let odonyms_table = get_full_odonyms_table();
    let municipalities_table = get_full_municipalities_table();

    // Query to get distinct street names from DGEQ odonyms with address counts
    // Join with municipalities to get the municipality code and addresses to get counts
    let addresses_table =
        std::env::var("DB_DGEQ_TABLE_ADDRESSES").unwrap_or_else(|_| "addresses".to_string());
    let schema = std::env::var("DB_DGEQ_SCHEMA").unwrap_or_else(|_| "dgeq".to_string());
    let full_addresses_table = format!("\"{}\".\"{}\"", schema, addresses_table);

    let query = format!(
        r#"
        SELECT
            m.code_int as municipality_code,
            o.full_name_normal as street_name,
            o.no_sequence as dgeq_odonym_no_sequence,
            COUNT(a.no_sequence)::INTEGER as address_count
        FROM {} o
        INNER JOIN {} m ON o.no_sequence_municipality = m.no_sequence
        LEFT JOIN {} a ON o.no_sequence = a.no_sequence_odonym
        WHERE m.code_int = $1 
          AND o.full_name_normal IS NOT NULL 
          AND o.full_name_normal != ''
        GROUP BY m.code_int, o.full_name_normal, o.no_sequence
        ORDER BY street_name
        "#,
        odonyms_table, municipalities_table, full_addresses_table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = DgeqStreet {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            dgeq_odonym_no_sequence: row.get("dgeq_odonym_no_sequence"),
            address_count: Some(row.get("address_count")),
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

/// Search street names from DGEQ by name pattern and optional municipality code
pub async fn search_streets_by_pattern(
    name_pattern: &str,
    municipality_code: Option<i32>,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DgeqStreet>, sqlx::Error> {
    let pool = match pool {
        Some(pool) => pool,
        None => &get_shared_pool(None).await,
    };
    let odonyms_table = get_full_odonyms_table();

    let mut query_builder = sqlx::QueryBuilder::new(format!(
        "SELECT o.no_sequence, m.code_int as municipality_code, o.full_name_normal as street_name
         FROM {} o
         INNER JOIN {} m ON o.no_sequence_municipality = m.no_sequence
         WHERE o.full_name_normal ILIKE $1",
        odonyms_table,
        get_full_municipalities_table()
    ));

    if let Some(code) = municipality_code {
        query_builder.push(" AND m.code_int = ");
        query_builder.push_bind(code);
    }

    query_builder.push(" ORDER BY o.full_name_normal");

    if let Some(limit) = limit {
        query_builder.push(" LIMIT ");
        query_builder.push_bind(limit);
    }

    let query = query_builder.build();

    let rows = query
        .bind(format!("%{}%", name_pattern))
        .fetch_all(pool)
        .await?;

    let street_names = rows
        .into_iter()
        .map(|row| {
            Ok(DgeqStreet {
                municipality_code: row.try_get("municipality_code")?,
                street_name: row.try_get("street_name")?,
                dgeq_odonym_no_sequence: row.try_get("dgeq_odonym_no_sequence")?,
                address_count: None, // Will be populated by a separate function if needed
            })
        })
        .collect::<Result<Vec<DgeqStreet>, sqlx::Error>>()?;

    Ok(street_names)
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

    #[test]
    fn test_dgeq_street_struct() {
        let street_name = DgeqStreet {
            municipality_code: 12345,
            street_name: "Rue Principale".to_string(),
            dgeq_odonym_no_sequence: 123456,
            address_count: None,
        };
        assert_eq!(street_name.municipality_code, 12345);
        assert_eq!(street_name.street_name, "Rue Principale");
        assert_eq!(street_name.dgeq_odonym_no_sequence, 123456);
    }

    // Note: These tests would require a test database with actual data
    // For now, they just test the basic functionality without database connection
}

/// Get postal information for an address from DGEQ
/// This function looks up postal municipality name and postal code from DGEQ data
pub async fn get_postal_info_for_address(
    municipality_code: i32,
    normalized_street_name: &str,
    civic_number: i32,
) -> Result<PostalAddressInfo> {
    let pool = get_shared_pool(None).await;
    let addresses_table = get_full_addresses_table();
    let odonyms_table = get_full_odonyms_table();
    let municipalities_table = get_full_municipalities_table();
    let postal_codes_table = get_full_postal_codes_table();

    let query = format!(
        r#"
        SELECT 
            addr.postal_code,
            pc.municipality_name_postal as postal_municipality_name
        FROM {} addr
        JOIN {} o ON o.no_sequence = addr.no_sequence_odonym
        JOIN {} m ON o.no_sequence_municipality = m.no_sequence
        LEFT JOIN {} pc ON addr.postal_code = pc.postal_code
            AND pc.no_sequence_municipality = m.no_sequence
        WHERE m.code_int = $1
            AND o.full_name_normal = $2
            AND addr.civic_number = $3
        LIMIT 1
        "#,
        addresses_table, odonyms_table, municipalities_table, postal_codes_table
    );

    let row = sqlx::query(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .bind(civic_number.to_string())
        .fetch_optional(&pool)
        .await?;

    if let Some(row) = row {
        Ok(PostalAddressInfo {
            postal_code: row.try_get("postal_code").ok(),
            postal_municipality_name: row.try_get("postal_municipality_name").ok(),
        })
    } else {
        Ok(PostalAddressInfo {
            postal_code: None,
            postal_municipality_name: None,
        })
    }
}
