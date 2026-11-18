mod common;

// Property registry address of a civic number range whose start has a unit (7-1 à 11), whose unit has the RQA
// addresses 7 with its unit 1, 9 and 11: each civic number of the range is a combined address, the unit being the
// one of the first civic number only. The test combined street, RQA addresses, property registry unit and address
// are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_lettered_range_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98771;
const STREET: &str = "Allée du Test";
const ID_PROVINC: &str = "98771000000000000001";
/// Matricule of the RQA addresses of the unit: the end of its `id_provinc`
const MATRICULE: &str = "771000000000000001";
/// (RQA id, civic number, unit) of the RQA addresses of the unit
const RQA_ADDRESSES: [(&str, i32, Option<&str>); 4] = [
    ("pr-lettered-range-test-7", 7, None),
    ("pr-lettered-range-test-7-1", 7, Some("1")),
    ("pr-lettered-range-test-9", 9, None),
    ("pr-lettered-range-test-11", 11, None),
];

/// Delete the test combined street, RQA addresses, property registry unit and address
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
    refresh_street_names(pool).await;
}

/// Refresh the street names of the property registry addresses, a materialized view
async fn refresh_street_names(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "REFRESH MATERIALIZED VIEW {}",
        get_full_pr_street_names_view()
    ))
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_pr_lettered_range() {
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
    // The use code of the unit is one of a used unit (see `pr_used_units`), kept in the lookup table
    for sql in [
        format!(
            "INSERT INTO \"{}\".\"{}_code_utilisation\" (code) VALUES (1000) ON CONFLICT DO NOTHING",
            shared::config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry_2026"),
            shared::config::get_env_value(
                "DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX",
                "property_registry_lookups"
            ),
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_Point(-61.5, 47.5, 4326)::geography)",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_civic_letter_start, \
             address_civic_number_end, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, '1', 11, 'TEST')",
            get_full_pr_addresses_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;
    for (id, civic, unit) in RQA_ADDRESSES {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, numero_unite, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ($1, $2, $3, $4, $5, 'RESI', $6, ST_Point(-61.5, 47.5, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .bind(civic)
        .bind(unit)
        .bind(STREET)
        .bind(MATRICULE)
        .execute(&pool)
        .await
        .unwrap();
    }

    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let mut addresses: Vec<Value> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| {
            let properties = &feature["properties"];
            json!({
                "numero": properties["numero"],
                "combinee": properties["combinee"],
                "unites": properties["unites"],
            })
        })
        .collect();
    addresses.sort_by_key(|address| address["numero"].as_i64());
    assert_eq!(
        addresses,
        vec![
            json!({ "numero": 7, "combinee": true, "unites": "1" }),
            json!({ "numero": 9, "combinee": true, "unites": null }),
            json!({ "numero": 11, "combinee": true, "unites": null }),
        ]
    );

    cleanup(&pool).await;
}
