mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses its own municipality code (code_int), and official odonym ids derived from it
// (<code> * 100 + n), deleted before and after the test:
// - test_fetch_streets_by_municipality_code: 98731, and 98734 for an odonym of another municipality
// - test_reported_differences: 98733
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test quebec_odonyms_integration_tests

use backend::db::quebec_odonyms::connection::{
    get_full_desofficialized_table, get_full_official_table,
};
use backend::db::quebec_odonyms::queries::fetch_streets_by_municipality_code;
use backend::db::quebec_odonyms::reported_differences::{
    delete_report, get_reports, set_report, QoReport,
};
use sqlx::{Pool, Postgres};

/// Delete the official and desofficialized odonyms of the test municipality
async fn delete_odonyms(pool: &Pool<Postgres>, municipality_code: i32) {
    for table in [get_full_official_table(), get_full_desofficialized_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE code_int = $1"))
            .bind(municipality_code)
            .execute(pool)
            .await
            .expect("Failed to delete the test odonyms");
    }
}

/// Insert an official odonym of the municipality, with its generic and specific parts
async fn insert_official(
    pool: &Pool<Postgres>,
    id: i32,
    municipality_code: i32,
    generic: Option<&str>,
    specific: &str,
    municipality_before_merger: Option<&str>,
) {
    let name = format!("{} {specific}", generic.unwrap_or_default());
    sqlx::query(&format!(
        "INSERT INTO {} (id, name, entity_type, code_int, municipality, municipality_before_merger, \
         decision_date, publication_date, generic_part, specific_part) \
         VALUES ($1, $2, 'Rue', $3, 'Test', $4, '2020-01-02', '2020-02-03', $5, $6)",
        get_full_official_table()
    ))
    .bind(id)
    .bind(name.trim())
    .bind(municipality_code)
    .bind(municipality_before_merger)
    .bind(generic)
    .bind(specific)
    .execute(pool)
    .await
    .expect("Failed to insert the test official odonym");
}

#[tokio::test]
async fn test_fetch_streets_by_municipality_code() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98731;
    // Municipality of an odonym that must not be returned
    const OTHER_CODE: i32 = 98734;
    delete_odonyms(&pool, code).await;
    delete_odonyms(&pool, OTHER_CODE).await;

    // (generic part, specific part, municipality before merger, expected street name)
    let cases = [
        (Some("Rue"), "des Pins", None, "Rue des Pins"),
        // No space after an apostrophe
        (Some("Rue"), "de l' Église", None, "Rue de l'Église"),
        (None, "Montée Sainte-Anne", None, "Montée Sainte-Anne"),
        // A name used twice gets the former municipality as discriminator
        (
            Some("Chemin"),
            "du Lac",
            Some("Saint-Alban"),
            "Chemin du Lac (Saint-Alban)",
        ),
        (
            Some("Chemin"),
            "du Lac",
            Some(" Deschambault "),
            "Chemin du Lac (Deschambault)",
        ),
        // ... unless it already ends with a discriminator, or has no former municipality
        (
            Some("Rue"),
            "Principale (Nord)",
            Some("Saint-Alban"),
            "Rue Principale (Nord)",
        ),
        (
            Some("Rue"),
            "Principale (Nord)",
            Some("Deschambault"),
            "Rue Principale (Nord)",
        ),
        (Some("Avenue"), "du Parc", None, "Avenue du Parc"),
        (Some("Avenue"), "du Parc", Some(""), "Avenue du Parc"),
    ];
    for (i, (generic, specific, before_merger, _)) in cases.iter().enumerate() {
        insert_official(
            &pool,
            code * 100 + i as i32,
            code,
            *generic,
            specific,
            *before_merger,
        )
        .await;
    }
    // Another municipality is not returned
    insert_official(
        &pool,
        OTHER_CODE * 100,
        OTHER_CODE,
        Some("Rue"),
        "Ailleurs",
        None,
    )
    .await;

    let streets = fetch_streets_by_municipality_code(code).await.unwrap();
    delete_odonyms(&pool, code).await;
    delete_odonyms(&pool, OTHER_CODE).await;
    pool.close().await;

    let mut expected: Vec<&str> = cases.iter().map(|case| case.3).collect();
    expected.sort();
    // Same order on both sides (the query sorts with the database collation)
    let mut names: Vec<&str> = streets
        .iter()
        .map(|street| street.street_name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, expected);
    assert!(streets
        .iter()
        .all(|street| street.municipality_code == code));
}

#[tokio::test]
async fn test_reported_differences() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98733;

    let report = |note: Option<&str>| QoReport {
        odonym: "Rue des Lauriers".to_string(),
        kind: "missing_discriminator".to_string(),
        rqrr_names: vec![
            "Rue des Lauriers (Saint-Jean)".to_string(),
            "Rue des Lauriers (Maturin)".to_string(),
        ],
        note: note.map(str::to_string),
    };
    delete_report(code, "Rue des Lauriers").await.unwrap();

    set_report(code, report(None)).await.unwrap();
    let first = get_reports(code).await.unwrap();
    // Reporting the same odonym again replaces its report
    set_report(code, report(Some("Two sectors"))).await.unwrap();
    let replaced = get_reports(code).await.unwrap();
    delete_report(code, "Rue des Lauriers").await.unwrap();
    let deleted = get_reports(code).await.unwrap();
    pool.close().await;

    assert_eq!(first.len(), 1);
    assert_eq!(first[0].odonym, "Rue des Lauriers");
    assert_eq!(first[0].kind, "missing_discriminator");
    assert_eq!(first[0].rqrr_names, report(None).rqrr_names);
    assert_eq!(first[0].note, None);
    assert_eq!(replaced.len(), 1);
    assert_eq!(replaced[0].note.as_deref(), Some("Two sectors"));
    assert!(deleted.is_empty());
}
