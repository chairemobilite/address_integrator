mod common;

// Two property registry units with the same address (7), the RQA address having the matricule of the first one:
// the second one is on the combined address of the first one when its point is beside it (the same building), and
// not combined when farther (another building of the lot, whose address the RQA lacks). The test combined street, RQA address,
// property registry units and addresses are deleted before and after, the property registry street names being
// refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_units_same_building_integration_tests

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

const MUNICIPALITY_CODE: i32 = 98776;
const STREET: &str = "Allée du Test";
/// Unit of the matricule of the RQA address
const RQA_UNIT: &str = "98776000000000000001";
const OTHER_UNIT: &str = "98776000000000000002";
const LONGITUDE: f64 = -61.5;
const LATITUDE: f64 = 47.5;

/// Delete the test property registry units and addresses
async fn delete_units(pool: &Pool<Postgres>) {
    for table in [
        get_full_pr_addresses_table(),
        get_full_property_registry_table(),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE id_provinc IN ($1, $2)"))
            .bind(RQA_UNIT)
            .bind(OTHER_UNIT)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Delete the test combined street, RQA address, property registry units and addresses
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
    delete_units(pool).await;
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

/// A case of `test_unit_beside_the_unit_of_the_rqa_matricule`
struct Case {
    description: &'static str,
    /// Latitude of the other unit, north of the unit of the RQA matricule
    other_latitude: f64,
    /// Expected `combinee`, `raison` and `id_provinc_meme_batiment` of the unit of the RQA matricule
    expected_rqa_unit: Value,
    /// Expected `combinee`, `raison` and `id_provinc_meme_batiment` of the other unit, none without address of its
    /// own
    expected_other_unit: Option<Value>,
}

#[tokio::test]
async fn test_unit_beside_the_unit_of_the_rqa_matricule() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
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
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
         VALUES ('pr-units-same-building-test-7', $1, 7, $2, 'RESI', right($3, 18), \
         ST_Point($4, $5, 4326)::geography)",
        get_full_rqa_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(STREET)
    .bind(RQA_UNIT)
    .bind(LONGITUDE)
    .bind(LATITUDE)
    .execute(&pool)
    .await
    .unwrap();

    let cases = [
        Case {
            description: "about 4 m from the unit of the RQA matricule",
            other_latitude: LATITUDE + 0.00004,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_batiment": [OTHER_UNIT],
            }),
            expected_other_unit: None,
        },
        Case {
            description: "about 110 m from the unit of the RQA matricule",
            other_latitude: LATITUDE + 0.001,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_batiment": null,
            }),
            expected_other_unit: Some(json!({
                "combinee": false,
                "raison": "rqa_of_other_unit",
                "id_provinc_meme_batiment": null,
            })),
        },
    ];
    for case in cases {
        delete_units(&pool).await;
        for (id_provinc, latitude) in [(RQA_UNIT, LATITUDE), (OTHER_UNIT, case.other_latitude)] {
            for sql in [
                format!(
                    "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) VALUES ('{id_provinc}', \
                     {MUNICIPALITY_CODE}, 1000, ST_Point({LONGITUDE}, {latitude}, 4326)::geography)",
                    get_full_property_registry_table()
                ),
                format!(
                    "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
                     VALUES ('{id_provinc}', {MUNICIPALITY_CODE}, 7, 'TEST')",
                    get_full_pr_addresses_table()
                ),
            ] {
                sqlx::query(&sql).execute(&pool).await.unwrap();
            }
        }
        refresh_street_names(&pool).await;
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        let status_of = |id_provinc: &str| -> Vec<Value> {
            geojson["features"]
                .as_array()
                .unwrap()
                .iter()
                .map(|feature| &feature["properties"])
                .filter(|properties| properties["id_provinc"] == id_provinc)
                .map(|properties| {
                    json!({
                        "combinee": properties["combinee"],
                        "raison": properties["raison"],
                        "id_provinc_meme_batiment": properties["id_provinc_meme_batiment"],
                    })
                })
                .collect()
        };
        assert_eq!(
            status_of(RQA_UNIT),
            vec![case.expected_rqa_unit],
            "unit of the RQA matricule, the other one {}",
            case.description
        );
        assert_eq!(
            status_of(OTHER_UNIT),
            case.expected_other_unit.into_iter().collect::<Vec<_>>(),
            "{}",
            case.description
        );
    }

    cleanup(&pool).await;
}
