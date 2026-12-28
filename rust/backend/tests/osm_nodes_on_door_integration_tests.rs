mod common;

// Nodes adding addresses to OSM, checked before they are sent: only those on the point of a property registry unit
// placed on its door. 7 and 7A are on the point of a unit on its door, 9 on the one of a unit which is not, 11 is a RQA
// address without property registry address, moved by hand. 7A is then moved by hand on its own point, and the point of
// the unit of 9 placed on its door. The test decisions, combined street, RQA addresses, property registry units and
// addresses are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_nodes_on_door_integration_tests

use backend::db::combined::address_decisions::{
    delete_address_decision, move_rqa_address, DecidedAddress,
};
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::openstreetmap::address_nodes::AddressNode;
use backend::db::openstreetmap::nodes_on_door::separate_nodes_on_door;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};
use std::collections::BTreeMap;

const MUNICIPALITY_CODE: i32 = 98797;
const STREET: &str = "Allée du Test";
/// Street name in the property registry
const PR_STREET: &str = "TEST";

/// Property registry unit with the address of a civic number
struct Unit {
    id_provinc: &'static str,
    /// Matricule of its RQA addresses: the end of its `id_provinc`
    matricule: &'static str,
    civic: i32,
    point: (f64, f64),
}

const UNIT_7: Unit = Unit {
    id_provinc: "98797000000000000001",
    matricule: "797000000000000001",
    civic: 7,
    point: (-61.5, 47.5),
};
const UNIT_9: Unit = Unit {
    id_provinc: "98797000000000000002",
    matricule: "797000000000000002",
    civic: 9,
    point: (-61.4995, 47.5),
};

/// RQA ids of 7A and 11
const RQA_7A: &str = "osm-nodes-on-door-test-7a";
const RQA_11: &str = "osm-nodes-on-door-test-11";
const POINT_11: (f64, f64) = (-61.499, 47.5);
/// Point of 7A moved by hand, 2 m from the one of the unit
const POINT_7A: (f64, f64) = (-61.5, 47.50002);

/// Delete the test decisions, combined street, RQA addresses, property registry units and addresses
async fn cleanup(pool: &Pool<Postgres>) {
    for id in [RQA_7A, RQA_11] {
        delete_address_decision(&DecidedAddress::Rqa {
            identifiant_unique_adresse: id.to_string(),
        })
        .await
        .unwrap();
    }
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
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
        sqlx::query(&format!("DELETE FROM {table} WHERE id_provinc IN ($1, $2)"))
            .bind(UNIT_7.id_provinc)
            .bind(UNIT_9.id_provinc)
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

/// Insert a RQA address, of the unit with this matricule if any
async fn insert_rqa_address(
    pool: &Pool<Postgres>,
    id: &str,
    (civic, suffix): (i32, Option<&str>),
    matricule: Option<&str>,
    (lon, lat): (f64, f64),
) {
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         numero_municipal_suffixe, odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
         VALUES ($1, $2, $3, $4, $5, 'RESI', $6, ST_Point($7, $8, 4326)::geography)",
        get_full_rqa_table()
    ))
    .bind(id)
    .bind(MUNICIPALITY_CODE)
    .bind(civic)
    .bind(suffix)
    .bind(STREET)
    .bind(matricule)
    .bind(lon)
    .bind(lat)
    .execute(pool)
    .await
    .unwrap();
}

/// Insert a unit with its address, and its RQA address on its point
async fn insert_unit(pool: &Pool<Postgres>, unit: &Unit) {
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) \
         VALUES ($1, $2, 1000, ST_Point($3, $4, 4326)::geography)",
        get_full_property_registry_table()
    ))
    .bind(unit.id_provinc)
    .bind(MUNICIPALITY_CODE)
    .bind(unit.point.0)
    .bind(unit.point.1)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
         VALUES ($1, $2, $3, $4)",
        get_full_pr_addresses_table()
    ))
    .bind(unit.id_provinc)
    .bind(MUNICIPALITY_CODE)
    .bind(unit.civic)
    .bind(PR_STREET)
    .execute(pool)
    .await
    .unwrap();
    let rqa_id = format!("osm-nodes-on-door-test-{}", unit.civic);
    let address = (unit.civic, None);
    insert_rqa_address(pool, &rqa_id, address, Some(unit.matricule), unit.point).await;
}

/// Set whether the point of a unit is on its door
async fn set_entrance_aligned(pool: &Pool<Postgres>, unit: &Unit, entrance_aligned: Option<bool>) {
    sqlx::query(&format!(
        "UPDATE {} SET geog_changed_entrance_aligned = $2 WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(unit.id_provinc)
    .bind(entrance_aligned)
    .execute(pool)
    .await
    .unwrap();
}

/// Housenumbers of the test nodes which are on their doors
async fn housenumbers_on_door() -> Vec<String> {
    let node = |housenumber: &str, (lon, lat): (f64, f64)| AddressNode {
        lon,
        lat,
        tags: BTreeMap::from([
            ("addr:housenumber".to_string(), housenumber.to_string()),
            ("addr:street".to_string(), STREET.to_string()),
        ]),
    };
    let nodes = vec![
        node("7", UNIT_7.point),
        node("7;7A", UNIT_7.point),
        node("9", UNIT_9.point),
        node("11", POINT_11),
    ];
    let count = nodes.len();
    let (on_door, others) = separate_nodes_on_door(nodes).await.unwrap();
    assert_eq!(on_door.len() + others.len(), count, "no node lost");
    on_door
        .iter()
        .map(|node| node.tags["addr:housenumber"].clone())
        .collect()
}

#[tokio::test]
async fn test_separate_nodes_on_door() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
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
    for unit in [&UNIT_7, &UNIT_9] {
        insert_unit(&pool, unit).await;
    }
    let suffix = (UNIT_7.civic, Some("A"));
    insert_rqa_address(&pool, RQA_7A, suffix, Some(UNIT_7.matricule), UNIT_7.point).await;
    insert_rqa_address(&pool, RQA_11, (11, None), None, POINT_11).await;
    refresh_street_names(&pool).await;
    // Inserting a point flags its unit as on its door (a trigger): the one of 9 is not
    set_entrance_aligned(&pool, &UNIT_9, None).await;
    // Moved by hand on its door, 11 is accepted without property registry address
    move_rqa_address(RQA_11, POINT_11, true).await.unwrap();

    assert_eq!(housenumbers_on_door().await, ["7", "7;7A"]);

    move_rqa_address(RQA_7A, POINT_7A, false).await.unwrap();
    assert_eq!(housenumbers_on_door().await, ["7"], "7A on its own point");

    set_entrance_aligned(&pool, &UNIT_9, Some(true)).await;
    assert_eq!(
        housenumbers_on_door().await,
        ["7", "9"],
        "unit of 9 placed on its door"
    );

    cleanup(&pool).await;
}
