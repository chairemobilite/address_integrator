mod common;

// Rows of the RQA among the sources of an address, with the versions of the history of the RQA between which it was
// added or removed: the current RQA address, or, when no current one has the civic number on the street, the addresses
// removed from the RQA with it. The test rows are deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_removed_address_integration_tests

use backend::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress,
};
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use backend::db::rqa::connection::{
    get_full_address_history_table, get_full_address_versions_table, get_full_addresses_table,
};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98794;
const STREET: &str = "Rue du Test";
/// Property registry unit of the addresses
const ID_PROVINC: &str = "98794000000000000001";
/// Matricule of another unit, with an address at the civic number 11
const OTHER_MATRICULE: &str = "794000000000000002";
/// Versions of the history, older than any real one
const VERSIONS: [&str; 2] = ["1900-01-01", "1900-02-01"];

/// Delete the addresses of the test municipality, their history and its versions
async fn cleanup(pool: &Pool<Postgres>) {
    for query in [
        format!(
            "DELETE FROM {} WHERE municipality_code = {MUNICIPALITY_CODE}",
            get_full_addresses_table()
        ),
        format!(
            "DELETE FROM {} WHERE municipality_code = {MUNICIPALITY_CODE}",
            get_full_address_history_table()
        ),
        format!(
            "DELETE FROM {} WHERE version IN ('{}', '{}')",
            get_full_address_versions_table(),
            VERSIONS[0],
            VERSIONS[1]
        ),
        format!(
            "DELETE FROM {} WHERE code_int = {MUNICIPALITY_CODE}",
            get_full_pr_addresses_table()
        ),
        format!(
            "DELETE FROM {} WHERE code_int = {MUNICIPALITY_CODE}",
            get_full_property_registry_table()
        ),
    ] {
        sqlx::query(&query).execute(pool).await.unwrap();
    }
}

#[tokio::test]
async fn test_rqa_rows_with_versions() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    let [first, second] = VERSIONS;
    for query in [
        format!(
            "INSERT INTO {} (version, file_name, address_count) VALUES ('{first}', '', 0), ('{second}', '', 0)",
            get_full_address_versions_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, first_version, last_version, numero_municipal, \
             odonyme_recompose_normal, municipality_code) VALUES \
             ('removed-5', '{first}', '{first}', 5, '{STREET}', {MUNICIPALITY_CODE}), \
             ('removed-7', '{first}', '{first}', 7, '{STREET}', {MUNICIPALITY_CODE}), \
             ('current-7', '{second}', NULL, 7, '{STREET}', {MUNICIPALITY_CODE}), \
             ('current-9', '{first}', NULL, 9, '{STREET}', {MUNICIPALITY_CODE}), \
             ('removed-11', '{first}', '{first}', 11, '{STREET}', {MUNICIPALITY_CODE})",
            get_full_address_history_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             SELECT 'current-' || civic, {MUNICIPALITY_CODE}, civic, '{STREET}', 'RESI', matricule, \
             'POINT(-70 47)' FROM (VALUES (7, NULL), (9, NULL), (11, '{OTHER_MATRICULE}')) a (civic, matricule)",
            get_full_addresses_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, geog) \
             VALUES ('98{OTHER_MATRICULE}', {MUNICIPALITY_CODE}, 'POINT(-70 47)')",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('98{OTHER_MATRICULE}', {MUNICIPALITY_CODE}, 11, 'TEST')",
            get_full_pr_addresses_table()
        ),
    ] {
        sqlx::query(&query).execute(&pool).await.unwrap();
    }

    // (description, civic number, expected rows: source, id, previous and next versions)
    let cases: [(&str, i32, &[&str]); 4] = [
        (
            "removed address",
            5,
            &["rqa_removed removed-5 null \"1900-02-01\""],
        ),
        (
            "removed address replaced by a new one",
            7,
            &["rqa current-7 \"1900-01-01\" null"],
        ),
        (
            "address of the first version of the history",
            9,
            &["rqa current-9 null null"],
        ),
        ("current address of another unit", 11, &[]),
    ];
    let mut found = Vec::new();
    for (_, numero, _) in &cases {
        let sources = get_matched_address_attributes(&MatchedAddress {
            id_provinc: Some(ID_PROVINC.to_string()),
            id_provinc_meme_adresse: None,
            code: MUNICIPALITY_CODE,
            numero: *numero,
            odonyme: "TEST".to_string(),
            combinee: false,
            odonyme_rqa: None,
            odonyme_section: Some(STREET.to_string()),
            osm_id: None,
        })
        .await
        .unwrap();
        let rows: Vec<String> = sources
            .rows
            .iter()
            .filter(|row| row.source.starts_with("rqa"))
            .map(|row| {
                let value = |column: &str| {
                    let attributes = row.attributes.as_array().unwrap();
                    let attribute = attributes.iter().find(|attribute| attribute[0] == column);
                    attribute.map_or(serde_json::Value::Null, |attribute| attribute[1].clone())
                };
                format!(
                    "{} {} {} {}",
                    row.source,
                    value("identifiant_unique_adresse").as_str().unwrap(),
                    value("version_precedente"),
                    value("version_suivante")
                )
            })
            .collect();
        found.push(rows);
    }
    cleanup(&pool).await;

    for ((description, _, expected), rows) in cases.iter().zip(&found) {
        assert_eq!(rows, expected, "{description}");
    }
}
