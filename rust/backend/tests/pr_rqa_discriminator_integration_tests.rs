mod common;

// Property registry address on a combined street without discriminator whose RQA name has one (Allée du Test and
// Allée du Test (Secteur)), its RQA address having no matricule linking it to the unit: both are on the same
// street, the address is combined. The test combined street, RQA address, property registry unit and address are
// deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_rqa_discriminator_integration_tests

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

const MUNICIPALITY_CODE: i32 = 98764;
/// Name of the combined street, without the discriminator of its RQA name
const STREET: &str = "Allée du Test";
const RQA_STREET: &str = "Allée du Test (Secteur)";
/// Street name of the property registry address, the property registry name of the combined street
const PR_STREET: &str = "TEST";
const ID_PROVINC: &str = "98764000000000000001";
const RQA_ID: &str = "pr-rqa-discriminator-test";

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
async fn test_pr_address_on_street_with_rqa_discriminator() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, pr_name, rqa_name, is_complete) \
         VALUES ($1, $2, $3, $4, $5, true)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(parse_street(STREET, MUNICIPALITY_CODE).unwrap().normalized)
    .bind(STREET)
    .bind(PR_STREET)
    .bind(RQA_STREET)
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_GeogFromText('POINT(-61.5 47.5)'))",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, '{PR_STREET}')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, geog) \
             VALUES ('{RQA_ID}', {MUNICIPALITY_CODE}, 7, '{RQA_STREET}', 'RESI', \
             ST_GeogFromText('POINT(-61.5 47.5)'))",
            get_full_rqa_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;

    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let features: Vec<Value> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| {
            let properties = &feature["properties"];
            json!({
                "combinee": properties["combinee"],
                "id_provinc": properties["id_provinc"],
                "odonyme": properties["odonyme"],
            })
        })
        .collect();
    assert_eq!(
        features,
        vec![json!({ "combinee": true, "id_provinc": ID_PROVINC, "odonyme": RQA_STREET })]
    );

    cleanup(&pool).await;
}
