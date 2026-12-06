mod common;

// Address ignored by hand in the address validation, to validate again once one of its sources changes. The test
// RQA address, OSM address, property registry unit, decision and ignored address are deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test ignored_addresses_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, AddressAction, DecidedAddress,
};
use backend::db::combined::connection::{
    get_full_combined_address_decisions_table, get_full_combined_ignored_addresses_table,
};
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98759;
const RQA_ID: &str = "ignored-address-test";
const OSM_ID: &str = "node/987590001";
const STREET: &str = "Chemin du Test";
const CIVIC: i32 = 12;
/// Unit of the municipality, on another street: the addresses of a municipality without property registry
/// address are not matched
const ID_PROVINC: &str = "98759000000000000001";

/// The test RQA address, without property registry address
fn address() -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_ID.to_string(),
    }
}

/// Delete the test decision, ignored address and source addresses
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&address()).await.unwrap();
    for (table, column, id) in [
        (get_full_rqa_table(), "identifiant_unique_adresse", RQA_ID),
        (get_full_osm_addresses_table(), "osm_id", OSM_ID),
        (get_full_pr_addresses_table(), "id_provinc", ID_PROVINC),
        (get_full_property_registry_table(), "id_provinc", ID_PROVINC),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
    }
}

async fn execute(pool: &Pool<Postgres>, sql: &str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

/// Decision, whether it is to validate again, the sources which changed and the reason of the decision, of the
/// feature of the test RQA address in the address validation
async fn feature() -> Value {
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let properties = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| &feature["properties"])
        .find(|properties| properties["identifiant_unique_adresse"] == RQA_ID)
        .expect("feature of the test RQA address");
    json!({
        "decision": properties["decision"],
        "a_revalider": properties["a_revalider"],
        "sources_modifiees": properties["sources_modifiees"],
        "raison_decision": properties["raison_decision"],
    })
}

/// Expected `feature` of an ignored address, to validate again when sources changed
fn ignored(changed_sources: &[&str], reason: &str) -> Value {
    json!({
        "decision": changed_sources.is_empty().then_some("ignore"),
        "a_revalider": !changed_sources.is_empty(),
        "sources_modifiees": (!changed_sources.is_empty()).then_some(changed_sources),
        "raison_decision": reason,
    })
}

#[tokio::test]
async fn test_ignored_address_to_validate_again() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    let (rqa, osm) = (get_full_rqa_table(), get_full_osm_addresses_table());

    // Unknown address
    assert!(
        decide_address(&address(), AddressAction::Ignore, None, None, None)
            .await
            .is_err()
    );
    // The use code of the unit is one of a used unit (see `pr_used_units`), kept in the lookup table
    execute(
        &pool,
        &format!(
            "INSERT INTO \"{}\".\"{}_code_utilisation\" (code) VALUES (1000) ON CONFLICT DO NOTHING",
            shared::config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry_2026"),
            shared::config::get_env_value(
                "DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX",
                "property_registry_lookups"
            ),
        ),
    )
    .await;
    execute(
        &pool,
        &format!(
            "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_GeogFromText('POINT(-61.6 47.6)'))",
            get_full_property_registry_table()
        ),
    )
    .await;
    execute(
        &pool,
        &format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 900, 'AUTRE')",
            get_full_pr_addresses_table()
        ),
    )
    .await;
    execute(
        &pool,
        &format!(
            "INSERT INTO {rqa} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, date_creation, date_modification, geog) \
             VALUES ('{RQA_ID}', {MUNICIPALITY_CODE}, {CIVIC}, '{STREET}', 'SACO', '2020-01-01', '2026-01-01', \
             ST_GeogFromText('POINT(-61.5 47.5)'))"
        ),
    )
    .await;
    assert_eq!(
        feature().await,
        json!({ "decision": null, "a_revalider": false, "sources_modifiees": null, "raison_decision": null }),
        "not ignored yet"
    );

    // Ignored: replaces the previous decision on its RQA address
    decide_address(&address(), AddressAction::Postpone, None, None, None)
        .await
        .unwrap();
    decide_address(
        &address(),
        AddressAction::Ignore,
        Some("Stationnement"),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(feature().await, ignored(&[], "Stationnement"), "ignored");
    let (decisions,): (i64,) = sqlx::query_as(&format!(
        "SELECT count(*) FROM {} WHERE source = 'rqa' AND source_id = $1",
        get_full_combined_address_decisions_table()
    ))
    .bind(RQA_ID)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(decisions, 0, "postponed decision replaced");

    // Ignored before the fingerprints: it takes its current ones when first read, the changes below being found
    execute(
        &pool,
        &format!(
            "UPDATE {} SET source_versions = NULL WHERE municipality_code = {MUNICIPALITY_CODE}",
            get_full_combined_ignored_addresses_table()
        ),
    )
    .await;
    assert_eq!(
        feature().await,
        ignored(&[], "Stationnement"),
        "without fingerprints"
    );

    // (description, change of a source, expected sources which changed), in sequence, the address being ignored
    // again after each change
    let cases = [
        (
            "modification date of the RQA address alone",
            format!("UPDATE {rqa} SET date_modification = '2026-06-01' WHERE identifiant_unique_adresse = '{RQA_ID}'"),
            vec![],
        ),
        (
            "category of the RQA address",
            format!("UPDATE {rqa} SET categorie = 'RESI' WHERE identifiant_unique_adresse = '{RQA_ID}'"),
            vec!["rqa"],
        ),
        (
            "date the RQA address came into effect",
            format!("UPDATE {rqa} SET date_creation = '2026-05-01' WHERE identifiant_unique_adresse = '{RQA_ID}'"),
            vec!["rqa"],
        ),
        (
            "address added in OSM",
            format!(
                "INSERT INTO {osm} (osm_id, element_type, element_id, housenumber, street, municipality_code, geog) \
                 VALUES ('{OSM_ID}', 'node', 987590001, '{CIVIC}', '{STREET}', {MUNICIPALITY_CODE}, \
                 ST_GeogFromText('POINT(-61.5 47.5)'))"
            ),
            vec!["osm"],
        ),
        (
            "tag of the OSM address",
            format!("UPDATE {osm} SET postcode = 'G4T 1A1' WHERE osm_id = '{OSM_ID}'"),
            vec!["osm"],
        ),
        (
            "point of the OSM address",
            format!("UPDATE {osm} SET geog = ST_GeogFromText('POINT(-61.5001 47.5)') WHERE osm_id = '{OSM_ID}'"),
            vec!["osm"],
        ),
        (
            "RQA and OSM addresses",
            format!(
                "WITH o AS (DELETE FROM {osm} WHERE osm_id = '{OSM_ID}') \
                 UPDATE {rqa} SET numero_unite = '2' WHERE identifiant_unique_adresse = '{RQA_ID}'"
            ),
            vec!["rqa", "osm"],
        ),
    ];
    for (description, change, changed_sources) in cases {
        execute(&pool, &change).await;
        assert_eq!(
            feature().await,
            ignored(&changed_sources, "Stationnement"),
            "{description}"
        );
        // Ignored again without reason: the previous one is kept
        decide_address(&address(), AddressAction::Ignore, None, None, None)
            .await
            .unwrap();
        assert_eq!(
            feature().await,
            ignored(&[], "Stationnement"),
            "{description}, ignored again"
        );
    }

    // Another decision: no longer ignored
    decide_address(&address(), AddressAction::Postpone, None, None, None)
        .await
        .unwrap();
    assert_eq!(feature().await["decision"], "postpone");

    // Ignored, then cancelled
    decide_address(&address(), AddressAction::Ignore, None, None, None)
        .await
        .unwrap();
    delete_address_decision(&address()).await.unwrap();
    assert_eq!(
        feature().await,
        json!({ "decision": null, "a_revalider": false, "sources_modifiees": null, "raison_decision": null }),
        "cancelled"
    );

    // Ignored at the same time, as on several units of its civic number: ignored once, without error
    let rqa_address = address();
    let ignore = || decide_address(&rqa_address, AddressAction::Ignore, None, None, None);
    let (first, second, third) = tokio::join!(ignore(), ignore(), ignore());
    for result in [first, second, third] {
        result.unwrap();
    }
    assert_eq!(feature().await["decision"], "ignore");
    delete_address_decision(&address()).await.unwrap();

    cleanup(&pool).await;
}
