mod common;

// RQA addresses with a civic suffix of one letter (1A, 1B), without property registry address nor RQA address
// without suffix at their civic number, accepted by hand: each one is a combined address with its suffix. One
// accepted by its move near another street (3) stays combined. One accepted without civic suffix (5) is combined with
// its RQA address with a civic suffix (5B), which has the units on this suffix (3-5B). The test combined street, RQA addresses, OSM
// addresses and streets, property registry unit and decisions are deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test accepted_suffix_addresses_integration_tests

use backend::db::combined::address_decisions::{
    delete_address_decision, move_rqa_address, DecidedAddress,
};
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::openstreetmap::connection::{
    get_full_addresses_table as get_full_osm_addresses_table,
    get_full_streets_table as get_full_osm_streets_table,
};
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98761;
const STREET: &str = "Allée du Test";
/// RQA ids of 1A, 1B and 3
const RQA_A: &str = "accepted-suffix-test-a";
const RQA_B: &str = "accepted-suffix-test-b";
const RQA_3: &str = "accepted-suffix-test-3";
/// RQA ids of 5, 5B and of the unit 3 of 5B, at the same point
const RQA_5: &str = "accepted-suffix-test-5";
const RQA_5B: &str = "accepted-suffix-test-5b";
const RQA_5B_UNIT: &str = "accepted-suffix-test-5b-unit";
const POINT_5: (f64, f64) = (-61.497, 47.5);
/// Property registry unit of the municipality, on another street: the addresses of a municipality are those of
/// its units and of the RQA addresses with them
const ID_PROVINC: &str = "98761000000000000001";
/// OSM address of 1B
const OSM_ID: &str = "node/987610001";
/// Points of 1A and 1B, 1B being moved by hand on the point of its OSM address
const POINT_A: (f64, f64) = (-61.5, 47.5);
const POINT_B: (f64, f64) = (-61.501, 47.5);
/// RQA point of 3, next to its street, and its point moved by hand 200 m from it, next to another street
const POINT_3: (f64, f64) = (-61.499, 47.5);
const MOVED_POINT_3: (f64, f64) = (-61.499, 47.5018);
/// OSM street of the addresses, along their RQA points, and another street along the moved point of 3
const STREET_LINE: &str = "LINESTRING(-61.502 47.5001, -61.498 47.5001)";
const OTHER_STREET_LINE: &str = "LINESTRING(-61.502 47.502, -61.498 47.502)";

/// Delete the test decisions, combined street, RQA addresses, OSM address and property registry unit
async fn cleanup(pool: &Pool<Postgres>) {
    for id in [RQA_A, RQA_B, RQA_3, RQA_5] {
        delete_address_decision(&DecidedAddress::Rqa {
            identifiant_unique_adresse: id.to_string(),
        })
        .await
        .unwrap();
    }
    for table in [
        get_full_combined_streets_table(),
        get_full_rqa_table(),
        get_full_osm_addresses_table(),
        get_full_osm_streets_table(),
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
}

/// Whether it is combined, label, civic suffix, units and OSM address of the feature of a test RQA address in the address
/// validation
async fn feature(rqa_id: &str) -> Value {
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let features: Vec<&Value> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| &feature["properties"])
        .filter(|properties| properties["identifiant_unique_adresse"] == rqa_id)
        .collect();
    assert_eq!(features.len(), 1, "features of {rqa_id}");
    json!({
        "combinee": features[0]["combinee"],
        "etiquette": features[0]["etiquette"],
        "suffixe": features[0]["suffixe"],
        "unites": features[0]["unites"],
        "osm_id": features[0]["osm_id"],
    })
}

/// Expected feature of a test RQA address not combined, with its label
fn not_combined(label: &str) -> Value {
    json!({ "combinee": false, "etiquette": label, "suffixe": null, "unites": null, "osm_id": null })
}

/// Expected feature of a test RQA address combined with its civic suffix, with its OSM address
fn combined(suffix: &str, osm_id: Option<&str>) -> Value {
    json!({
        "combinee": true, "etiquette": format!("1{suffix}"), "suffixe": suffix, "unites": null, "osm_id": osm_id
    })
}

#[tokio::test]
async fn test_accepted_suffix_addresses() {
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_GeogFromText('POINT(-61.6 47.6)'))",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 900, 'AUTRE')",
            get_full_pr_addresses_table()
        ),
    ] {
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    for (id, suffix, (lon, lat)) in [(RQA_A, "A", POINT_A), (RQA_B, "b", POINT_B)] {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             numero_municipal_suffixe, odonyme_recompose_normal, categorie, geog) \
             VALUES ($1, $2, 1, $3, $4, 'RESI', ST_Point($5, $6, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .bind(suffix)
        .bind(STREET)
        .bind(lon)
        .bind(lat)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, municipality_code, geog) \
         VALUES ($1, 'node', 987610001, '1B', $2, $3, ST_Point($4, $5, 4326)::geography)",
        get_full_osm_addresses_table()
    ))
    .bind(OSM_ID)
    .bind(STREET)
    .bind(MUNICIPALITY_CODE)
    .bind(POINT_B.0)
    .bind(POINT_B.1)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(
        feature(RQA_A).await,
        not_combined("1A"),
        "1A, none accepted"
    );
    assert_eq!(
        feature(RQA_B).await,
        not_combined("1b"),
        "1B, none accepted"
    );

    // 1B accepted by its move: combined with its suffix on its OSM address, 1A still to validate
    move_rqa_address(RQA_B, POINT_B, true).await.unwrap();
    assert_eq!(
        feature(RQA_B).await,
        combined("B", Some(OSM_ID)),
        "1B accepted"
    );
    assert_eq!(feature(RQA_A).await, not_combined("1A"), "1A, 1B accepted");

    // Both accepted: two combined addresses
    move_rqa_address(RQA_A, POINT_A, true).await.unwrap();
    assert_eq!(feature(RQA_A).await, combined("A", None), "1A accepted");
    assert_eq!(
        feature(RQA_B).await,
        combined("B", Some(OSM_ID)),
        "1B, both accepted"
    );

    // 3 accepted by its move next to another street: its point is the one chosen by hand, it stays combined
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, categorie, geog) \
         VALUES ($1, $2, 3, $3, 'RESI', ST_Point($4, $5, 4326)::geography)",
        get_full_rqa_table()
    ))
    .bind(RQA_3)
    .bind(MUNICIPALITY_CODE)
    .bind(STREET)
    .bind(POINT_3.0)
    .bind(POINT_3.1)
    .execute(&pool)
    .await
    .unwrap();
    for (element_id, name, line) in [
        (987610002_i64, STREET, STREET_LINE),
        (987610003, "Rue Autre", OTHER_STREET_LINE),
    ] {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
             VALUES ($1, 'way', $2, $3, $4, ST_GeogFromText($5))",
            get_full_osm_streets_table()
        ))
        .bind(format!("way/{element_id}"))
        .bind(element_id)
        .bind(MUNICIPALITY_CODE)
        .bind(name)
        .bind(line)
        .execute(&pool)
        .await
        .unwrap();
    }
    move_rqa_address(RQA_3, MOVED_POINT_3, true).await.unwrap();
    assert_eq!(
        feature(RQA_3).await,
        json!({ "combinee": true, "etiquette": "3", "suffixe": null, "unites": null, "osm_id": null }),
        "3 moved next to another street"
    );

    // 5 accepted: combined, as its address with a civic suffix, whose unit is not a unit of 5
    for (id, suffix, unit) in [
        (RQA_5, None, None),
        (RQA_5B, Some("B"), None),
        (RQA_5B_UNIT, Some("B"), Some("3")),
    ] {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             numero_municipal_suffixe, numero_unite, odonyme_recompose_normal, categorie, geog) \
             VALUES ($1, $2, 5, $3, $4, $5, 'RESI', ST_Point($6, $7, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .bind(suffix)
        .bind(unit)
        .bind(STREET)
        .bind(POINT_5.0)
        .bind(POINT_5.1)
        .execute(&pool)
        .await
        .unwrap();
    }
    move_rqa_address(RQA_5, POINT_5, true).await.unwrap();
    assert_eq!(
        feature(RQA_5).await,
        json!({ "combinee": true, "etiquette": "5", "suffixe": null, "unites": null, "osm_id": null }),
        "5 accepted"
    );
    assert_eq!(
        feature(RQA_5B).await,
        json!({ "combinee": true, "etiquette": "5B", "suffixe": "B", "unites": "3", "osm_id": null }),
        "5B, 5 accepted"
    );

    cleanup(&pool).await;
}
