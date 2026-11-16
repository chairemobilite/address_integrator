mod common;

// Property registry address with a range of civic suffixes of one letter (7-A - 7-B), whose unit has the RQA
// addresses 7, 7A and 7B: 7A and 7B are combined addresses of the unit with their suffix, and 7, which the property
// registry does not have, is combined at its RQA point without a decision. Each one is on the point of its OSM
// address, 7 and 7A being on the same OSM node (`7;7A`), which can be accepted as it is for 7A. The test combined
// street, RQA addresses, OSM addresses, decision, property registry unit and address are deleted before and
// after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_suffix_addresses_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, AddressAction, DecidedAddress, PrAddressKey,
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

const MUNICIPALITY_CODE: i32 = 98762;
const STREET: &str = "Allée du Test";
const ID_PROVINC: &str = "98762000000000000001";
/// Matricule of the RQA addresses of the unit: the end of its `id_provinc`
const MATRICULE: &str = "762000000000000001";
/// RQA ids of 7, 7A and 7B
const RQA_7: &str = "pr-suffix-test-7";
const RQA_7A: &str = "pr-suffix-test-7a";
const RQA_7B: &str = "pr-suffix-test-7b";
/// OSM node of 7 and 7A (`addr:housenumber=7;7A`, one row per address), 20 m from the point of the unit, with
/// another city than the one of the municipality
const OSM_ID: &str = "node/987620001";
const OSM_POINT: (f64, f64) = (-61.5, 47.50018);

/// The test property registry address, of 7A and 7B
fn pr_address() -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: 7,
        odonyme: "TEST".to_string(),
    })
}

/// Delete the test decision, combined street, RQA addresses, OSM addresses, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&pr_address()).await.unwrap();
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

/// Label, civic suffix, source, OSM status and point of the combined addresses of the municipality, sorted by label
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
                "suffixe": properties["suffixe"],
                "id_provinc": properties["id_provinc"],
                "identifiant_unique_adresse": properties["identifiant_unique_adresse"],
                "osm": properties["osm"],
                "point": feature["geometry"]["coordinates"],
            })
        })
        .collect();
    features.sort_by_key(|feature| feature["etiquette"].as_str().map(String::from));
    features
}

/// Expected combined address: of the property registry unit, or of the RQA address with `rqa_id`
fn feature(
    label: &str,
    suffix: Option<&str>,
    rqa_id: Option<&str>,
    osm: &str,
    point: &Value,
) -> Value {
    json!({
        "combinee": true,
        "etiquette": label,
        "suffixe": suffix,
        "id_provinc": rqa_id.is_none().then_some(ID_PROVINC),
        "identifiant_unique_adresse": rqa_id,
        "osm": osm,
        "point": point,
    })
}

#[tokio::test]
async fn test_pr_suffix_addresses() {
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_GeogFromText('POINT(-61.5 47.5)'))",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_civic_letter_start, \
             address_civic_number_end, address_civic_letter_end, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, 'A', 7, 'B', 'TEST')",
            get_full_pr_addresses_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;
    for (id, suffix) in [(RQA_7, None), (RQA_7A, Some("A")), (RQA_7B, Some("B"))] {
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

    for housenumber in ["7", "7A"] {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, city, municipality_code, geog) \
             VALUES ($1, 'node', 987620001, $2, $3, 'Autre', $4, ST_Point($5, $6, 4326)::geography)",
            get_full_osm_addresses_table()
        ))
        .bind(OSM_ID)
        .bind(housenumber)
        .bind(STREET)
        .bind(MUNICIPALITY_CODE)
        .bind(OSM_POINT.0)
        .bind(OSM_POINT.1)
        .execute(&pool)
        .await
        .unwrap();
    }

    let on_osm_node = json!([OSM_POINT.0, OSM_POINT.1]);
    let on_unit = json!([-61.5, 47.5]);
    assert_eq!(
        features().await,
        vec![
            feature("7", None, Some(RQA_7), "a_completer", &on_osm_node),
            feature("7A", Some("A"), None, "a_completer", &on_osm_node),
            feature("7B", Some("B"), None, "absente", &on_unit),
        ]
    );

    // The OSM node of 7A accepted as it is, whatever its city: its version is the one of the node, not of the row of
    // one of its addresses
    decide_address(
        &pr_address(),
        AddressAction::ForceOsm,
        None,
        Some(OSM_ID),
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        features().await[1]["osm"],
        "presente",
        "7A accepted as it is"
    );

    cleanup(&pool).await;
}
