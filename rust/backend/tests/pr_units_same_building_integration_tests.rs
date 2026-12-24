mod common;

// Two property registry units with the same address (7), the RQA address having the matricule of the first one:
// the second one is on the combined address of the first one when its point is beside it (the same building), or when
// OSM has the address on its point (another building with the same address), and not combined otherwise (another
// building of the lot, whose address the RQA lacks) unless kept by hand. The test combined street, RQA address, OSM
// address, decision, property registry units and addresses are deleted before and after, the property registry street
// names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_units_same_building_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, AddressAction, DecidedAddress, PrAddressKey,
};
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::{
    get_matched_addresses_geojson, get_municipality_addresses_geojson,
};
use backend::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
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
/// Latitude of the other unit about 110 m north of the unit of the RQA matricule
const FAR_LATITUDE: f64 = LATITUDE + 0.001;

/// Address of the other unit, decided by hand
fn other_unit_address() -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: OTHER_UNIT.to_string(),
        numero: 7,
        odonyme: "TEST".to_string(),
    })
}

/// Delete the test property registry units and addresses, the OSM address and the decision on the other unit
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
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_osm_addresses_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .execute(pool)
    .await
    .unwrap();
    delete_address_decision(&other_unit_address())
        .await
        .unwrap();
}

/// Delete the test combined street, RQA address, OSM address, decision, property registry units and addresses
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

/// `combinee`, `raison` and `id_provinc_meme_adresse` of the features of a unit
fn status_of(geojson: &Value, id_provinc: &str) -> Vec<Value> {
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
                "id_provinc_meme_adresse": properties["id_provinc_meme_adresse"],
            })
        })
        .collect()
}

/// A case of `test_unit_with_the_address_of_the_unit_of_the_rqa_matricule`
struct Case {
    description: &'static str,
    /// Latitude of the other unit, north of the unit of the RQA matricule
    other_latitude: f64,
    /// Latitude of the OSM address, none without OSM address
    osm_latitude: Option<f64>,
    /// The address of the other unit is kept by hand
    kept: bool,
    /// Expected `combinee`, `raison` and `id_provinc_meme_adresse` of the unit of the RQA matricule
    expected_rqa_unit: Value,
    /// Expected `combinee`, `raison` and `id_provinc_meme_adresse` of the other unit, none without address of its
    /// own
    expected_other_unit: Option<Value>,
}

#[tokio::test]
async fn test_unit_with_the_address_of_the_unit_of_the_rqa_matricule() {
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
            osm_latitude: None,
            kept: false,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_adresse": [OTHER_UNIT],
            }),
            expected_other_unit: None,
        },
        Case {
            description: "about 110 m from the unit of the RQA matricule",
            other_latitude: FAR_LATITUDE,
            osm_latitude: None,
            kept: false,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_adresse": null,
            }),
            expected_other_unit: Some(json!({
                "combinee": false,
                "raison": "rqa_of_other_unit",
                "id_provinc_meme_adresse": null,
            })),
        },
        Case {
            description:
                "about 110 m from the unit of the RQA matricule, the OSM address on this unit",
            other_latitude: FAR_LATITUDE,
            osm_latitude: Some(LATITUDE),
            kept: false,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_adresse": null,
            }),
            expected_other_unit: Some(json!({
                "combinee": false,
                "raison": "rqa_of_other_unit",
                "id_provinc_meme_adresse": null,
            })),
        },
        Case {
            description:
                "about 110 m from the unit of the RQA matricule, about 1 m from the OSM address",
            other_latitude: FAR_LATITUDE,
            osm_latitude: Some(FAR_LATITUDE + 0.00001),
            kept: false,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_adresse": [OTHER_UNIT],
            }),
            expected_other_unit: None,
        },
        Case {
            description:
                "about 110 m from the unit of the RQA matricule, on the OSM address, kept by hand",
            other_latitude: FAR_LATITUDE,
            osm_latitude: Some(FAR_LATITUDE),
            kept: true,
            expected_rqa_unit: json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_adresse": null,
            }),
            expected_other_unit: Some(json!({
                "combinee": true,
                "raison": null,
                "id_provinc_meme_adresse": null,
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
        if let Some(osm_latitude) = case.osm_latitude {
            sqlx::query(&format!(
                "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, housenumber, street, geog) \
                 VALUES ('node/990000000031', 'node', 990000000031, $1, '7', $2, ST_Point($3, $4, 4326)::geography)",
                get_full_osm_addresses_table()
            ))
            .bind(MUNICIPALITY_CODE)
            .bind(STREET)
            .bind(LONGITUDE)
            .bind(osm_latitude)
            .execute(&pool)
            .await
            .unwrap();
        }
        if case.kept {
            decide_address(&other_unit_address(), AddressAction::Keep, None, None, None)
                .await
                .unwrap();
        }
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        assert_eq!(
            status_of(&geojson, RQA_UNIT),
            vec![case.expected_rqa_unit],
            "unit of the RQA matricule, the other one {}",
            case.description
        );
        assert_eq!(
            status_of(&geojson, OTHER_UNIT),
            case.expected_other_unit
                .clone()
                .into_iter()
                .collect::<Vec<_>>(),
            "{}",
            case.description
        );
        // In a map view with the other unit only, it has the same status: nothing when it is on the combined address
        // of the unit of the RQA matricule, out of the view
        if case.other_latitude == FAR_LATITUDE {
            let view = get_matched_addresses_geojson([
                LONGITUDE - 0.0001,
                FAR_LATITUDE - 0.0001,
                LONGITUDE + 0.0001,
                FAR_LATITUDE + 0.0001,
            ])
            .await
            .unwrap();
            assert_eq!(
                status_of(&view, OTHER_UNIT),
                case.expected_other_unit.into_iter().collect::<Vec<_>>(),
                "{}, in a view without the unit of the RQA matricule",
                case.description
            );
        }
    }

    cleanup(&pool).await;
}
