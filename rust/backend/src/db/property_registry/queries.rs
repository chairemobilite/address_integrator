//! Query functions for Property Registry database operations

use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_pr_street_names_view;
use anyhow::Result;
use sqlx::{Pool, Postgres, Row};

/// Street name record from property registry view
#[derive(Debug, Clone)]
pub struct PropertyRegistryStreet {
    pub municipality_code: i32,
    pub street_name: String,
    pub id_provincs: Option<Vec<String>>,
}

/// Fetch street names from property registry view by municipality code
pub async fn fetch_streets_by_municipality_code(
    municipality_code: i32,
    include_id_provincs: bool,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<PropertyRegistryStreet>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let id_provincs_clause = if include_id_provincs {
        ", id_provincs"
    } else {
        ""
    };

    let pr_street_names_view = get_full_pr_street_names_view();
    let query = format!(
        r#"
        SELECT
            municipality_code,
            street_name
            {}
        FROM {}
        WHERE municipality_code = $1
        ORDER BY street_name
    "#,
        id_provincs_clause, pr_street_names_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(db_pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = PropertyRegistryStreet {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            id_provincs: if include_id_provincs {
                Some(row.get("id_provincs"))
            } else {
                None
            },
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}
