mod common;

// Property registry address whose unit point is closer to another OSM street than to the street of the address, its
// RQA point being closest to the street of the address: the point of the unit is on the wrong lot and the address is
// not combined, unless the point is on the entrance of the unit (a house at the end of a lane, behind the lots of
// the next street). The test combined street, RQA address, OSM streets, property registry unit and address are
// deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_on_other_street_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::openstreetmap::connection::get_full_streets_table as get_full_osm_streets_table;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98763;
const STREET: &str = "Allée du Test";
const ID_PROVINC: &str = "98763000000000000001";
/// Matricule of the RQA address of the unit: the end of its `id_provinc`
const MATRICULE: &str = "763000000000000001";
/// OSM street of the address, which ends 75 m west of the point of the unit, and other OSM street, 55 m north of it
const OSM_STREETS: [(&str, i64, &str, &str); 2] = [
    (
        "way/987630001",
        987630001,
        STREET,
        "LINESTRING(-61.502 47.5, -61.501 47.5)",
    ),
    (
        "way/987630002",
        987630002,
        "Chemin Autre",
        "LINESTRING(-61.5005 47.5005, -61.4995 47.5005)",
    ),
];
/// Point of the unit, on its door
const UNIT_POINT: &str = "POINT(-61.5 47.5)";
/// Point of the RQA address, 11 m from the OSM street of the address and 91 m from the point of the unit
const RQA_POINT: &str = "POINT(-61.5012 47.5001)";

/// Delete the test combined street, RQA address, OSM streets, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [
        get_full_combined_streets_table(),
        get_full_rqa_table(),
        get_full_osm_streets_table(),
    ] {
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
async fn test_pr_on_other_street() {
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
    for (osm_id, element_id, name, line) in OSM_STREETS {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, highway, name, municipality_code, geog) \
             VALUES ($1, 'way', $2, 'residential', $3, $4, ST_GeogFromText($5))",
            get_full_osm_streets_table()
        ))
        .bind(osm_id)
        .bind(element_id)
        .bind(name)
        .bind(MUNICIPALITY_CODE)
        .bind(line)
        .execute(&pool)
        .await
        .unwrap();
    }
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_GeogFromText('{UNIT_POINT}'))",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, 'TEST')",
            get_full_pr_addresses_table()
        ),
        // The address without unit is the one compared, not the one of its unit 2, on the point of the property
        // registry unit
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, numero_unite, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ('a-pr-on-other-street-test', {MUNICIPALITY_CODE}, 7, '2', '{STREET}', 'RESI', '{MATRICULE}', \
             ST_GeogFromText('{UNIT_POINT}')), \
             ('pr-on-other-street-test', {MUNICIPALITY_CODE}, 7, NULL, '{STREET}', 'RESI', '{MATRICULE}', \
             ST_GeogFromText('{RQA_POINT}'))",
            get_full_rqa_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;

    let cases = [
        (
            "point of the unit not on its entrance: on the wrong lot",
            None,
            json!({
                "combinee": false,
                "raison": "pr_on_other_street",
                "rqa_comparee": "pr-on-other-street-test",
            }),
        ),
        (
            "point of the unit on its entrance: on its lot",
            Some(true),
            json!({ "combinee": true, "raison": null, "rqa_comparee": null }),
        ),
    ];
    for (description, entrance_aligned, expected) in cases {
        sqlx::query(&format!(
            "UPDATE {} SET geog_changed_entrance_aligned = $2 WHERE id_provinc = $1",
            get_full_property_registry_table()
        ))
        .bind(ID_PROVINC)
        .bind(entrance_aligned)
        .execute(&pool)
        .await
        .unwrap();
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
                    "raison": properties["raison"],
                    "rqa_comparee": properties["rqa_comparee"],
                })
            })
            .collect();
        assert_eq!(features, vec![expected], "{description}");
    }

    cleanup(&pool).await;
}
