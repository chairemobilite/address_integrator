mod common;

// force_osm decision on a property registry address: its OSM address accepted as it is, with its version and its own
// reason, kept with the other action of the address. The test unit, OSM address and decision are deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test forced_osm_addresses_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, get_pr_address_decisions, undo_address_action,
    unforce_osm_address, AddressAction, DecidedAddress, PrAddressKey, SavedDecision,
};
use backend::db::openstreetmap::address_tags::{save_added_address_tags, save_address_tags};
use backend::db::openstreetmap::connection::get_full_addresses_table;
use backend::db::openstreetmap::osm_changeset::{Element, Node};
use backend::db::property_registry::connection::get_full_property_registry_table;
use sqlx::{Pool, Postgres};
use std::collections::BTreeMap;

const MUNICIPALITY_CODE: i32 = 98756;
const ID_PROVINC: &str = "98756000000000000002";
const OSM_ID: &str = "node/990000000022";
const POINT: &str = "POINT(-73.5 45.5)";

/// The test property registry address
fn key() -> PrAddressKey {
    PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: 10,
        odonyme: "ALLEE CUMMINGS".to_string(),
    }
}

/// Delete the test decision, unit and OSM address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&DecidedAddress::Pr(key()))
        .await
        .unwrap();
    for (table, column, id) in [
        (get_full_property_registry_table(), "id_provinc", ID_PROVINC),
        (get_full_addresses_table(), "osm_id", OSM_ID),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Save a decision on the test address, with the OSM id when given
async fn decide(action: AddressAction, osm_id: Option<&str>) -> anyhow::Result<()> {
    decide_address(&DecidedAddress::Pr(key()), action, None, osm_id, None).await
}

/// The saved decision on the test address
async fn saved() -> Option<SavedDecision> {
    let address = key();
    get_pr_address_decisions(MUNICIPALITY_CODE)
        .await
        .unwrap()
        .remove(&(address.id_provinc, address.numero, address.odonyme))
}

#[tokio::test]
async fn test_forced_osm_address() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, geog) VALUES ($1, $2, ST_GeogFromText($3))",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .bind(POINT)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, housenumber, city, geog) \
         VALUES ($1, 'node', 990000000022, $2, '10', 'Fatima', ST_GeogFromText($3))",
        get_full_addresses_table()
    ))
    .bind(OSM_ID)
    .bind(MUNICIPALITY_CODE)
    .bind(POINT)
    .execute(&pool)
    .await
    .unwrap();

    // The id of an OSM address in the database is required
    for osm_id in [None, Some("node/990000000023")] {
        assert!(
            decide(AddressAction::ForceOsm, osm_id).await.is_err(),
            "{osm_id:?}"
        );
    }
    assert!(saved().await.is_none());

    // Kept with the other action of the address
    decide(AddressAction::Keep, None).await.unwrap();
    decide(AddressAction::ForceOsm, Some(OSM_ID)).await.unwrap();
    let decision = saved().await.unwrap();
    assert_eq!(decision.action, Some(AddressAction::Keep));
    let forced = decision.forced_osm.unwrap();
    assert_eq!(forced.osm_id, OSM_ID);

    // The saved version is the one of the OSM address when accepted: another one once the OSM address changes
    sqlx::query(&format!(
        "UPDATE {} SET city = 'Cap-aux-Meules' WHERE osm_id = $1",
        get_full_addresses_table()
    ))
    .bind(OSM_ID)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(saved().await.unwrap().forced_osm, Some(forced.clone()));
    decide(AddressAction::ForceOsm, Some(OSM_ID)).await.unwrap();
    let forced_again = saved().await.unwrap().forced_osm.unwrap();
    assert_eq!(forced_again.osm_id, OSM_ID);
    assert_ne!(forced_again.version, forced.version);

    // Still accepted as it is, with its new version, once its missing tags are added from the address validation
    let with_tags = |postcode: &str| {
        Element::Node(Node {
            id: 990000000022,
            version: 1,
            lat: 45.5,
            lon: -73.5,
            tags: BTreeMap::from([
                ("addr:city".to_string(), "Cap-aux-Meules".to_string()),
                ("addr:postcode".to_string(), postcode.to_string()),
            ]),
        })
    };
    save_added_address_tags(&[with_tags("G4T 1A1")])
        .await
        .unwrap();
    let completed = saved().await.unwrap().forced_osm.unwrap();
    assert_ne!(completed.version, forced_again.version);
    decide(AddressAction::ForceOsm, Some(OSM_ID)).await.unwrap();
    assert_eq!(saved().await.unwrap().forced_osm, Some(completed.clone()));

    // Changed in OSM since it was accepted: no longer accepted, whatever the tags added
    save_address_tags(&[with_tags("G4T 1A2")]).await.unwrap();
    save_added_address_tags(&[with_tags("G4T 1A3")])
        .await
        .unwrap();
    assert_eq!(saved().await.unwrap().forced_osm, Some(completed));

    // No longer accepted as it is: the other action is kept
    unforce_osm_address(&DecidedAddress::Pr(key()))
        .await
        .unwrap();
    let decision = saved().await.unwrap();
    assert_eq!(decision.action, Some(AddressAction::Keep));
    assert_eq!(decision.forced_osm, None);

    // Alone, the decision is deleted
    delete_address_decision(&DecidedAddress::Pr(key()))
        .await
        .unwrap();
    decide(AddressAction::ForceOsm, Some(OSM_ID)).await.unwrap();
    assert_eq!(saved().await.unwrap().action, None);
    unforce_osm_address(&DecidedAddress::Pr(key()))
        .await
        .unwrap();
    assert!(saved().await.is_none());

    // The reason of an action is replaced with it, kept when the action is saved again without one, and removed
    // with it; the one of the OSM address accepted as it is is its own
    let cases = [
        // (description, action (none: the action is cancelled), reason, expected reason, expected reason of
        // the OSM address accepted as it is)
        (
            "postponed with a reason",
            Some(AddressAction::Postpone),
            Some("chantier"),
            Some("chantier"),
            None,
        ),
        (
            "OSM address accepted with a reason",
            Some(AddressAction::ForceOsm),
            Some("ville vérifiée"),
            Some("chantier"),
            Some("ville vérifiée"),
        ),
        (
            "postponed again without reason",
            Some(AddressAction::Postpone),
            None,
            Some("chantier"),
            Some("ville vérifiée"),
        ),
        (
            "kept without reason",
            Some(AddressAction::Keep),
            None,
            None,
            Some("ville vérifiée"),
        ),
        (
            "kept with a reason",
            Some(AddressAction::Keep),
            Some("visitée"),
            Some("visitée"),
            Some("ville vérifiée"),
        ),
        ("action cancelled", None, None, None, Some("ville vérifiée")),
    ];
    for (description, action, reason, expected_reason, expected_forced_reason) in cases {
        match action {
            Some(action) => {
                let osm_id = (action == AddressAction::ForceOsm).then_some(OSM_ID);
                decide_address(&DecidedAddress::Pr(key()), action, reason, osm_id, None)
                    .await
                    .unwrap()
            }
            None => undo_address_action(&DecidedAddress::Pr(key()))
                .await
                .unwrap(),
        }
        let decision = saved().await.unwrap();
        assert_eq!(
            (
                decision.reason.as_deref(),
                decision.forced_osm_reason.as_deref()
            ),
            (expected_reason, expected_forced_reason),
            "{description}"
        );
    }
    // No longer accepted as it is: its reason is removed with it
    decide(AddressAction::Postpone, None).await.unwrap();
    unforce_osm_address(&DecidedAddress::Pr(key()))
        .await
        .unwrap();
    assert_eq!(saved().await.unwrap().forced_osm_reason, None);

    cleanup(&pool).await;
}
