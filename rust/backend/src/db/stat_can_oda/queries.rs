use anyhow::Result;
use sqlx::{Pool, Postgres, Row};

use crate::db::quebec_municipalities::connection::get_full_municipalities_table;
use crate::db::stat_can_oda::connection::{get_full_table_name, get_pool};

/// Simple street name record from Statistics Canada ODA
#[derive(Debug, Clone)]
pub struct StatCanOdaStreetName {
    pub municipality_code: String, // Quebec municipality code (from spatial join)
    pub street_name: String,       // Using full_street_name
}

/// Fetch street names from Statistics Canada ODA by Quebec municipality code using spatial intersection
pub async fn fetch_street_names_by_municipality_code(
    quebec_municipality_code: i32,
) -> Result<Vec<StatCanOdaStreetName>> {
    fetch_street_names_by_municipality_code_with_pool(quebec_municipality_code, None).await
}

/// Fetch street names from Statistics Canada ODA by Quebec municipality code with spatial intersection
pub async fn fetch_street_names_by_municipality_code_with_pool(
    quebec_municipality_code: i32,
    custom_pool: Option<&Pool<Postgres>>,
) -> Result<Vec<StatCanOdaStreetName>> {
    let pool = match custom_pool {
        Some(pool) => pool,
        None => get_pool().await,
    };

    let stat_can_oda_table = get_full_table_name();
    let quebec_municipalities_table = get_full_municipalities_table();

    // Query to get distinct street names from StatCan ODA using spatial intersection
    // We join with Quebec municipalities to find addresses within the municipality boundary
    let query = format!(
        r#"
        SELECT DISTINCT 
            qm.code_int::text as municipality_code,
            REPLACE(REPLACE(sco.full_street_name, ''' ', ''''), '  ', ' ') as street_name
        FROM {} sco
        INNER JOIN {} qm 
            ON ST_Within(sco.geog::geometry, qm.geog::geometry)
        WHERE qm.code_int = $1 
          AND sco.full_street_name IS NOT NULL 
          AND sco.full_street_name != ''
        ORDER BY street_name
        "#,
        stat_can_oda_table, quebec_municipalities_table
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
        None => get_pool().await,
    };

    let stat_can_oda_table = get_full_table_name();
    let quebec_municipalities_table = get_full_municipalities_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let (where_clause, join_clause, bind_count) = if quebec_municipality_code.is_some() {
        (
            "WHERE LOWER(sco.full_street_name) LIKE LOWER($1) AND qm.code_int = $2".to_string(),
            format!(
                "INNER JOIN {} qm ON ST_Within(sco.geog::geometry, qm.geog::geometry)",
                quebec_municipalities_table
            ),
            2,
        )
    } else {
        (
            "WHERE LOWER(sco.full_street_name) LIKE LOWER($1)".to_string(),
            "".to_string(),
            1,
        )
    };

    let query = format!(
        r#"
        SELECT DISTINCT
            COALESCE(qm.code_int::text, 'unknown') as municipality_code,
            REPLACE(sco.full_street_name, ''' ', ''') as street_name
        FROM {} sco
        {}
        {}
        ORDER BY street_name
        {}
        "#,
        stat_can_oda_table, &join_clause, &where_clause, limit_clause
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
            municipality_code: "66023".to_string(),
            street_name: "Rue Sainte-Catherine Est".to_string(),
        };

        assert_eq!(street_name.municipality_code, "66023");
        assert_eq!(street_name.street_name, "Rue Sainte-Catherine Est");
    }
}
