mod common;

// Property registry unit with an address on each of its streets (8 on one, 355 on the other one), its single point
// being on the door of 8: 8 and 355 are each one on the point of its OSM address. Once the point of the unit is away
// from both, their OSM addresses are to correct, both addresses being on the point of the unit. They are of a unit on
// several streets (`plusieurs_rues`), as 8A, which only the RQA has, until it is moved by hand on its own point. The
// test combined streets, RQA addresses, OSM addresses, property registry unit and addresses are deleted before and
// after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_unit_on_several_streets_integration_tests

use backend::db::combined::address_decisions::{
    delete_address_decision, move_rqa_address, DecidedAddress,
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

const MUNICIPALITY_CODE: i32 = 98796;
const ID_PROVINC: &str = "98796000000000000001";
/// Matricule of the RQA addresses of the unit: the end of its `id_provinc`
const MATRICULE: &str = "796000000000000001";
/// Point of the unit, 2 m from the OSM address of 8 and 33 m from the one of 355
const UNIT_POINT: (f64, f64) = (-61.5, 47.5);
/// Point more than 5 m from both OSM addresses
const POINT_AWAY: (f64, f64) = (-61.5, 47.49985);

/// RQA id of 8A
const RQA_8A: &str = "pr-several-streets-test-8a";
/// Point of 8A moved by hand
const POINT_8A: (f64, f64) = (-61.4999, 47.5);

/// Address of the unit on one of its streets
struct UnitAddress {
    civic: i32,
    street: &'static str,
    /// Street name in the property registry
    pr_street: &'static str,
    rqa_id: &'static str,
    osm_element_id: i64,
    osm_point: (f64, f64),
}

const ADDRESSES: [UnitAddress; 2] = [
    UnitAddress {
        civic: 8,
        street: "Allée du Test",
        pr_street: "TEST",
        rqa_id: "pr-several-streets-test-8",
        osm_element_id: 987960001,
        osm_point: (-61.5, 47.50002),
    },
    UnitAddress {
        civic: 355,
        street: "Allée du Coin",
        pr_street: "COIN",
        rqa_id: "pr-several-streets-test-355",
        osm_element_id: 987960002,
        osm_point: (-61.5, 47.5003),
    },
];

/// Delete the test combined streets, RQA addresses, OSM addresses, moved point, property registry unit and addresses
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_8A.to_string(),
    })
    .await
    .unwrap();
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

/// Insert the unit, on `UNIT_POINT`
async fn insert_unit(pool: &Pool<Postgres>) {
    // The use code of the unit is one of a used unit (see `pr_used_units`), kept in the lookup table
    sqlx::query(&format!(
        "INSERT INTO \"{}\".\"{}_code_utilisation\" (code) VALUES (1000) ON CONFLICT DO NOTHING",
        shared::config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry_2026"),
        shared::config::get_env_value(
            "DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX",
            "property_registry_lookups"
        ),
    ))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, code_utilisation, geog) \
         VALUES ($1, $2, 1000, ST_Point($3, $4, 4326)::geography)",
        get_full_property_registry_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .bind(UNIT_POINT.0)
    .bind(UNIT_POINT.1)
    .execute(pool)
    .await
    .unwrap();
}

/// Insert a RQA address of the unit, on its point
async fn insert_rqa_address(
    pool: &Pool<Postgres>,
    id: &str,
    civic: i32,
    suffix: Option<&str>,
    street: &str,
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
    .bind(street)
    .bind(MATRICULE)
    .bind(UNIT_POINT.0)
    .bind(UNIT_POINT.1)
    .execute(pool)
    .await
    .unwrap();
}

/// Insert an address of the unit, with its combined street, its RQA address on the point of the unit and its OSM
/// address
async fn insert_address(pool: &Pool<Postgres>, address: &UnitAddress) {
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, is_complete) \
         VALUES ($1, $2, $3, $3, true)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(
        parse_street(address.street, MUNICIPALITY_CODE)
            .unwrap()
            .normalized,
    )
    .bind(address.street)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
         VALUES ($1, $2, $3, $4)",
        get_full_pr_addresses_table()
    ))
    .bind(ID_PROVINC)
    .bind(MUNICIPALITY_CODE)
    .bind(address.civic)
    .bind(address.pr_street)
    .execute(pool)
    .await
    .unwrap();
    insert_rqa_address(pool, address.rqa_id, address.civic, None, address.street).await;
    sqlx::query(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, city, municipality_code, geog) \
         VALUES ($1, 'node', $2, $3, $4, 'Autre', $5, ST_Point($6, $7, 4326)::geography)",
        get_full_osm_addresses_table()
    ))
    .bind(format!("node/{}", address.osm_element_id))
    .bind(address.osm_element_id)
    .bind(address.civic.to_string())
    .bind(address.street)
    .bind(MUNICIPALITY_CODE)
    .bind(address.osm_point.0)
    .bind(address.osm_point.1)
    .execute(pool)
    .await
    .unwrap();
}

/// Label, OSM status, point, and whether they can be moved, are of a unit on several streets and are not on the point
/// of a unit, of the combined addresses of the municipality, sorted by label
async fn features() -> Vec<Value> {
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let mut features: Vec<Value> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| {
            let properties = &feature["properties"];
            json!({
                "combinee": properties["combinee"],
                "etiquette": properties["etiquette"],
                "osm": properties["osm"],
                "deplacable": properties["deplacable"],
                "plusieurs_rues": properties["plusieurs_rues"],
                "point_hors_role": properties["point_hors_role"],
                "point": feature["geometry"]["coordinates"],
            })
        })
        .collect();
    features.sort_by_key(|feature| feature["etiquette"].as_str().map(String::from));
    features
}

/// Expected combined address, on the point of its unit on several streets or on its OSM address
fn feature(label: &str, osm: &str, movable: bool, point: (f64, f64)) -> Value {
    json!({
        "combinee": true,
        "etiquette": label,
        "osm": osm,
        "deplacable": movable,
        "plusieurs_rues": true,
        "point_hors_role": false,
        "point": [point.0, point.1],
    })
}

#[tokio::test]
async fn test_pr_unit_on_several_streets() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    insert_unit(&pool).await;
    for address in &ADDRESSES {
        insert_address(&pool, address).await;
    }
    insert_rqa_address(&pool, RQA_8A, 8, Some("A"), ADDRESSES[0].street).await;
    refresh_street_names(&pool).await;

    // To complete: the OSM addresses have another city than the one of the municipality
    assert_eq!(
        features().await,
        vec![
            feature("355", "a_completer", false, ADDRESSES[1].osm_point),
            feature("8", "a_completer", false, ADDRESSES[0].osm_point),
            feature("8A", "absente", true, UNIT_POINT),
        ],
        "8 on the point of the unit"
    );

    sqlx::query(&format!(
        "UPDATE {} SET geog = ST_Point($1, $2, 4326)::geography WHERE id_provinc = $3",
        get_full_property_registry_table()
    ))
    .bind(POINT_AWAY.0)
    .bind(POINT_AWAY.1)
    .bind(ID_PROVINC)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        features().await,
        vec![
            feature("355", "a_corriger", true, POINT_AWAY),
            feature("8", "a_corriger", true, POINT_AWAY),
            feature("8A", "absente", true, POINT_AWAY),
        ],
        "none of the addresses on the point of the unit"
    );

    move_rqa_address(RQA_8A, POINT_8A, false).await.unwrap();
    let mut on_own_point = feature("8A", "absente", true, POINT_8A);
    on_own_point["plusieurs_rues"] = json!(false);
    on_own_point["point_hors_role"] = json!(true);
    assert_eq!(
        features().await[2],
        on_own_point,
        "8A moved by hand on its own point"
    );

    cleanup(&pool).await;
}
