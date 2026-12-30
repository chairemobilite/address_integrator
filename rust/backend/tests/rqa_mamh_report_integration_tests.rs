mod common;

// RQA address without property registry address, whose matricule is the one of a property registry unit with
// another address, reported to the MAMH: the property registry lacks its address. It is reported while not combined
// and once accepted without the property registry, and it is among the reports to the MAMH with the unit of its
// matricule. Once accepted, it can be reported to the RQA too, and ignored instead, with its reports. Each report
// has its own reason and is cancelled alone. The address of the unit, ignored and reported to the MAMH, is also
// among the reports with its decision. The test decisions, combined street, RQA address, property registry unit and
// address are deleted before and after, the property registry street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqa_mamh_report_integration_tests

use backend::db::combined::address_decisions::{
    decide_address, delete_address_decision, undo_address_report, AddressAction, DecidedAddress,
    PrAddressKey,
};
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::mamh_reports::get_mamh_reports_geojson;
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

const MUNICIPALITY_CODE: i32 = 98766;
const STREET: &str = "Allée du Test";
const ID_PROVINC: &str = "98766000000000000001";
/// Matricule of the RQA address: the end of the `id_provinc` of the unit
const MATRICULE: &str = "766000000000000001";
const RQA_ID: &str = "rqa-mamh-report-test";
/// Civic number of the RQA address, which the unit has not
const RQA_CIVIC: i32 = 11;
const RQA_POINT: [f64; 2] = [-61.5, 47.5];
/// Reason of the report to the MAMH
const REASON: &str = "Second house of the unit";
/// Reason of the report to the RQA
const RQA_REASON: &str = "Matricule of another address";
/// Reason of the ignored addresses
const IGNORED_REASON: &str = "Demolished house";
/// Civic number and property registry street name of the address of the unit
const PR_CIVIC: i32 = 21;
const PR_STREET: &str = "TEST";

/// The test RQA address
fn rqa_address() -> DecidedAddress {
    DecidedAddress::Rqa {
        identifiant_unique_adresse: RQA_ID.to_string(),
    }
}

/// The address of the test property registry unit
fn pr_address() -> DecidedAddress {
    DecidedAddress::Pr(PrAddressKey {
        id_provinc: ID_PROVINC.to_string(),
        numero: PR_CIVIC,
        odonyme: PR_STREET.to_string(),
    })
}

/// Delete the test decisions, combined street, RQA address, property registry unit and address
async fn cleanup(pool: &Pool<Postgres>) {
    for address in [rqa_address(), pr_address()] {
        delete_address_decision(&address).await.unwrap();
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

#[tokio::test]
async fn test_rqa_address_reported_to_mamh() {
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_Point(-61.501, 47.5, 4326)::geography)",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, {PR_CIVIC}, '{PR_STREET}')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ('{RQA_ID}', {MUNICIPALITY_CODE}, {RQA_CIVIC}, '{STREET}', 'RESI', '{MATRICULE}', \
             ST_Point({}, {}, 4326)::geography)",
            get_full_rqa_table(),
            RQA_POINT[0],
            RQA_POINT[1]
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    refresh_street_names(&pool).await;

    // (description, decision to take, whether combined, decision on the address, whether reported to the RQA,
    // decision in the reports)
    let cases = [
        (
            "reported while not combined",
            AddressAction::ReportMamh,
            false,
            Value::Null,
            false,
            Value::Null,
        ),
        (
            "still reported once accepted without the property registry",
            AddressAction::AcceptWithoutPr,
            true,
            Value::Null,
            false,
            json!("accept_without_pr"),
        ),
        (
            "reported to the RQA too once accepted",
            AddressAction::Report,
            true,
            Value::Null,
            true,
            json!("accept_without_pr"),
        ),
        (
            "ignored instead, with its reports",
            AddressAction::Ignore,
            false,
            json!("ignore"),
            true,
            json!("ignore"),
        ),
    ];
    for (description, action, combined, decision, reported_to_rqa, reported_decision) in cases {
        // Each report has its own reason, kept with the next decisions, which have none
        let reason = match action {
            AddressAction::ReportMamh => Some(REASON),
            AddressAction::Report => Some(RQA_REASON),
            AddressAction::Ignore => Some(IGNORED_REASON),
            _ => None,
        };
        let decision_reason = reason.filter(|_| action == AddressAction::Ignore);
        decide_address(&rqa_address(), action, reason, None, None)
            .await
            .unwrap();
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        // The address of the unit, which the RQA lacks, is another feature
        let features: Vec<Value> = geojson["features"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|feature| feature["properties"]["identifiant_unique_adresse"] == RQA_ID)
            .map(|feature| {
                let properties = &feature["properties"];
                json!({
                    "combinee": properties["combinee"],
                    "identifiant_unique_adresse": properties["identifiant_unique_adresse"],
                    "decision": properties["decision"],
                    "signalee": properties["signalee"],
                    "signalee_mamh": properties["signalee_mamh"],
                    "raison_decision": properties["raison_decision"],
                    "raison_signalement": properties["raison_signalement"],
                    "raison_signalement_mamh": properties["raison_signalement_mamh"],
                })
            })
            .collect();
        assert_eq!(
            features,
            vec![json!({
                "combinee": combined,
                "identifiant_unique_adresse": RQA_ID,
                "decision": decision,
                "signalee": reported_to_rqa,
                "signalee_mamh": true,
                "raison_decision": decision_reason,
                "raison_signalement": reported_to_rqa.then_some(RQA_REASON),
                "raison_signalement_mamh": REASON,
            })],
            "{description}"
        );
        let reports = get_mamh_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
        assert_eq!(
            reports["features"],
            json!([{
                "type": "Feature",
                "properties": {
                    "source": "rqa",
                    "id_provinc": ID_PROVINC,
                    "identifiant_unique_adresse": RQA_ID,
                    "numero": RQA_CIVIC,
                    "odonyme": STREET,
                    "code_municipalite": MUNICIPALITY_CODE,
                    "decision": reported_decision,
                    "raison_decision": decision_reason,
                    "raison_signalement": REASON,
                },
                "geometry": { "type": "Point", "coordinates": RQA_POINT },
            }]),
            "{description}"
        );
        let rqa_reports = get_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
        let rqa_decisions: Vec<Value> = rqa_reports["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|report| {
                json!([
                    report["properties"]["decision"],
                    report["properties"]["raison_decision"]
                ])
            })
            .collect();
        let expected_rqa_decisions = if reported_to_rqa {
            vec![json!([reported_decision, decision_reason])]
        } else {
            vec![]
        };
        assert_eq!(rqa_decisions, expected_rqa_decisions, "{description}");
    }

    // A report is cancelled alone: the other one is kept
    undo_address_report(&rqa_address(), AddressAction::Report)
        .await
        .unwrap();
    let reports = get_mamh_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
    assert_eq!(
        reports["features"][0]["properties"]["raison_signalement"],
        REASON
    );
    undo_address_report(&rqa_address(), AddressAction::ReportMamh)
        .await
        .unwrap();
    let reports = get_mamh_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
    assert_eq!(reports["features"], json!([]));
    assert!(
        undo_address_report(&rqa_address(), AddressAction::Ignore)
            .await
            .is_err(),
        "not a report"
    );

    // The address of the unit, ignored and reported
    for (action, reason) in [
        (AddressAction::ReportMamh, REASON),
        (AddressAction::Ignore, IGNORED_REASON),
    ] {
        decide_address(&pr_address(), action, Some(reason), None, None)
            .await
            .unwrap();
    }
    let reports = get_mamh_reports_geojson(MUNICIPALITY_CODE).await.unwrap();
    let properties = &reports["features"][0]["properties"];
    assert_eq!(properties["source"], "pr");
    assert_eq!(properties["decision"], "ignore");
    assert_eq!(properties["raison_decision"], IGNORED_REASON);
    assert_eq!(properties["raison_signalement"], REASON);

    cleanup(&pool).await;
}
