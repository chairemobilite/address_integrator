mod common;

// accept_osm_but_update_pr and accept_rqa decisions on a property registry address and the reports of the corrected property
// registry of the Chaire Mobilité. The test unit, OSM and RQA addresses and decision are deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_reports_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, get_pr_address_decisions, unaccept_osm_address,
    undo_address_action, AddressAction, DecidedAddress, PrAddressKey, SavedDecision,
};
use backend::db::combined::pr_reports::get_pr_reports_geojson;
use backend::db::openstreetmap::connection::get_full_addresses_table;
use backend::db::property_registry::connection::get_full_property_registry_table;
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98756;
const ID_PROVINC: &str = "98756000000000000001";
const OSM_ID: &str = "node/990000000021";
const RQA_ID: &str = "pr-reports-test-rqa";
/// OSM point of the address, and points of the property registry unit 8 m and 0.5 m from it
const OSM_POINT: &str = "POINT(-73.5 45.5)";
const FAR_POINT: &str = "POINT(-73.5001 45.5)";
const NEAR_POINT: &str = "POINT(-73.500006 45.5)";
/// Point of the property registry unit on the wrong lot, 23 m from the RQA address on the OSM point
const WRONG_LOT_POINT: &str = "POINT(-73.5003 45.5)";

/// The test property registry address
fn address() -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: 50,
        odonyme: "CHEMIN PRINCIPAL".to_string(),
    })
}

/// The saved decision on the test address
async fn saved() -> Option<SavedDecision> {
    get_pr_address_decisions(MUNICIPALITY_CODE)
        .await
        .unwrap()
        .remove(&(ID_PROVINC.to_string(), 50, "CHEMIN PRINCIPAL".to_string()))
}

/// Delete the test decision, unit and OSM address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&address()).await.unwrap();
    for (table, column, id) in [
        (get_full_property_registry_table(), "id_provinc", ID_PROVINC),
        (get_full_addresses_table(), "osm_id", OSM_ID),
        (get_full_rqa_table(), "identifiant_unique_adresse", RQA_ID),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Move the test property registry unit to a WKT point
async fn move_unit(pool: &Pool<Postgres>, point: &str) {
    sqlx::query(&format!(
        "UPDATE {} SET geog = ST_GeogFromText($2) WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(point)
    .execute(pool)
    .await
    .unwrap();
}

/// The decisions share the test unit: one after the other
#[tokio::test]
async fn test_pr_reports() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    accept_osm_reports(&pool).await;
    accept_rqa_reports(&pool).await;
}

/// The accept_osm_but_update_pr decision is kept with the action of the address, and reported until the unit is on
/// the OSM point
async fn accept_osm_reports(pool: &Pool<Postgres>) {
    cleanup(pool).await;
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, geog) VALUES ($1, $2, ST_GeogFromText($3))",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .bind(FAR_POINT)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, housenumber, geog) \
         VALUES ($1, 'node', 990000000021, $2, '50', ST_GeogFromText($3))",
        get_full_addresses_table()
    ))
    .bind(OSM_ID)
    .bind(MUNICIPALITY_CODE)
    .bind(OSM_POINT)
    .execute(pool)
    .await
    .unwrap();

    // The OSM id is required with accept_osm_but_update_pr only
    for (action, osm_id) in [
        (AddressAction::AcceptOsmButUpdatePr, None),
        (AddressAction::Ignore, Some(OSM_ID)),
    ] {
        assert!(
            decide_address(&address(), action, None, osm_id, None)
                .await
                .is_err(),
            "{action:?} {osm_id:?}"
        );
    }
    decide_address(
        &address(),
        AddressAction::AcceptOutOfSequence,
        Some("Numéro vérifié"),
        None,
        None,
    )
    .await
    .unwrap();
    decide_address(
        &address(),
        AddressAction::AcceptOsmButUpdatePr,
        Some("Porte OSM"),
        Some(OSM_ID),
        None,
    )
    .await
    .unwrap();
    // Expected action, reason, accepted OSM id and its reason
    let accepted_with_action = (
        Some(AddressAction::AcceptOutOfSequence),
        Some("Numéro vérifié"),
        Some(OSM_ID),
        Some("Porte OSM"),
    );
    let decision = saved().await.unwrap();
    assert_eq!(
        (
            decision.action,
            decision.reason.as_deref(),
            decision.accepted_osm_id.as_deref(),
            decision.accepted_osm_reason.as_deref()
        ),
        accepted_with_action
    );

    // (point of the unit, expected reported distance): reported until the unit is on the OSM point
    let cases = [(FAR_POINT, Some(7.8)), (NEAR_POINT, None)];
    for (point, distance) in cases {
        move_unit(pool, point).await;
        let reports = get_pr_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
        assert!(reports["name"]
            .as_str()
            .unwrap()
            .contains("Chaire Mobilité"));
        let features = reports["features"].as_array().unwrap();
        assert_eq!(
            features
                .first()
                .map(|f| f["properties"]["distance_m"].as_f64().unwrap()),
            distance,
            "{point}"
        );
        if distance.is_some() {
            assert_eq!(features[0]["properties"]["osm_id"], OSM_ID);
            assert_eq!(features[0]["properties"]["raison_decision"], "Porte OSM");
            assert_eq!(
                features[0]["geometry"]["coordinates"],
                serde_json::json!([-73.5, 45.5])
            );
        }
    }

    // Each one is cancelled alone, the decision deleted once nothing is left
    undo_address_action(&address()).await.unwrap();
    let decision = saved().await.unwrap();
    assert_eq!(
        (decision.action, decision.accepted_osm_id.as_deref()),
        (None, Some(OSM_ID))
    );
    unaccept_osm_address(&address()).await.unwrap();
    assert!(saved().await.is_none());

    cleanup(pool).await;
}

/// The accept_rqa decision is reported until the unit is near the RQA point
async fn accept_rqa_reports(pool: &Pool<Postgres>) {
    cleanup(pool).await;
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, geog) VALUES ($1, $2, ST_GeogFromText($3))",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .bind(WRONG_LOT_POINT)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, geog) \
         VALUES ($1, $2, ST_GeogFromText($3))",
        get_full_rqa_table()
    ))
    .bind(RQA_ID)
    .bind(MUNICIPALITY_CODE)
    .bind(OSM_POINT)
    .execute(pool)
    .await
    .unwrap();

    // The RQA id is required with accept_rqa only
    assert!(
        decide_address(&address(), AddressAction::AcceptRqa, None, None, None)
            .await
            .is_err()
    );
    decide_address(
        &address(),
        AddressAction::AcceptRqa,
        Some("Mauvais terrain"),
        None,
        Some(RQA_ID),
    )
    .await
    .unwrap();

    // (point of the unit, expected reported distance): reported until the unit is near the RQA point
    let cases = [(WRONG_LOT_POINT, Some(23.4)), (NEAR_POINT, None)];
    for (point, distance) in cases {
        move_unit(pool, point).await;
        let reports = get_pr_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
        let features = reports["features"].as_array().unwrap();
        assert_eq!(
            features
                .first()
                .map(|f| f["properties"]["distance_m"].as_f64().unwrap()),
            distance,
            "{point}"
        );
        if distance.is_some() {
            assert_eq!(features[0]["properties"]["rqa_id"], RQA_ID);
            assert_eq!(
                features[0]["geometry"]["coordinates"],
                serde_json::json!([-73.5, 45.5])
            );
        }
    }

    cleanup(pool).await;
}
