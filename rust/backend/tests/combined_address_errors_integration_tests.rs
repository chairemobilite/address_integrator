mod common;

// Address combined automatically (property registry and RQA) whose error is seen on the imagery only, e.g. its
// building no longer exists: ignored by hand on its property registry address, it is no longer combined, until the
// decision is cancelled; its RQA address reported by hand, without correction of its civic suffix, is among the
// RQA reports with the reason of the report. The test decisions, combined street, RQA address, property registry
// unit and address are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test combined_address_errors_integration_tests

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
use backend::db::rqa::reports::get_reports_geojson;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98770;
const STREET: &str = "Allée du Test";
const CIVIC: i32 = 7;
const ID_PROVINC: &str = "98770000000000000001";
/// Matricule of the RQA address of the unit: the end of its `id_provinc`
const MATRICULE: &str = "770000000000000001";
const RQA_ID: &str = "combined-address-errors-test";
const POINT: [f64; 2] = [-61.5, 47.5];
const REPORT_REASON: &str = "N'existe plus";

/// The test RQA address
fn rqa_address() -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_ID.to_string(),
    }
}

/// The test property registry address, with its street name in the address validation
fn pr_address(street_name: &str) -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: CIVIC,
        odonyme: street_name.to_string(),
    })
}

/// Delete the test combined street, RQA address, property registry unit and address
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

/// Properties of the only address of the municipality in the address validation
async fn address_properties() -> Value {
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let features = geojson["features"].as_array().unwrap();
    assert_eq!(features.len(), 1, "one address");
    features[0]["properties"].clone()
}

/// Whether combined, why not, and the decision on an address of the address validation
fn status(properties: &Value) -> Value {
    json!({
        "combinee": properties["combinee"],
        "raison": properties["raison"],
        "decision": properties["decision"],
    })
}

#[tokio::test]
async fn test_combined_address_ignored_and_reported() {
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_Point({}, {}, 4326)::geography)",
            get_full_property_registry_table(),
            POINT[0],
            POINT[1]
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, {CIVIC}, 'TEST')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ('{RQA_ID}', {MUNICIPALITY_CODE}, {CIVIC}, '{STREET}', 'RESI', '{MATRICULE}', \
             ST_Point({}, {}, 4326)::geography)",
            get_full_rqa_table(),
            POINT[0],
            POINT[1]
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;

    let combined = json!({ "combinee": true, "raison": null, "decision": null });
    let properties = address_properties().await;
    assert_eq!(status(&properties), combined, "combined automatically");
    let pr = pr_address(properties["odonyme_pr"].as_str().unwrap());

    decide_address(&pr, AddressAction::Ignore, None, None, None)
        .await
        .unwrap();
    assert_eq!(
        status(&address_properties().await),
        json!({ "combinee": false, "raison": "ignored", "decision": "ignore" }),
        "ignored by hand"
    );

    decide_address(
        &rqa_address(),
        AddressAction::Report,
        Some(REPORT_REASON),
        None,
        None,
    )
    .await
    .unwrap();
    let reports = get_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
    assert_eq!(
        reports["features"],
        json!([{
            "type": "Feature",
            "properties": {
                "identifiant_unique_adresse": RQA_ID,
                "numero_municipal": CIVIC,
                "numero_municipal_suffixe": null,
                "numero_unite": null,
                "odonyme_recompose_normal": STREET,
                "code_municipalite": MUNICIPALITY_CODE,
                "correction": "adresse_signalee",
                "numero_unite_corrige": null,
                "numero_municipal_suffixe_corrige": null,
                "decision": null,
                "raison_decision": null,
                "raison_signalement": REPORT_REASON,
            },
            "geometry": { "type": "Point", "coordinates": POINT },
        }]),
        "RQA address reported without correction"
    );

    delete_address_decision(&pr).await.unwrap();
    assert_eq!(
        status(&address_properties().await),
        combined,
        "combined again once the decision is cancelled"
    );

    cleanup(&pool).await;
}
