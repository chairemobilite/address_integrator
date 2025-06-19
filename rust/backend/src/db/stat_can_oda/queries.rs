use anyhow::Result;
use sqlx::{Pool, Postgres, Row};

use crate::db::get_shared_pool;
use crate::db::stat_can_oda::connection::get_schema;

/// Simple street name record from Statistics Canada ODA
#[derive(Debug, Clone)]
pub struct StatCanOdaStreetName {
    pub municipality_code: i32,       // Quebec municipality code as integer
    pub street_name: String,          // Using full_street_name
    pub street_ids: Option<Vec<i32>>, // IDs of streets with this name in the municipality
}

/// Fetch street names from Statistics Canada ODA by Quebec municipality code
pub async fn fetch_street_names_by_municipality_code(
    quebec_municipality_code: i32,
    include_street_ids: bool,
) -> Result<Vec<StatCanOdaStreetName>> {
    fetch_street_names_by_municipality_code_with_pool(
        quebec_municipality_code,
        include_street_ids,
        None,
    )
    .await
}

/// Fetch street names from Statistics Canada ODA by Quebec municipality code
pub async fn fetch_street_names_by_municipality_code_with_pool(
    quebec_municipality_code: i32,
    include_street_ids: bool,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<StatCanOdaStreetName>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => &get_shared_pool(None, Some(false)).await,
    };

    let street_ids_clause = if include_street_ids {
        ", street_ids"
    } else {
        ""
    };

    let schema = get_schema();
    let view_name = "stat_can_oda_street_names_by_municipality_code";

    // Query to get street names from the new view
    let query = format!(
        r#"
        SELECT 
            municipality_code,
            street_name
            {}
        FROM {}.{}
        WHERE municipality_code = $1
        ORDER BY street_name
        "#,
        street_ids_clause, schema, view_name
    );

    let rows = sqlx::query(&query)
        .bind(quebec_municipality_code)
        .fetch_all(pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = StatCanOdaStreetName {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            street_ids: if include_street_ids {
                Some(row.get("street_ids"))
            } else {
                None
            },
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

/// Search street names from Statistics Canada ODA by name pattern with optional spatial filtering
pub async fn search_street_names_by_pattern(
    name_pattern: &str,
    quebec_municipality_code: Option<i32>,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<StatCanOdaStreetName>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None, Some(false)).await,
    };

    let schema = get_schema();
    let view_name = "stat_can_oda_street_names_by_municipality_code";
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let (where_clause, bind_count) = if quebec_municipality_code.is_some() {
        (
            "WHERE LOWER(street_name) LIKE LOWER($1) AND municipality_code = $2".to_string(),
            2,
        )
    } else {
        ("WHERE LOWER(street_name) LIKE LOWER($1)".to_string(), 1)
    };

    let query = format!(
        r#"
        SELECT
            municipality_code,
            street_name,
            street_ids
        FROM {}.{}
        {}
        ORDER BY street_name
        {}
        "#,
        schema, view_name, &where_clause, limit_clause
    );

    let search_pattern = format!("%{}%", name_pattern);

    let rows = if bind_count == 2 {
        sqlx::query(&query)
            .bind(&search_pattern)
            .bind(quebec_municipality_code.unwrap())
            .fetch_all(db_pool)
            .await?
    } else {
        sqlx::query(&query)
            .bind(&search_pattern)
            .fetch_all(db_pool)
            .await?
    };

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = StatCanOdaStreetName {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            street_ids: row.get("street_ids"),
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stat_can_oda_street_name_struct() {
        let street_name = StatCanOdaStreetName {
            municipality_code: 66023,
            street_name: "Rue Sainte-Catherine Est".to_string(),
            street_ids: Some(vec![1, 2, 3]),
        };

        assert_eq!(street_name.municipality_code, 66023);
        assert_eq!(street_name.street_name, "Rue Sainte-Catherine Est");
        assert_eq!(street_name.street_ids, Some(vec![1, 2, 3]));
    }

    #[test]
    fn test_stat_can_oda_street_name_struct_no_street_ids() {
        let street_name = StatCanOdaStreetName {
            municipality_code: 66023,
            street_name: "Rue Sainte-Catherine Est".to_string(),
            street_ids: None,
        };

        assert_eq!(street_name.municipality_code, 66023);
        assert_eq!(street_name.street_name, "Rue Sainte-Catherine Est");
        assert_eq!(street_name.street_ids, None);
    }
}
