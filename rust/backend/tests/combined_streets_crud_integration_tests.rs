mod common;

// Municipality codes of the tests, deleted with their combined streets before and after: 98752 and 98757.
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test combined_streets_crud_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::street_languages::{fill_street_languages, set_street_language};
use backend::db::combined::streets_crud::{get_combined_streets_by_municipality, upsert_combined};
use shared::types::CombinedStreet;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98752;
/// Municipality of the languages test
const LANGUAGES_MUNICIPALITY_CODE: i32 = 98757;

/// Delete the combined streets of the test municipality
async fn cleanup(pool: &Pool<Postgres>) {
    delete_streets(pool, MUNICIPALITY_CODE).await;
}

/// Delete the combined streets of a municipality
async fn delete_streets(pool: &Pool<Postgres>, municipality_code: i32) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_upsert_combined() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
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

    cleanup(&pool).await;
}

/// Language of the test street of a municipality
async fn saved_language(municipality_code: i32) -> Option<String> {
    get_combined_streets_by_municipality(municipality_code)
        .await
        .unwrap()
        .remove(0)
        .language
}

#[tokio::test]
async fn test_street_languages() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_streets(&pool, LANGUAGES_MUNICIPALITY_CODE).await;
    common::ensure_test_municipality_exists(&pool, LANGUAGES_MUNICIPALITY_CODE)
        .await
        .unwrap();
    let street = CombinedStreet {
        municipality_code: Some(LANGUAGES_MUNICIPALITY_CODE),
        normalized: "east cape alley".to_string(),
        corrected: Some("East Cape Alley".to_string()),
        ..Default::default()
    };
    let (id, _) = upsert_combined(&street).await.unwrap();
    assert_eq!(
        saved_language(LANGUAGES_MUNICIPALITY_CODE).await.as_deref(),
        Some("en")
    );

    // A street saved before the language was stored gets the language of its normalized name
    sqlx::query(&format!(
        "UPDATE {} SET language = NULL WHERE id = $1",
        get_full_combined_streets_table()
    ))
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        fill_street_languages(LANGUAGES_MUNICIPALITY_CODE)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        saved_language(LANGUAGES_MUNICIPALITY_CODE).await.as_deref(),
        Some("en")
    );
    assert_eq!(
        fill_street_languages(LANGUAGES_MUNICIPALITY_CODE)
            .await
            .unwrap(),
        0
    );

    // Set by hand, an unknown language refused
    set_street_language(id, "fr").await.unwrap();
    assert_eq!(
        saved_language(LANGUAGES_MUNICIPALITY_CODE).await.as_deref(),
        Some("fr")
    );
    assert!(set_street_language(id, "de").await.is_err());

    delete_streets(&pool, LANGUAGES_MUNICIPALITY_CODE).await;
}
