use anyhow::Result;
use sqlx::Row;

use crate::db::get_shared_pool;
use crate::db::quebec_odonyms::connection::get_full_official_table;

/// Simple street name record from Quebec odonyms
#[derive(Debug, Clone)]
pub struct QuebecOdonymStreet {
    pub municipality_code: i32,
    pub street_name: String,
    //pub source: String, // "official" or "desofficialized"
}

/// Fetch street names from both official and desofficialized odonyms by municipality code
pub async fn fetch_streets_by_municipality_code(
    municipality_code: i32,
) -> Result<Vec<QuebecOdonymStreet>> {
    let pool = get_shared_pool(None).await;

    let official_table = get_full_official_table();
    //let desofficialized_table = get_full_desofficialized_table();

    // Query to get street names from both tables
    // Concatenate generic_part and specific_part in the correct order
    // Add municipality_before_merger as discriminator only when there are duplicates in the same municipality
    let query = format!(
        r#"
        WITH street_counts AS (
            SELECT 
                code_int,
                REPLACE(TRIM(CONCAT(COALESCE(generic_part, ''), ' ', COALESCE(specific_part, ''))), ''' ','''') as base_street_name,
                municipality_before_merger,
                COUNT(*) OVER (PARTITION BY code_int, REPLACE(TRIM(CONCAT(COALESCE(generic_part, ''), ' ', COALESCE(specific_part, ''))), ''' ','''')) as name_count
            FROM {}
            WHERE code_int = $1
        )
        SELECT 
            code_int,
            CASE 
                WHEN name_count > 1 
                     AND municipality_before_merger IS NOT NULL 
                     AND TRIM(municipality_before_merger) != '' 
                     AND RIGHT(base_street_name, 1) != ')'
                THEN CONCAT(base_street_name, ' (', TRIM(municipality_before_merger), ')')
                ELSE base_street_name
            END as street_name
        FROM street_counts
        ORDER BY street_name
        "#,
        official_table
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = QuebecOdonymStreet {
            municipality_code: row.get("code_int"),
            street_name: row.get("street_name"),
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

// Database integration tests: rust/backend/tests/quebec_odonyms_integration_tests.rs
