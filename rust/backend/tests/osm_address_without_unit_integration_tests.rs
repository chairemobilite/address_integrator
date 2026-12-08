mod common;

// A property registry unit (7) with RQA units (1-7 and 2-7) on a complete street: the address without unit is an
// address too when the RQA has it (7), and is then to complete in OSM when none of the OSM addresses of the civic
// number is without unit. The test combined street, RQA addresses, OSM addresses, property registry unit and
// address are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_address_without_unit_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98775;
const STREET: &str = "Allée du Test";
const ID_PROVINC: &str = "98775000000000000001";
const OSM_ID: &str = "node/987750001";

/// Delete the test RQA and OSM addresses
async fn delete_rqa_and_osm_addresses(pool: &Pool<Postgres>) {
    for table in [get_full_rqa_table(), get_full_osm_addresses_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Delete the test combined street, RQA addresses, OSM addresses, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_rqa_and_osm_addresses(pool).await;
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .execute(pool)
    .await
    .unwrap();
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

/// A case of `test_address_without_unit_in_osm`
struct Case {
    description: &'static str,
    /// Units of the RQA addresses at the civic number, none for the address without unit
    rqa_units: &'static [Option<&'static str>],
    /// Unit of each address record of the OSM element, none for an address without unit
    osm_units: &'static [Option<&'static str>],
    /// Expected `sans_unite`, `osm_unites_manquantes` and `osm_unites_avec_sans_unite`
    expected: Value,
}

#[tokio::test]
#[ignore = "the units are not compared with OSM for now (`CHECK_UNITS` in matched_addresses/osm.rs)"]
async fn test_address_without_unit_in_osm() {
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
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, 'TEST')",
            get_full_pr_addresses_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;

    let cases = [
        Case {
            description: "units in OSM, without the address without unit",
            rqa_units: &[None, Some("1"), Some("2")],
            osm_units: &[Some("2"), Some("1")],
            expected: json!({
                "sans_unite": true,
                "osm_unites_manquantes": null,
                "osm_unites_avec_sans_unite": ";1;2",
            }),
        },
        Case {
            description: "units in OSM after an empty element",
            rqa_units: &[None, Some("1"), Some("2")],
            osm_units: &[None, Some("1"), Some("2")],
            expected: json!({
                "sans_unite": true,
                "osm_unites_manquantes": null,
                "osm_unites_avec_sans_unite": null,
            }),
        },
        Case {
            description: "OSM address without unit only",
            rqa_units: &[None, Some("1"), Some("2")],
            osm_units: &[None],
            expected: json!({
                "sans_unite": true,
                "osm_unites_manquantes": ["1", "2"],
                "osm_unites_avec_sans_unite": null,
            }),
        },
        Case {
            description: "RQA without the address without unit",
            rqa_units: &[Some("1"), Some("2")],
            osm_units: &[Some("1"), Some("2")],
            expected: json!({
                "sans_unite": false,
                "osm_unites_manquantes": null,
                "osm_unites_avec_sans_unite": null,
            }),
        },
    ];
    for case in cases {
        delete_rqa_and_osm_addresses(&pool).await;
        for (index, unit) in case.rqa_units.iter().enumerate() {
            sqlx::query(&format!(
                "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, numero_unite, \
                 odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
                 VALUES ($1, $2, 7, $3, $4, 'RESI', right($5, 18), ST_Point(-61.5, 47.5, 4326)::geography)",
                get_full_rqa_table()
            ))
            .bind(format!("osm-address-without-unit-test-{index}"))
            .bind(MUNICIPALITY_CODE)
            .bind(unit)
            .bind(STREET)
            .bind(ID_PROVINC)
            .execute(&pool)
            .await
            .unwrap();
        }
        for unit in case.osm_units {
            sqlx::query(&format!(
                "INSERT INTO {} (osm_id, element_type, element_id, housenumber, unit, street, municipality_code, \
                 geog) VALUES ($1, 'node', 987750001, '7', $2, $3, $4, ST_Point(-61.5, 47.5, 4326)::geography)",
                get_full_osm_addresses_table()
            ))
            .bind(OSM_ID)
            .bind(unit)
            .bind(STREET)
            .bind(MUNICIPALITY_CODE)
            .execute(&pool)
            .await
            .unwrap();
        }
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        let addresses: Vec<Value> = geojson["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|feature| {
                let properties = &feature["properties"];
                json!({
                    "sans_unite": properties["sans_unite"],
                    "osm_unites_manquantes": properties["osm_unites_manquantes"],
                    "osm_unites_avec_sans_unite": properties["osm_unites_avec_sans_unite"],
                })
            })
            .collect();
        assert_eq!(addresses, vec![case.expected], "{}", case.description);
    }

    cleanup(&pool).await;
}
