//! Query functions for Référentiel québécois des adresses (RQA).

use sqlx::{Pool, Postgres, Row};

use crate::db::get_shared_pool;
use crate::db::rqa::connection::get_full_street_names_view;

/// Street name aggregated from RQA address points in one municipality.
#[derive(Debug, Clone)]
pub struct RqaStreet {
    pub municipality_code: i32,
    pub street_name: String,
    pub address_ids: Option<Vec<String>>,
    pub address_count: Option<i32>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

/// Fetch official street names for a municipality from the RQA materialized view.
pub async fn fetch_streets_by_municipality_code(
    municipality_code: i32,
    include_address_ids: bool,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<RqaStreet>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let view = get_full_street_names_view();
    let ids_clause = if include_address_ids {
        ", address_ids"
    } else {
        ""
    };

    let query = format!(
        r#"
        SELECT
            municipality_code,
            street_name,
            address_count,
            latitude,
            longitude
            {ids_clause}
        FROM {view}
        WHERE municipality_code = $1
        ORDER BY street_name
        "#
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(db_pool)
        .await?;

    let streets = rows
        .into_iter()
        .map(|row| RqaStreet {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            address_ids: if include_address_ids {
                Some(row.get("address_ids"))
            } else {
                None
            },
            address_count: Some(row.get("address_count")),
            latitude: row.try_get("latitude").unwrap_or(None),
            longitude: row.try_get("longitude").unwrap_or(None),
        })
        .collect();

    Ok(streets)
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_limit_clause_construction() {
        let limit = Some(10);
        let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {l}"));
        assert_eq!(limit_clause, "LIMIT 10");
    }
}
