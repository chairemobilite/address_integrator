mod common;

// Two property registry units with the same civic number on a street: a building whose address has units (7-1 à
// 7-2) and a house whose address has none (7). The RQA units of the civic number are those of the building, the
// house being combined without unit, with the RQA address without unit, though the RQA gives it the matricule of
// the building as to the units. The test combined street, RQA addresses, property registry units and
// addresses are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_units_of_other_unit_integration_tests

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

const MUNICIPALITY_CODE: i32 = 98773;
const STREET: &str = "Allée du Test";
/// Unit of the building, with the units 1 and 2 in its address
const BUILDING: &str = "98773000000000000001";
/// Unit of the house, without unit in its address
const HOUSE: &str = "98773000000000000002";
/// (RQA id, unit, property registry unit of its matricule) of the RQA addresses at the civic number 7: all with
/// the matricule of the building
const RQA_ADDRESSES: [(&str, Option<&str>, &str); 3] = [
    ("pr-units-of-other-unit-test-7", None, BUILDING),
    ("pr-units-of-other-unit-test-7-1", Some("1"), BUILDING),
    ("pr-units-of-other-unit-test-7-2", Some("2"), BUILDING),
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
            .bind(BUILDING)
            .bind(HOUSE)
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
async fn test_rqa_units_of_the_unit_with_units() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    // The street has the property registry name of the addresses: the house has no RQA address by matricule
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, pr_name, is_complete) \
         VALUES ($1, $2, $3, $3, 'TEST', true)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(parse_street(STREET, MUNICIPALITY_CODE).unwrap().normalized)
    .bind(STREET)
    .execute(&pool)
    .await
    .unwrap();
    // The use code of the units is one of a used unit (see `pr_used_units`), kept in the lookup table; the house is
    // 75 m east of the building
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
            "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) VALUES \
             ('{BUILDING}', {MUNICIPALITY_CODE}, 1000, ST_Point(-61.5, 47.5, 4326)::geography), \
             ('{HOUSE}', {MUNICIPALITY_CODE}, 1000, ST_Point(-61.499, 47.5, 4326)::geography)",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_civic_letter_start, \
             address_civic_number_end, address_civic_letter_end, address_street_name) VALUES \
             ('{BUILDING}', {MUNICIPALITY_CODE}, 7, '1', 7, '2', 'TEST'), \
             ('{HOUSE}', {MUNICIPALITY_CODE}, 7, NULL, NULL, NULL, 'TEST')",
            get_full_pr_addresses_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;
    for (id, unit, pr_unit) in RQA_ADDRESSES {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, numero_unite, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ($1, $2, 7, $3, $4, 'RESI', right($5, 18), ST_Point(-61.5, 47.5, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .bind(unit)
        .bind(STREET)
        .bind(pr_unit)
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
                "combinee": properties["combinee"],
                "raison": properties["raison"],
                "unites": properties["unites"],
            })
        })
        .collect();
    addresses.sort_by_key(|address| address["id_provinc"].as_str().map(String::from));
    assert_eq!(
        addresses,
        vec![
            json!({ "id_provinc": BUILDING, "combinee": true, "raison": null, "unites": "1, 2" }),
            json!({ "id_provinc": HOUSE, "combinee": true, "raison": null, "unites": null }),
        ]
    );

    cleanup(&pool).await;
}
