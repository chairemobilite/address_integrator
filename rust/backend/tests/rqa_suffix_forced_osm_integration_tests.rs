mod common;

// Combined address with a civic suffix of the RQA (7A, of the property registry unit of 7) whose OSM address is
// farther than the tolerance of the point of the unit: accepted as it is by hand, on its RQA address, it is in OSM,
// until the decision is cancelled. On the point of its unit, it can be moved by hand on its own door: no longer
// too far once on its OSM point. The test decision, combined street, RQA addresses, OSM address, property
// registry unit and address are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_suffix_forced_osm_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, move_rqa_address, unforce_osm_address, AddressAction,
    DecidedAddress,
};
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

const MUNICIPALITY_CODE: i32 = 98768;
const STREET: &str = "Allée du Test";
const ID_PROVINC: &str = "98768000000000000001";
/// Matricule of the RQA addresses of the unit: the end of its `id_provinc`
const MATRICULE: &str = "768000000000000001";
const RQA_7A: &str = "rqa-suffix-forced-osm-test-7a";
/// OSM node of 7A, 5.6 m north of the point of the unit: farther than the tolerance of a point of a unit
const OSM_ID: &str = "node/987680001";
const OSM_POINT: (f64, f64) = (-61.5, 47.50005);

/// The test RQA address with the civic suffix
fn rqa_7a() -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_7A.to_string(),
    }
}

/// Delete the test decision, combined street, RQA addresses, OSM address, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&rqa_7a()).await.unwrap();
    for table in [
        get_full_combined_streets_table(),
        get_full_rqa_table(),
        get_full_osm_addresses_table(),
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

/// OSM status of 7A, its status without the OSM address accepted as it is, and whether its point can be moved and is
/// to place on its door
async fn osm_status_of_7a() -> Value {
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let statuses: Vec<Value> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|feature| feature["properties"]["etiquette"] == "7A")
        .map(|feature| {
            let properties = &feature["properties"];
            json!({
                "osm": properties["osm"],
                "osm_force": properties["osm_force"],
                "deplacable": properties["deplacable"],
                "a_placer": properties["a_placer"],
            })
        })
        .collect();
    assert_eq!(statuses.len(), 1, "one address 7A");
    statuses[0].clone()
}

#[tokio::test]
async fn test_rqa_suffix_forced_osm_address() {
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
        format!(
            "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, municipality_code, geog) \
             VALUES ('{OSM_ID}', 'node', 987680001, '7A', '{STREET}', {MUNICIPALITY_CODE}, \
             ST_Point({}, {}, 4326)::geography)",
            get_full_osm_addresses_table(),
            OSM_POINT.0,
            OSM_POINT.1
        ),
        // Inserting a point sets it, see the trigger of the table: this one is not on its door
        format!(
            "UPDATE {} SET geog_changed_entrance_aligned = NULL WHERE id_provinc = '{ID_PROVINC}'",
            get_full_property_registry_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;
    for (id, suffix) in [("rqa-suffix-forced-osm-test-7", None), (RQA_7A, Some("A"))] {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             numero_municipal_suffixe, odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ($1, $2, 7, $3, $4, 'RESI', $5, ST_Point(-61.5, 47.5, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .bind(suffix)
        .bind(STREET)
        .bind(MATRICULE)
        .execute(&pool)
        .await
        .unwrap();
    }

    let to_correct =
        json!({ "osm": "a_corriger", "osm_force": null, "deplacable": true, "a_placer": true });
    assert_eq!(osm_status_of_7a().await, to_correct, "before the decision");

    decide_address(&rqa_7a(), AddressAction::ForceOsm, None, Some(OSM_ID), None)
        .await
        .unwrap();
    assert_eq!(
        osm_status_of_7a().await,
        // Accepted too far from its point, but still without its city
        json!({ "osm": "a_completer", "osm_force": "a_corriger", "deplacable": true, "a_placer": true }),
        "OSM address accepted as it is"
    );

    unforce_osm_address(&rqa_7a()).await.unwrap();
    assert_eq!(osm_status_of_7a().await, to_correct, "decision cancelled");

    move_rqa_address(RQA_7A, OSM_POINT, false).await.unwrap();
    assert_eq!(
        osm_status_of_7a().await,
        // No longer too far: the test OSM address only lacks its city
        json!({ "osm": "a_completer", "osm_force": null, "deplacable": true, "a_placer": false }),
        "moved by hand on its OSM point"
    );

    cleanup(&pool).await;
}
