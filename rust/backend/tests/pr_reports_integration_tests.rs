mod common;

// accept_osm decision on a property registry address and the reports of the corrected property registry of the
// Chaire Mobilité. The test unit, OSM address and decision are deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_reports_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, AddressAction, DecidedAddress, PrAddressKey,
};
use backend::db::combined::pr_reports::get_pr_reports_geojson;
use backend::db::get_shared_pool;
use backend::db::openstreetmap::connection::get_full_addresses_table;
use backend::db::property_registry::connection::get_full_property_registry_table;

const MUNICIPALITY_CODE: i32 = 98756;
const ID_PROVINC: &str = "98756000000000000001";
const OSM_ID: &str = "node/990000000021";
/// OSM point of the address, and points of the property registry unit 8 m and 0.5 m from it
const OSM_POINT: &str = "POINT(-73.5 45.5)";
const FAR_POINT: &str = "POINT(-73.5001 45.5)";
const NEAR_POINT: &str = "POINT(-73.500006 45.5)";

/// The test property registry address
fn address() -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: 50,
        odonyme: "CHEMIN PRINCIPAL".to_string(),
    })
}

/// Delete the test decision, unit and OSM address
async fn cleanup() {
    let pool = get_shared_pool(None).await;
    delete_address_decision(&address()).await.unwrap();
    for (table, column, id) in [
        (get_full_property_registry_table(), "id_provinc", ID_PROVINC),
        (get_full_addresses_table(), "osm_id", OSM_ID),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
}

/// Move the test property registry unit to a WKT point
async fn move_unit(point: &str) {
    sqlx::query(&format!(
        "UPDATE {} SET geog = ST_GeogFromText($2) WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(point)
    .execute(&get_shared_pool(None).await)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_accept_osm_reports() {
    skip_if_no_integration_tests!();
    cleanup().await;
    let pool = get_shared_pool(None).await;
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, geog) VALUES ($1, $2, ST_GeogFromText($3))",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .bind(FAR_POINT)
    .execute(&pool)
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
    .execute(&pool)
    .await
    .unwrap();

    // The OSM id is required with accept_osm only
    for (action, osm_id) in [
        (AddressAction::AcceptOsm, None),
        (AddressAction::Ignore, Some(OSM_ID)),
    ] {
        assert!(
            decide_address(&address(), action, None, osm_id)
                .await
                .is_err(),
            "{action:?} {osm_id:?}"
        );
    }
    decide_address(
        &address(),
        AddressAction::AcceptOsm,
        Some("Porte OSM"),
        Some(OSM_ID),
    )
    .await
    .unwrap();

    // (point of the unit, expected reported distance): reported until the unit is on the OSM point
    let cases = [(FAR_POINT, Some(7.8)), (NEAR_POINT, None)];
    for (point, distance) in cases {
        move_unit(point).await;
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

    cleanup().await;
}
