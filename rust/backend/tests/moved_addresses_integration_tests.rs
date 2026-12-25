mod common;

// Point of a RQA address, or of the unit of a property registry address, moved by hand on its door. The test RQA
// address, property registry unit and decisions are deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test moved_addresses_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, move_pr_address, move_rqa_address, AddressAction,
    DecidedAddress, PrAddressKey,
};
use backend::db::combined::connection::{
    get_full_combined_address_decisions_table, get_full_combined_ignored_addresses_table,
};
use backend::db::combined::decision_versions::revalidate_sql;
use backend::db::property_registry::connection::get_full_property_registry_table;
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98758;
const RQA_ID: &str = "moved-rqa-address-test";

/// The test RQA address
fn address() -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_ID.to_string(),
    }
}

/// Delete the test decision and RQA address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&address()).await.unwrap();
    sqlx::query(&format!(
        "DELETE FROM {} WHERE identifiant_unique_adresse = $1",
        get_full_rqa_table()
    ))
    .bind(RQA_ID)
    .execute(pool)
    .await
    .unwrap();
}

/// Action, moved point (WKT) and whether the address is to validate again, of the test decision
async fn decision(pool: &Pool<Postgres>) -> (Option<String>, Option<String>, bool) {
    sqlx::query_as(&format!(
        "SELECT action::text, ST_AsText(moved_geog), {} FROM {} d WHERE source = 'rqa' AND source_id = $1",
        revalidate_sql("d"),
        get_full_combined_address_decisions_table()
    ))
    .bind(RQA_ID)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Whether the civic number of the test RQA address is ignored on its street
async fn is_ignored(pool: &Pool<Postgres>) -> bool {
    sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM {} WHERE municipality_code = $1 AND civic_number = 12)",
        get_full_combined_ignored_addresses_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_move_rqa_address() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;

    // Unknown address, then invalid points
    assert!(move_rqa_address(RQA_ID, (-61.5, 47.5), true).await.is_err());
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, date_modification, geog) \
         VALUES ($1, $2, 12, 'Chemin du Test', '2026-01-01', ST_GeogFromText('POINT(-61.5 47.5)'))",
        get_full_rqa_table()
    ))
    .bind(RQA_ID)
    .bind(MUNICIPALITY_CODE)
    .execute(&pool)
    .await
    .unwrap();
    for point in [(-181.0, 47.5), (-61.5, 91.0), (f64::NAN, 47.5)] {
        assert!(
            move_rqa_address(RQA_ID, point, true).await.is_err(),
            "{point:?}"
        );
    }

    decide_address(&address(), AddressAction::Ignore, None, None, None)
        .await
        .unwrap();
    assert!(is_ignored(&pool).await, "ignored before its move");

    // (description, moved point, accept, expected action and point, still ignored), in sequence: a move without
    // accepting keeps the action, and an accepted address is no longer ignored
    let cases = [
        (
            "moved without accepting",
            (-61.5001, 47.5001),
            false,
            None,
            true,
        ),
        (
            "moved and accepted",
            (-61.5002, 47.5002),
            true,
            Some("accept_without_pr"),
            false,
        ),
        (
            "moved again without accepting",
            (-61.5003, 47.5003),
            false,
            Some("accept_without_pr"),
            false,
        ),
    ];
    for (description, (lon, lat), accept, action, ignored) in cases {
        move_rqa_address(RQA_ID, (lon, lat), accept).await.unwrap();
        assert_eq!(is_ignored(&pool).await, ignored, "{description}");
        assert_eq!(
            decision(&pool).await,
            (
                action.map(String::from),
                Some(format!("POINT({lon} {lat})")),
                false
            ),
            "{description}"
        );
    }

    // The RQA changes the address: to validate again
    sqlx::query(&format!(
        "UPDATE {} SET date_modification = '2026-06-01' WHERE identifiant_unique_adresse = $1",
        get_full_rqa_table()
    ))
    .bind(RQA_ID)
    .execute(&pool)
    .await
    .unwrap();
    assert!(decision(&pool).await.2, "changed in the RQA");

    // The RQA changes the civic number, then the street name, of the address, each followed by a new decision,
    // which replaces the one saved with the previous civic number or street name.
    // (description, column changed with its value, moved or decided, expected action)
    let cases = [
        (
            "civic number changed, moved",
            "numero_municipal = 14",
            true,
            None,
        ),
        (
            "street name changed, postponed",
            "odonyme_recompose_normal = 'Chemin du Nouveau Test'",
            false,
            Some("postpone"),
        ),
    ];
    for (description, change, moved, action) in cases {
        sqlx::query(&format!(
            "UPDATE {} SET {change} WHERE identifiant_unique_adresse = $1",
            get_full_rqa_table()
        ))
        .bind(RQA_ID)
        .execute(&pool)
        .await
        .unwrap();
        if moved {
            move_rqa_address(RQA_ID, (-61.5004, 47.5004), false)
                .await
                .unwrap();
        } else {
            decide_address(&address(), AddressAction::Postpone, None, None, None)
                .await
                .unwrap();
        }
        let decision_count: i64 = sqlx::query_scalar(&format!(
            "SELECT count(*) FROM {} WHERE source = 'rqa' AND source_id = $1",
            get_full_combined_address_decisions_table()
        ))
        .bind(RQA_ID)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(decision_count, 1, "{description}");
        assert_eq!(
            decision(&pool).await.0,
            action.map(String::from),
            "{description}"
        );
    }

    cleanup(&pool).await;
}

const ID_PROVINC: &str = "98758000000000000001";

/// The test property registry address
fn pr_address() -> PrAddressKey {
    PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: 12,
        odonyme: "CHEMIN DU TEST".to_string(),
    }
}

/// Delete the test decision and property registry unit
async fn cleanup_pr(pool: &Pool<Postgres>) {
    delete_address_decision(&DecidedAddress::Pr(pr_address()))
        .await
        .unwrap();
    sqlx::query(&format!(
        "DELETE FROM {} WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .execute(pool)
    .await
    .unwrap();
}

/// Point (WKT) of the test unit, whether it is flagged as moved on its entrance, and its point moved in the
/// decisions table (WKT)
async fn unit(pool: &Pool<Postgres>) -> (String, Option<bool>, Option<String>) {
    sqlx::query_as(&format!(
        "SELECT ST_AsText(p.geog), p.geog_changed_entrance_aligned, (SELECT ST_AsText(d.moved_geog) FROM {} d \
         WHERE d.source = 'pr' AND d.source_id = p.id_provinc) FROM {} p WHERE p.id_provinc = $1",
        get_full_combined_address_decisions_table(),
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_move_pr_address() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup_pr(&pool).await;

    // Unknown unit, in the reference property registry and in a copy
    for reference in [true, false] {
        assert!(
            move_pr_address(&pr_address(), &[], (-61.5, 47.5), reference)
                .await
                .is_err(),
            "reference: {reference}"
        );
    }
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, geog) VALUES ($1, $2, ST_GeogFromText('POINT(-61.5 47.5)'))",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .execute(&pool)
    .await
    .unwrap();
    // The property registry flags a unit when its point is inserted or changed (a trigger): not flagged at first
    sqlx::query(&format!(
        "UPDATE {} SET geog_changed_entrance_aligned = false WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .execute(&pool)
    .await
    .unwrap();
    assert!(move_pr_address(&pr_address(), &[], (-61.5, 91.0), true)
        .await
        .is_err());

    // A copy of the property registry: the unit is not changed, its moved point is saved apart
    move_pr_address(&pr_address(), &[], (-61.5001, 47.5001), false)
        .await
        .unwrap();
    assert_eq!(
        unit(&pool).await,
        (
            "POINT(-61.5 47.5)".to_string(),
            Some(false),
            Some("POINT(-61.5001 47.5001)".to_string())
        )
    );

    // The reference property registry: the point of the unit is corrected
    delete_address_decision(&DecidedAddress::Pr(pr_address()))
        .await
        .unwrap();
    move_pr_address(&pr_address(), &[], (-61.5002, 47.5002), true)
        .await
        .unwrap();
    assert_eq!(
        unit(&pool).await,
        ("POINT(-61.5002 47.5002)".to_string(), Some(true), None)
    );

    cleanup_pr(&pool).await;
}

/// Two units of a building, with the same address
const BUILDING_ID: &str = "98758000000000000003";
const BUILDING_UNIT: &str = "98758000000000000004";

/// Points (WKT) of the units of the test municipality, and their points moved in the decisions table (WKT), by id
async fn unit_points(pool: &Pool<Postgres>) -> Vec<(String, Option<String>)> {
    sqlx::query_as(&format!(
        "SELECT ST_AsText(p.geog), (SELECT ST_AsText(d.moved_geog) FROM {} d \
         WHERE d.source = 'pr' AND d.source_id = p.id_provinc) FROM {} p WHERE p.id_provinc IN ($1, $2) \
         ORDER BY p.id_provinc",
        get_full_combined_address_decisions_table(),
        get_full_property_registry_table()
    ))
    .bind(BUILDING_ID)
    .bind(BUILDING_UNIT)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Delete the units of the test building and their decisions
async fn cleanup_building(pool: &Pool<Postgres>) {
    for (table, column) in [
        (get_full_combined_address_decisions_table(), "source_id"),
        (get_full_property_registry_table(), "id_provinc"),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} IN ($1, $2)"))
            .bind(BUILDING_ID)
            .bind(BUILDING_UNIT)
            .execute(pool)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn test_move_pr_address_with_the_units_of_its_building() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup_building(&pool).await;
    let address = PrAddressKey {
        id_provinc: BUILDING_ID.to_string(),
        numero: 12,
        odonyme: "CHEMIN DU TEST".to_string(),
    };
    let units = [BUILDING_UNIT.to_string()];
    let insert = async |id: &str| {
        sqlx::query(&format!(
            "INSERT INTO {} (id_provinc, code_int, geog) \
             VALUES ($1, $2, ST_GeogFromText('POINT(-61.5 47.5)'))",
            get_full_property_registry_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .execute(&pool)
        .await
        .unwrap();
    };
    let at = |point: &str, moved: Option<&str>| {
        let unit = (point.to_string(), moved.map(String::from));
        vec![unit.clone(), unit]
    };

    // One of the units is unknown: none is moved
    insert(BUILDING_ID).await;
    for reference in [true, false] {
        assert!(
            move_pr_address(&address, &units, (-61.5001, 47.5001), reference)
                .await
                .is_err(),
            "reference: {reference}"
        );
        assert_eq!(
            unit_points(&pool).await,
            vec![("POINT(-61.5 47.5)".to_string(), None)],
            "reference: {reference}"
        );
    }

    insert(BUILDING_UNIT).await;
    move_pr_address(&address, &units, (-61.5001, 47.5001), false)
        .await
        .unwrap();
    assert_eq!(
        unit_points(&pool).await,
        at("POINT(-61.5 47.5)", Some("POINT(-61.5001 47.5001)")),
        "copy of the property registry"
    );

    move_pr_address(&address, &units, (-61.5002, 47.5002), true)
        .await
        .unwrap();
    assert_eq!(
        unit_points(&pool).await,
        at("POINT(-61.5002 47.5002)", Some("POINT(-61.5001 47.5001)")),
        "reference property registry"
    );

    cleanup_building(&pool).await;
}
