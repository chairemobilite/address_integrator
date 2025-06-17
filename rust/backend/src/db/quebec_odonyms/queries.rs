use anyhow::Result;
use shared::database_types::{DbDesofficializedOdonymRecordDb, DbOfficialOdonymRecordDb};
use shared::types::quebec_odonyms::{DbDesofficializedOdonymRecord, DbOfficialOdonymRecord};
use sqlx::{Pool, Postgres, Row};

/// Simple street name record from Quebec odonyms
#[derive(Debug, Clone)]
pub struct QuebecOdonymStreetName {
    pub municipality_code: i32,
    pub street_name: String,
    //pub source: String, // "official" or "desofficialized"
}

use crate::db::quebec_odonyms::connection::{
    get_full_desofficialized_table, get_full_official_table, get_pool,
};

/// Fetch official odonyms by municipality code
pub async fn fetch_official_odonyms_by_municipality_code(
    municipality_code: i32,
) -> Result<Vec<DbOfficialOdonymRecord>> {
    fetch_official_odonyms_by_municipality_code_with_pool(municipality_code, None).await
}

/// Fetch official odonyms by municipality code with optional custom pool
pub async fn fetch_official_odonyms_by_municipality_code_with_pool(
    municipality_code: i32,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbOfficialOdonymRecord>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };

    let table_name = get_full_official_table();

    let query = format!(
        r#"
        SELECT 
            id, name, mtq_number, entity_type, geographic_code, municipality,
            designation, geographic_code_before_merger, municipality_before_merger,
            designation_before_merger, decision_date, publication_date,
            linguistic_origin, specific_part, generic_part, gender,
            created_at, updated_at
        FROM {}
        WHERE geographic_code = $1
        ORDER BY name, id
        "#,
        table_name
    );

    let odonyms_db = sqlx::query_as::<_, DbOfficialOdonymRecordDb>(&query)
        .bind(municipality_code)
        .fetch_all(pool)
        .await?;

    // Convert database types to shared types using From trait
    let odonyms = odonyms_db
        .into_iter()
        .map(DbOfficialOdonymRecord::from)
        .collect();

    Ok(odonyms)
}

/// Fetch desofficialized odonyms by municipality code
pub async fn fetch_desofficialized_odonyms_by_municipality_code(
    municipality_code: i32,
) -> Result<Vec<DbDesofficializedOdonymRecord>> {
    fetch_desofficialized_odonyms_by_municipality_code_with_pool(municipality_code, None).await
}

/// Fetch desofficialized odonyms by municipality code with optional custom pool
pub async fn fetch_desofficialized_odonyms_by_municipality_code_with_pool(
    municipality_code: i32,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbDesofficializedOdonymRecord>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };

    let table_name = get_full_desofficialized_table();

    let query = format!(
        r#"
        SELECT 
            id, original_id, former_official_name, official_name_id, official_name,
            entity_type, geographic_code, municipality, designation,
            geographic_code_before_merger, municipality_before_merger,
            designation_before_merger, decision_date, linguistic_origin,
            specific_part, generic_part, gender, created_at, updated_at
        FROM {}
        WHERE geographic_code = $1
        ORDER BY former_official_name, original_id
        "#,
        table_name
    );

    let odonyms_db = sqlx::query_as::<_, DbDesofficializedOdonymRecordDb>(&query)
        .bind(municipality_code)
        .fetch_all(pool)
        .await?;

    // Convert database types to shared types using From trait
    let odonyms = odonyms_db
        .into_iter()
        .map(DbDesofficializedOdonymRecord::from)
        .collect();

    Ok(odonyms)
}

/// Fetch both official and desofficialized odonyms by municipality code
pub async fn fetch_all_odonyms_by_municipality_code(
    municipality_code: i32,
) -> Result<(
    Vec<DbOfficialOdonymRecord>,
    Vec<DbDesofficializedOdonymRecord>,
)> {
    fetch_all_odonyms_by_municipality_code_with_pool(municipality_code, None).await
}

/// Fetch both official and desofficialized odonyms by municipality code with optional custom pool
pub async fn fetch_all_odonyms_by_municipality_code_with_pool(
    municipality_code: i32,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<(
    Vec<DbOfficialOdonymRecord>,
    Vec<DbDesofficializedOdonymRecord>,
)> {
    // Execute both queries in parallel for better performance
    let (official_result, desofficialized_result) = tokio::try_join!(
        fetch_official_odonyms_by_municipality_code_with_pool(municipality_code, custom_pool),
        fetch_desofficialized_odonyms_by_municipality_code_with_pool(
            municipality_code,
            custom_pool
        )
    )?;

    Ok((official_result, desofficialized_result))
}

/// Fetch street names from both official and desofficialized odonyms by municipality code
pub async fn fetch_street_names_by_municipality_code(
    municipality_code: i32,
) -> Result<Vec<QuebecOdonymStreetName>> {
    fetch_street_names_by_municipality_code_with_pool(municipality_code, None).await
}

/// Fetch street names from both official and desofficialized odonyms by municipality code with optional custom pool
pub async fn fetch_street_names_by_municipality_code_with_pool(
    municipality_code: i32,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<QuebecOdonymStreetName>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };

    let official_table = get_full_official_table();
    //let desofficialized_table = get_full_desofficialized_table();

    // Query to get street names from both tables
    // Concatenate generic_part and specific_part in the correct order
    let query = format!(
        r#"
        SELECT 
            geographic_code, 
            TRIM(CONCAT(COALESCE(generic_part, ''), ' ', COALESCE(specific_part, ''))) as street_name
        FROM {}
        WHERE geographic_code = $1
        ORDER BY street_name
        "#,
        official_table //, desofficialized_table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = QuebecOdonymStreetName {
            municipality_code: row.get("geographic_code"),
            street_name: row.get("street_name"),
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

/// Search official odonyms by name pattern and municipality code
pub async fn search_official_odonyms_by_name(
    name_pattern: &str,
    municipality_code: Option<i32>,
    limit: Option<i32>,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbOfficialOdonymRecord>> {
    search_official_odonyms_by_name_with_pool(name_pattern, municipality_code, limit, custom_pool)
        .await
}

/// Search official odonyms by name pattern and municipality code with optional custom pool
pub async fn search_official_odonyms_by_name_with_pool(
    name_pattern: &str,
    municipality_code: Option<i32>,
    limit: Option<i32>,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbOfficialOdonymRecord>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };

    let table_name = get_full_official_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let (where_clause, bind_count) = if municipality_code.is_some() {
        (
            "WHERE LOWER(name) LIKE LOWER($1) AND geographic_code = $2",
            2,
        )
    } else {
        ("WHERE LOWER(name) LIKE LOWER($1)", 1)
    };

    let query = format!(
        r#"
        SELECT 
            id, name, mtq_number, entity_type, geographic_code, municipality,
            designation, geographic_code_before_merger, municipality_before_merger,
            designation_before_merger, decision_date, publication_date,
            linguistic_origin, specific_part, generic_part, gender,
            created_at, updated_at
        FROM {}
        {}
        ORDER BY name, id
        {}
        "#,
        table_name, where_clause, limit_clause
    );

    let search_pattern = format!("%{}%", name_pattern);

    let odonyms_db = if bind_count == 2 {
        sqlx::query_as::<_, DbOfficialOdonymRecordDb>(&query)
            .bind(&search_pattern)
            .bind(municipality_code.unwrap())
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query_as::<_, DbOfficialOdonymRecordDb>(&query)
            .bind(&search_pattern)
            .fetch_all(pool)
            .await?
    };

    // Convert database types to shared types using From trait
    let odonyms = odonyms_db
        .into_iter()
        .map(DbOfficialOdonymRecord::from)
        .collect();

    Ok(odonyms)
}

/// Search desofficialized odonyms by former name pattern and municipality code
pub async fn search_desofficialized_odonyms_by_name(
    name_pattern: &str,
    municipality_code: Option<i32>,
    limit: Option<i32>,
) -> Result<Vec<DbDesofficializedOdonymRecord>> {
    search_desofficialized_odonyms_by_name_with_pool(name_pattern, municipality_code, limit, None)
        .await
}

/// Search desofficialized odonyms by former name pattern and municipality code with optional custom pool
pub async fn search_desofficialized_odonyms_by_name_with_pool(
    name_pattern: &str,
    municipality_code: Option<i32>,
    limit: Option<i32>,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbDesofficializedOdonymRecord>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };

    let table_name = get_full_desofficialized_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let (where_clause, bind_count) = if municipality_code.is_some() {
        (
            "WHERE LOWER(former_official_name) LIKE LOWER($1) AND geographic_code = $2",
            2,
        )
    } else {
        ("WHERE LOWER(former_official_name) LIKE LOWER($1)", 1)
    };

    let query = format!(
        r#"
        SELECT 
            id, original_id, former_official_name, official_name_id, official_name,
            entity_type, geographic_code, municipality, designation,
            geographic_code_before_merger, municipality_before_merger,
            designation_before_merger, decision_date, linguistic_origin,
            specific_part, generic_part, gender, created_at, updated_at
        FROM {}
        {}
        ORDER BY former_official_name, original_id
        {}
        "#,
        table_name, where_clause, limit_clause
    );

    let search_pattern = format!("%{}%", name_pattern);

    let odonyms_db = if bind_count == 2 {
        sqlx::query_as::<_, DbDesofficializedOdonymRecordDb>(&query)
            .bind(&search_pattern)
            .bind(municipality_code.unwrap())
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query_as::<_, DbDesofficializedOdonymRecordDb>(&query)
            .bind(&search_pattern)
            .fetch_all(pool)
            .await?
    };

    // Convert database types to shared types using From trait
    let odonyms = odonyms_db
        .into_iter()
        .map(DbDesofficializedOdonymRecord::from)
        .collect();

    Ok(odonyms)
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_query_construction() {
        // Test that the query string generation doesn't panic
        let table_name = "\"public\".\"test_table\"";
        let query = format!(
            r#"
        SELECT 
            id, name, mtq_number, entity_type, geographic_code, municipality,
            designation, geographic_code_before_merger, municipality_before_merger,
            designation_before_merger, decision_date, publication_date,
            linguistic_origin, specific_part, generic_part, gender,
            created_at, updated_at
        FROM {}
        WHERE geographic_code = $1
        ORDER BY name, id
        "#,
            table_name
        );

        assert!(query.contains("test_table"));
        assert!(query.contains("WHERE geographic_code = $1"));
    }

    #[test]
    fn test_search_pattern_construction() {
        let pattern = "Sainte-Catherine";
        let search_pattern = format!("%{}%", pattern);
        assert_eq!(search_pattern, "%Sainte-Catherine%");
    }

    #[test]
    fn test_limit_clause_construction() {
        let limit = Some(10);
        let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));
        assert_eq!(limit_clause, "LIMIT 10");

        let no_limit: Option<i32> = None;
        let limit_clause = no_limit.map_or("".to_string(), |l| format!("LIMIT {}", l));
        assert_eq!(limit_clause, "");
    }

    // Note: Database integration tests would be located in rust/backend/tests/
    // Run with: RUN_INTEGRATION_TESTS=true cargo test --test quebec_odonyms_integration_tests
}
