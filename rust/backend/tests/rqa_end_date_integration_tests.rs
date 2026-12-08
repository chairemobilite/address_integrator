mod common;

// RQA address in the address validation according to its end date (`date_fin`): it is no longer in the RQA once its
// end date is past, and stays in it until a later end date. The test combined street and RQA address are deleted
// before and after each case. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_end_date_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98782;
const STREET: &str = "Allée du Test";
const CIVIC: i32 = 7;
const RQA_ID: &str = "rqa-end-date-test";
const POINT: [f64; 2] = [-61.5, 47.5];

/// Delete the test combined street and RQA address
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn test_rqa_address_by_end_date() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    let cases = [
        ("without end date", "NULL", true),
        ("past end date", "now() - interval '1 day'", false),
        ("future end date", "now() + interval '1 day'", true),
    ];
    for (description, date_fin_sql, is_current) in cases {
        cleanup(&pool).await;
        sqlx::query(&format!(
            "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, is_complete) \
             VALUES ($1, $2, $3, $3, true)",
            get_full_combined_streets_table()
        ))
        .bind(MUNICIPALITY_CODE)
        .bind(parse_street(STREET, MUNICIPALITY_CODE).unwrap().normalized)
        .bind(STREET)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, date_fin, geog) \
             VALUES ($1, $2, $3, $4, 'RESI', {date_fin_sql}, ST_Point($5, $6, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(RQA_ID)
        .bind(MUNICIPALITY_CODE)
        .bind(CIVIC)
        .bind(STREET)
        .bind(POINT[0])
        .bind(POINT[1])
        .execute(&pool)
        .await
        .unwrap();

        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        cleanup(&pool).await;
        let civics: Vec<&serde_json::Value> = geojson["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|feature| &feature["properties"]["numero"])
            .collect();
        let expected: Vec<serde_json::Value> = if is_current {
            vec![CIVIC.into()]
        } else {
            vec![]
        };
        assert_eq!(civics, expected.iter().collect::<Vec<_>>(), "{description}");
    }
}
