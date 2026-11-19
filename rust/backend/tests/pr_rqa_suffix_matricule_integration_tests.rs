mod common;

// Two property registry units whose addresses have a civic suffix (7-A and 7-B, two houses), each one with its RQA
// address with the same suffix by its matricule, without RQA address 7: the civic suffixes make distinct addresses,
// each one combined with its unit. The test combined street, RQA addresses, property registry units and addresses
// are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_rqa_suffix_matricule_integration_tests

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

const MUNICIPALITY_CODE: i32 = 98774;
const STREET: &str = "Allée du Test";
/// (`id_provinc`, civic suffix, RQA id, longitude) of each house
const HOUSES: [(&str, &str, &str, f64); 2] = [
    (
        "98774000000000000001",
        "A",
        "pr-rqa-suffix-matricule-test-7a",
        -61.5,
    ),
    (
        "98774000000000000002",
        "B",
        "pr-rqa-suffix-matricule-test-7b",
        -61.4995,
    ),
];

/// Delete the test combined street, RQA addresses, property registry units and addresses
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
        sqlx::query(&format!("DELETE FROM {table} WHERE id_provinc IN ($1, $2)"))
            .bind(HOUSES[0].0)
            .bind(HOUSES[1].0)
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
async fn test_rqa_suffix_of_the_unit_of_its_matricule() {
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
    // The use code of the units is one of a used unit (see `pr_used_units`), kept in the lookup table
    sqlx::query(&format!(
        "INSERT INTO \"{}\".\"{}_code_utilisation\" (code) VALUES (1000) ON CONFLICT DO NOTHING",
        shared::config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry_2026"),
        shared::config::get_env_value(
            "DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX",
            "property_registry_lookups"
        ),
    ))
    .execute(&pool)
    .await
    .unwrap();
    for (id_provinc, suffix, _, longitude) in HOUSES {
        for sql in [
            format!(
                "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) \
                 VALUES ('{id_provinc}', {MUNICIPALITY_CODE}, 1000, ST_Point({longitude}, 47.5, 4326)::geography)",
                get_full_property_registry_table()
            ),
            format!(
                "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_civic_letter_start, \
                 address_street_name) VALUES ('{id_provinc}', {MUNICIPALITY_CODE}, 7, '{suffix}', 'TEST')",
                get_full_pr_addresses_table()
            ),
        ] {
            sqlx::query(&sql).execute(&pool).await.unwrap();
        }
    }
    refresh_street_names(&pool).await;
    for (id_provinc, suffix, rqa_id, longitude) in HOUSES {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             numero_municipal_suffixe, odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ($1, $2, 7, $3, $4, 'RESI', right($5, 18), ST_Point($6, 47.5, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(rqa_id)
        .bind(MUNICIPALITY_CODE)
        .bind(suffix)
        .bind(STREET)
        .bind(id_provinc)
        .bind(longitude)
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
                "id_provinc": properties["id_provinc"],
                "etiquette": properties["etiquette"],
                "combinee": properties["combinee"],
                "raison": properties["raison"],
            })
        })
        .collect();
    addresses.sort_by_key(|address| address["etiquette"].as_str().map(String::from));
    let expected: Vec<Value> = HOUSES
        .iter()
        .map(|(id_provinc, suffix, _, _)| {
            json!({
                "id_provinc": id_provinc,
                "etiquette": format!("7{suffix}"),
                "combinee": true,
                "raison": null,
            })
        })
        .collect();
    assert_eq!(addresses, expected);

    cleanup(&pool).await;
}
