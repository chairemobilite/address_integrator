mod common;

// Counts of the RQA addresses with units in a municipality. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_unit_counts_integration_tests

use backend::db::rqa::connection::get_full_addresses_table;
use backend::db::rqa::unit_counts::{get_unit_counts, RqaUnitCounts};

const MUNICIPALITY_CODE: i32 = 98799;

#[tokio::test]
async fn test_get_unit_counts() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    let table = get_full_addresses_table();
    let delete = async || {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(&pool)
            .await
            .unwrap();
    };
    delete().await;
    let without_addresses = get_unit_counts(MUNICIPALITY_CODE, &pool).await.unwrap();
    // (civic number, civic suffix, unit, street, end date)
    let past = "now() - interval '1 day'";
    let addresses = [
        // Two units, and the address without unit
        (7, None, None, "Rue A", "NULL"),
        (7, None, Some("1"), "Rue A", "NULL"),
        (7, None, Some("2"), "Rue A", "NULL"),
        // Its civic suffix makes another address, with its own unit
        (7, Some("A"), Some("1"), "Rue A", "NULL"),
        // A civic suffix which is a number is a unit
        (9, Some("3"), None, "Rue A", "NULL"),
        // The same civic number on another street, without unit
        (7, None, None, "Rue B", "NULL"),
        // Ended
        (11, None, Some("1"), "Rue B", past),
    ];
    for (index, (civic, suffix, unit, street, end_date)) in addresses.into_iter().enumerate() {
        sqlx::query(&format!(
            "INSERT INTO {table} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             numero_municipal_suffixe, numero_unite, odonyme_recompose_normal, categorie, date_fin, geog) \
             VALUES ($1, $2, $3, $4, $5, $6, 'RESI', {end_date}, ST_Point(-61.5, 47.5, 4326)::geography)"
        ))
        .bind(format!("rqa-unit-counts-test-{index}"))
        .bind(MUNICIPALITY_CODE)
        .bind(civic)
        .bind(suffix)
        .bind(unit)
        .bind(street)
        .execute(&pool)
        .await
        .unwrap();
    }
    let counts = get_unit_counts(MUNICIPALITY_CODE, &pool).await.unwrap();
    delete().await;

    assert_eq!(without_addresses, RqaUnitCounts::default());
    assert_eq!(
        counts,
        RqaUnitCounts {
            addresses: 4,
            with_units: 3,
            units: 4,
            also_without_unit: 1,
        }
    );
}
