mod common;

// Sources of a RQA address without property registry address, whose matricule is the one of a property registry unit
// which is not used (a vacant lot, see `pr_used_units`): the rows of the unit and of its address are among the
// sources, without the point of the unit. The sources of an address of a property registry unit have the row of
// this unit only, with its point. The test combined street, RQA address, property registry unit and address are
// deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_matricule_unit_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress,
};
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98765;
const STREET: &str = "Allée du Test";
const CIVIC: i32 = 7;
const ID_PROVINC: &str = "98765000000000000001";
/// Matricule of the RQA address: the end of the `id_provinc` of the unit
const MATRICULE: &str = "765000000000000001";
/// Use code of a land which is not developed: its unit is not a used one
const VACANT_LOT_USE_CODE: i32 = 9100;
const UNIT_POINT: [f64; 2] = [-61.5, 47.5];

/// Delete the test combined street, RQA address, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
    for table in [
        get_full_pr_addresses_table(),
        get_full_property_registry_table(),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE id_provinc = $1"))
            .bind(ID_PROVINC)
            .execute(pool)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn test_rqa_matricule_unit_rows() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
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
    for sql in [
        format!(
            "INSERT INTO \"{}\".\"{}_code_utilisation\" (code) VALUES ({VACANT_LOT_USE_CODE}) \
             ON CONFLICT DO NOTHING",
            shared::config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry_2026"),
            shared::config::get_env_value(
                "DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX",
                "property_registry_lookups"
            ),
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, {VACANT_LOT_USE_CODE}, \
             ST_Point({}, {}, 4326)::geography)",
            get_full_property_registry_table(),
            UNIT_POINT[0],
            UNIT_POINT[1]
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, {CIVIC}, 'TEST')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ('rqa-matricule-unit-test', {MUNICIPALITY_CODE}, {CIVIC}, '{STREET}', 'RESI', '{MATRICULE}', \
             ST_Point(-61.5001, 47.5, 4326)::geography)",
            get_full_rqa_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }

    let cases = [
        (
            "RQA address without property registry address: unit of its matricule without its point",
            None,
            None,
        ),
        (
            "address of the property registry unit: its unit only, with its point",
            Some(ID_PROVINC.to_string()),
            Some(UNIT_POINT),
        ),
    ];
    for (description, id_provinc, expected_point) in cases {
        let sources = get_matched_address_attributes(&MatchedAddress {
            id_provinc,
            id_provinc_meme_adresse: None,
            code: MUNICIPALITY_CODE,
            numero: CIVIC,
            odonyme: STREET.to_string(),
            combinee: false,
            odonyme_rqa: Some(STREET.to_string()),
            odonyme_section: None,
            osm_id: None,
        })
        .await
        .unwrap();
        // (id_provinc, point) of the rows of a source
        let rows_of = |source: &str| -> Vec<(Value, Option<[f64; 2]>)> {
            sources
                .rows
                .iter()
                .filter(|row| row.source == source)
                .map(|row| {
                    let id_provinc = row
                        .attributes
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|attribute| attribute[0] == "id_provinc")
                        .map(|attribute| attribute[1].clone());
                    (id_provinc.unwrap_or(Value::Null), row.coordinates)
                })
                .collect()
        };
        assert_eq!(
            rows_of("pr"),
            vec![(json!(ID_PROVINC), expected_point)],
            "{description}"
        );
        assert_eq!(
            rows_of("pr_address"),
            vec![(json!(ID_PROVINC), None)],
            "{description}"
        );
    }

    cleanup(&pool).await;
}
