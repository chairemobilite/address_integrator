mod common;

// Municipality code of the test, deleted with its combined streets before and after: 98752.
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test combined_streets_crud_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::streets_crud::{get_combined_streets_by_municipality, upsert_combined};
use backend::db::get_shared_pool;
use shared::types::CombinedStreet;

const MUNICIPALITY_CODE: i32 = 98752;

/// Delete the combined streets of the test municipality
async fn cleanup() {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .execute(&get_shared_pool(None).await)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_upsert_combined() {
    skip_if_no_integration_tests!();
    let pool = get_shared_pool(None).await;
    cleanup().await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();

    let inserted = CombinedStreet {
        municipality_code: Some(MUNICIPALITY_CODE),
        normalized: "rue du crud".to_string(),
        corrected: Some("Rue du Crud".to_string()),
        alt_names: Some(vec!["Rue Crud".to_string()]),
        number: Some(3),
        pr_name: Some("RUE DU CRUD".to_string()),
        rqrr_name: Some("Rue du Crud".to_string()),
        is_in_pr: true,
        is_in_rqrr: true,
        is_ignored: true,
        ignored_reason: Some("Test".to_string()),
        note: Some("First note".to_string()),
        ..Default::default()
    };
    let (id, operation) = upsert_combined(&inserted).await.unwrap();
    assert_eq!(operation, "insert");

    // Same street: the null values keep the saved ones, a source seen stays seen, the saved language
    // (computed from the normalized name at the insert) stays
    let updated = CombinedStreet {
        municipality_code: Some(MUNICIPALITY_CODE),
        normalized: "rue du crud".to_string(),
        corrected: Some("Rue du Crud corrigée".to_string()),
        osm_name: Some("Rue du Crud".to_string()),
        is_in_osm: true,
        language: Some("en".to_string()),
        ..Default::default()
    };
    assert_eq!(upsert_combined(&updated).await.unwrap(), (id, "update"));

    let streets = get_combined_streets_by_municipality(MUNICIPALITY_CODE)
        .await
        .unwrap();
    assert_eq!(streets.len(), 1);
    let street = &streets[0];
    let cases: [(&str, String, String); 13] = [
        (
            "language",
            format!("{:?}", street.language),
            "Some(\"fr\")".into(),
        ),
        (
            "corrected",
            format!("{:?}", street.corrected),
            "Some(\"Rue du Crud corrigée\")".into(),
        ),
        (
            "alt_names",
            format!("{:?}", street.alt_names),
            "Some([\"Rue Crud\"])".into(),
        ),
        ("number", format!("{:?}", street.number), "Some(3)".into()),
        (
            "pr_name",
            format!("{:?}", street.pr_name),
            "Some(\"RUE DU CRUD\")".into(),
        ),
        (
            "osm_name",
            format!("{:?}", street.osm_name),
            "Some(\"Rue du Crud\")".into(),
        ),
        (
            "rqrr_name",
            format!("{:?}", street.rqrr_name),
            "Some(\"Rue du Crud\")".into(),
        ),
        ("is_in_pr", street.is_in_pr.to_string(), "true".into()),
        ("is_in_osm", street.is_in_osm.to_string(), "true".into()),
        ("is_in_rqrr", street.is_in_rqrr.to_string(), "true".into()),
        // A boolean status is never null: the update sets it
        ("is_ignored", street.is_ignored.to_string(), "false".into()),
        (
            "ignored_reason",
            format!("{:?}", street.ignored_reason),
            "Some(\"Test\")".into(),
        ),
        (
            "note",
            format!("{:?}", street.note),
            "Some(\"First note\")".into(),
        ),
    ];
    for (column, actual, expected) in cases {
        assert_eq!(actual, expected, "{column}");
    }

    cleanup().await;
}
