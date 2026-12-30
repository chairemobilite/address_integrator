mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses its own municipality code (code_int), and official odonym ids derived from it
// (<code> * 100 + n), deleted before and after the test:
// - test_fetch_streets_by_municipality_code: 98731, and 98734 for an odonym of another municipality
// - test_reported_differences: 98733
// - test_import_quebec_odonyms: 98741 (import), 98742 (dry run)
// - test_failed_import_keeps_previous_odonyms: 98743
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test quebec_odonyms_integration_tests

use backend::cli::import_quebec_odonyms::{import_quebec_odonyms, ImportQuebecOdonymsOptions};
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

/// Header of the official odonyms CSV file of Toponymie Québec
const OFFICIAL_CSV_HEADER: &str = "Identifiant,Toponyme,Numero_MTQ,Type_entite,Code_geographique,Municipalite,Designation,Code_geographique_avant_fusion,Municipalite_avant_fusion,Designation_avant_fusion,Date_decision,Date_parution,Origine_linguistique,Partie_specifique,Partie_generique,Sexe";

/// Header of the desofficialized odonyms CSV file of Toponymie Québec
const DESOFFICIALIZED_CSV_HEADER: &str = "Identifiant,Ancien_nom_officiel,Identifiant_du_nom_officiel,Nom_officiel,Type_entite,Code_geographique,Municipalite,Designation,Code_geographique_avant_fusion,Municipalite_avant_fusion,Designation_avant_fusion,Date_decision,Origine_linguistique,Partie_specifique,Partie_generique,Sexe";

#[tokio::test]
async fn test_import_quebec_odonyms() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;

    // (municipality code, dry run)
    let cases = [(98741, false), (98742, true)];
    for (code, dry_run) in cases {
        delete_odonyms(&pool, code).await;
        let id = code * 100;
        let official = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            official.path(),
            format!(
                "{OFFICIAL_CSV_HEADER}\n\
                 {},Chemin du Lac,,Chemin,{code},Test,Municipalité,,Saint-Alban,,2001-02-03,2001-03-04,,du Lac,Chemin,\n\
                 {},Chemin du Lac,,Chemin,{code},Test,Municipalité,,Deschambault,,2001-02-03,,,du Lac,Chemin,\n",
                id,
                id + 1
            ),
        )
        .unwrap();
        let desofficialized = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            desofficialized.path(),
            format!(
                "{DESOFFICIALIZED_CSV_HEADER}\n\
                 {},Chemin du Petit-Lac,{id},Chemin du Lac,Chemin,{code},Test,Municipalité,,,,1999-01-02,,du Petit-Lac,Chemin,\n",
                id + 2
            ),
        )
        .unwrap();

        let result = import_quebec_odonyms(ImportQuebecOdonymsOptions {
            official_file: official.path().to_str().unwrap().to_string(),
            desofficialized_file: desofficialized.path().to_str().unwrap().to_string(),
            batch_size: 1,
            dry_run,
            // Truncating would empty the tables of the other tests running in parallel
            truncate: false,
            skip_db: false,
        })
        .await;
        let streets = fetch_streets_by_municipality_code(code).await.unwrap();
        let desofficialized_names: Vec<String> = sqlx::query_scalar(&format!(
            "SELECT former_official_name FROM {} WHERE code_int = $1",
            get_full_desofficialized_table()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await
        .unwrap();
        // The empty publication date is imported as NULL
        let publication_dates: Vec<Option<String>> = sqlx::query_scalar(&format!(
            "SELECT publication_date::text FROM {} WHERE code_int = $1 ORDER BY id",
            get_full_official_table()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await
        .unwrap();
        delete_odonyms(&pool, code).await;

        assert!(result.is_ok(), "dry run {dry_run}: {:?}", result.err());
        let mut names: Vec<&str> = streets
            .iter()
            .map(|street| street.street_name.as_str())
            .collect();
        names.sort();
        if dry_run {
            assert!(names.is_empty() && desofficialized_names.is_empty());
        } else {
            // Imported in batches of one row: both rows of the duplicated name get their discriminator
            assert_eq!(
                names,
                vec![
                    "Chemin du Lac (Deschambault)",
                    "Chemin du Lac (Saint-Alban)"
                ]
            );
            assert_eq!(
                desofficialized_names,
                vec!["Chemin du Petit-Lac".to_string()]
            );
            assert_eq!(
                publication_dates,
                vec![Some("2001-03-04".to_string()), None]
            );
        }
    }
    pool.close().await;
}

/// Import the rows of an official and of a desofficialized odonyms CSV file, one row per batch
async fn import_rows(
    official_rows: &[String],
    desofficialized_rows: &[String],
    truncate: bool,
) -> anyhow::Result<()> {
    let csv_file = |header: &str, rows: &[String]| {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), format!("{header}\n{}\n", rows.join("\n"))).unwrap();
        file
    };
    let official = csv_file(OFFICIAL_CSV_HEADER, official_rows);
    let desofficialized = csv_file(DESOFFICIALIZED_CSV_HEADER, desofficialized_rows);
    import_quebec_odonyms(ImportQuebecOdonymsOptions {
        official_file: official.path().to_str().unwrap().to_string(),
        desofficialized_file: desofficialized.path().to_str().unwrap().to_string(),
        batch_size: 1,
        dry_run: false,
        truncate,
        skip_db: false,
    })
    .await
}

#[tokio::test]
async fn test_failed_import_keeps_previous_odonyms() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98743;
    let previous_id = (code * 100).to_string();
    let next_id = (code * 100 + 1).to_string();

    let official = |id: &str, specific: &str| {
        format!("{id},Rue {specific},,Rue,{code},Test,Municipalité,,,,2001-02-03,,,{specific},Rue,")
    };
    let desofficialized = |id: &str, specific: &str| {
        format!("{id},Rue {specific},,,Rue,{code},Test,Municipalité,,,,1999-01-02,,{specific},Rue,")
    };

    // (label, truncate, official rows, desofficialized rows): the last row of one of the files has an
    // invalid identifier. The official odonym has the identifier of the previous one when the tables are
    // emptied: it is a duplicate otherwise.
    let cases = [
        (
            "invalid official file",
            true,
            vec![official(&previous_id, "New"), official("invalid", "New")],
            vec![desofficialized(&previous_id, "New former")],
        ),
        (
            "invalid desofficialized file",
            true,
            vec![official(&previous_id, "New")],
            vec![
                desofficialized(&previous_id, "New former"),
                desofficialized("invalid", "New former"),
            ],
        ),
        (
            "invalid desofficialized file, rows added to the previous ones",
            false,
            vec![official(&next_id, "New")],
            vec![desofficialized("invalid", "New former")],
        ),
    ];
    let mut results = Vec::new();
    for (label, truncate, official_rows, desofficialized_rows) in cases {
        delete_odonyms(&pool, code).await;
        import_rows(
            &[official(&previous_id, "Previous")],
            &[desofficialized(&previous_id, "Previous former")],
            false,
        )
        .await
        .unwrap();

        let result = import_rows(&official_rows, &desofficialized_rows, truncate).await;
        let names: Vec<String> = sqlx::query_scalar(&format!(
            "SELECT name FROM {} WHERE code_int = $1 \
             UNION ALL SELECT former_official_name FROM {} WHERE code_int = $1 ORDER BY 1",
            get_full_official_table(),
            get_full_desofficialized_table()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await
        .unwrap();
        results.push((label, result, names));
    }
    delete_odonyms(&pool, code).await;
    pool.close().await;

    for (label, result, names) in results {
        assert_eq!(
            result.unwrap_err().to_string(),
            "Failed to deserialize CSV record",
            "{label}"
        );
        assert_eq!(names, ["Rue Previous", "Rue Previous former"], "{label}");
    }
}
