use anyhow::Result;
use sqlx::Row;

use crate::db::dgeq::connection::get_full_dgeq_street_names_view;
use crate::db::get_shared_pool;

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
    let pool = get_shared_pool().await;

    let dgeq_street_names_view = get_full_dgeq_street_names_view();

    let query = format!(
        r#"
        SELECT
            municipality_code,
            street_name,
            dgeq_odonym_no_sequence,
            address_count
        FROM {}
        WHERE municipality_code = $1 
        ORDER BY street_name
        "#,
        dgeq_street_names_view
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

#[cfg(test)]
mod tests {
    use super::*;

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
