mod common;

// Property registry address missing in the RQA on its street, the RQA having an address with its civic number
// nearby on another street name: this RQA address is proposed, and once accepted by hand the address is combined
// on the RQA street name, until the decision is cancelled; the RQA address accepted without property registry
// address too is not an address of its own. The test decisions, combined street, RQA address,
// property registry unit and address are deleted before and after, the property registry street names being
// refreshed. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_other_street_name_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, AddressAction, DecidedAddress, PrAddressKey,
};
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98772;
/// RQA street name
const STREET: &str = "Allée du Test";
const CIVIC: i32 = 7;
const ID_PROVINC: &str = "98772000000000000001";
const RQA_ID: &str = "pr-other-street-name-test";

/// The test RQA address
fn rqa_address() -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_ID.to_string(),
    }
}

/// Delete the test decision on the RQA address, combined street, RQA address, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    delete_address_decision(&rqa_address()).await.unwrap();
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

/// Properties of the address of the test unit in the address validation, and the number of addresses of the
/// municipality: the RQA address is an address of its own until it is the one of the unit
async fn address_properties() -> (Value, usize) {
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let features = geojson["features"].as_array().unwrap();
    let of_unit: Vec<&Value> = features
        .iter()
        .filter(|feature| feature["properties"]["id_provinc"] == ID_PROVINC)
        .collect();
    assert_eq!(of_unit.len(), 1, "one address of the unit");
    (of_unit[0]["properties"].clone(), features.len())
}

/// Whether combined, why not, its street name and the RQA address proposed for an address of the address validation
fn status(properties: &Value) -> Value {
    json!({
        "combinee": properties["combinee"],
        "raison": properties["raison"],
        "odonyme": properties["odonyme"],
        "rqa_candidat": properties["rqa_candidat"],
        "rue_rqa_candidate": properties["rue_rqa_candidate"],
    })
}

#[tokio::test]
async fn test_pr_address_on_another_street_name() {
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
    // The use code of the unit is one of a used unit (see `pr_used_units`), kept in the lookup table; the RQA
    // address, without matricule, is 8 m east of the point of the unit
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, {CIVIC}, 'ESSAI')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, geog) \
             VALUES ('{RQA_ID}', {MUNICIPALITY_CODE}, {CIVIC}, '{STREET}', 'RESI', \
             ST_Point(-61.4999, 47.5, 4326)::geography)",
            get_full_rqa_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;

    let (properties, count) = address_properties().await;
    let pr_street = properties["odonyme"].as_str().unwrap().to_string();
    let missing = json!({
        "combinee": false,
        "raison": "not_in_rqa",
        "odonyme": pr_street,
        "rqa_candidat": RQA_ID,
        "rue_rqa_candidate": STREET,
    });
    assert_eq!(status(&properties), missing, "RQA address proposed");
    assert_eq!(count, 2, "the RQA address apart");

    let address = DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: CIVIC,
        odonyme: pr_street,
    });
    // The id of the accepted RQA address is required
    assert!(
        decide_address(&address, AddressAction::AcceptRqaStreet, None, None, None)
            .await
            .is_err()
    );
    decide_address(
        &address,
        AddressAction::AcceptRqaStreet,
        None,
        None,
        Some(RQA_ID),
    )
    .await
    .unwrap();
    let (properties, count) = address_properties().await;
    assert_eq!(count, 1, "the RQA address combined with the unit");
    assert_eq!(
        status(&properties),
        json!({
            "combinee": true,
            "raison": null,
            "odonyme": STREET,
            "rqa_candidat": null,
            "rue_rqa_candidate": null,
        }),
        "combined on the RQA street name"
    );
    assert_eq!(properties["decision"], "accept_rqa_street");
    assert_eq!(properties["rqa_accepte"], RQA_ID);

    // Accepted without property registry address too, e.g. before: still one address, the one of the unit
    decide_address(
        &rqa_address(),
        AddressAction::AcceptWithoutPr,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        address_properties().await.1,
        1,
        "RQA address accepted alone"
    );
    delete_address_decision(&rqa_address()).await.unwrap();

    delete_address_decision(&address).await.unwrap();
    assert_eq!(
        status(&address_properties().await.0),
        missing,
        "decision cancelled"
    );

    cleanup(&pool).await;
}
