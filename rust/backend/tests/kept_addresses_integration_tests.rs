mod common;

// keep decision on a civic number of a property registry range and its report to the RQA. The test unit and
// decision are deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test kept_addresses_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, get_pr_address_decisions, undo_address_action,
    AddressAction, DecidedAddress, PrAddressKey,
};
use backend::db::property_registry::connection::get_full_property_registry_table;
use backend::db::rqa::reports::get_reports_geojson;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98755;
const ID_PROVINC: &str = "98755000000000000001";
const STREET: &str = "CHEMIN HEAD";
const CIVIC: i32 = 9;

/// The kept civic number of the test property registry unit
fn address() -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: CIVIC,
        odonyme: STREET.to_string(),
    })
}

/// Delete the test decision and unit
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&address()).await.unwrap();
    sqlx::query(&format!(
        "DELETE FROM {} WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_keep_reported() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, geog) VALUES ($1, $2, ST_GeogFromText('POINT(-61.5 47.5)'))",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .execute(&pool)
    .await
    .unwrap();

    // A kept address is reported, and stays kept when reported again
    for action in [AddressAction::Keep, AddressAction::Report] {
        decide_address(&address(), action, Some("Dans la DGEQ"), None, None)
            .await
            .unwrap();
        let decisions = get_pr_address_decisions(MUNICIPALITY_CODE).await.unwrap();
        let decision = &decisions[&(ID_PROVINC.to_string(), CIVIC, STREET.to_string())];
        assert_eq!(decision.action, Some(AddressAction::Keep), "{action:?}");
        assert!(decision.report, "{action:?}");
    }

    let reports = get_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
    let features = reports["features"].as_array().unwrap();
    assert_eq!(features.len(), 1);
    let properties = &features[0]["properties"];
    assert_eq!(properties["correction"], "adresse_manquante");
    assert_eq!(properties["numero_municipal"], CIVIC);
    assert_eq!(properties["odonyme_recompose_normal"], STREET);
    assert_eq!(properties["raison_decision"], "Dans la DGEQ");
    assert_eq!(
        features[0]["geometry"]["coordinates"],
        serde_json::json!([-61.5, 47.5])
    );

    // An address no longer kept is no longer reported: its action cancelled, or replaced by another one
    for replacing in [
        None,
        Some(AddressAction::Postpone),
        Some(AddressAction::Ignore),
    ] {
        for action in [AddressAction::Keep, AddressAction::Report] {
            decide_address(&address(), action, Some("Dans la DGEQ"), None, None)
                .await
                .unwrap();
        }
        match replacing {
            Some(action) => decide_address(&address(), action, None, None, None)
                .await
                .unwrap(),
            None => undo_address_action(&address()).await.unwrap(),
        }
        let decisions = get_pr_address_decisions(MUNICIPALITY_CODE).await.unwrap();
        let reported: Vec<_> = decisions
            .values()
            .map(|decision| (decision.report, decision.report_reason.as_deref()))
            .collect();
        // Only the postponed address still has a decision
        let expected = match replacing {
            Some(AddressAction::Postpone) => vec![(false, None)],
            _ => vec![],
        };
        assert_eq!(reported, expected, "{replacing:?}");
        let reports = get_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
        assert_eq!(
            reports["features"].as_array().unwrap().len(),
            0,
            "{replacing:?}"
        );
    }

    cleanup(&pool).await;
}
