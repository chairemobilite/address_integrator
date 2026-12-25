mod common;

// Condominiums of a building: three property registry units with the same civic number (7) and their own apartment
// number, on two points 2 m apart. They are a single combined address with the RQA units of the civic number, on the
// point of its OSM address when it is within the tolerance of the closest unit, or one per door when the units have
// distinct doors (see `merge_building_units`). The test combined street, RQA
// addresses, OSM address, property registry units and addresses are deleted before and after, the property registry
// street names being refreshed.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test pr_units_of_building_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress, SourceRow,
};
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

const MUNICIPALITY_CODE: i32 = 98793;
const STREET: &str = "Allée du Test";
const UNIT_101: &str = "98793000000000000001";
const UNIT_102: &str = "98793000000000000002";
const UNIT_103: &str = "98793000000000000003";
const LONGITUDE: f64 = -61.5;
/// Latitude of the units 101 and 102
const LATITUDE: f64 = 47.5;
/// Latitude of the unit 103 beside them, about 2 m north
const NEAR_LATITUDE: f64 = 47.50002;
/// Latitude of the unit 103 in another building, about 110 m north
const FAR_LATITUDE: f64 = 47.501;
/// Latitude of the RQA unit 105, with its own point
const LATITUDE_105: f64 = 47.5005;
/// `code_lien_physique` of a detached building, a row one and an integrated unit
const DETACHED: i16 = 1;
const IN_ROW: i16 = 4;
const INTEGRATED: i16 = 5;
/// (RQA id, unit, property registry unit of its matricule) of the RQA addresses at the civic number 7: the
/// property registry has no apartment 104, and the RQA no unit 103
const RQA_ADDRESSES: [(&str, Option<&str>, Option<&str>); 4] = [
    ("pr-units-of-building-test-7", None, None),
    (
        "pr-units-of-building-test-7-101",
        Some("101"),
        Some(UNIT_101),
    ),
    (
        "pr-units-of-building-test-7-102",
        Some("102"),
        Some(UNIT_102),
    ),
    ("pr-units-of-building-test-7-104", Some("104"), None),
];

/// Delete the test property registry units and addresses, and the OSM address
async fn delete_units(pool: &Pool<Postgres>) {
    for table in [
        get_full_pr_addresses_table(),
        get_full_property_registry_table(),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE code_int = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_osm_addresses_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .execute(pool)
    .await
    .unwrap();
}

/// Delete the test combined street, RQA addresses, OSM address, property registry units and addresses
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
    delete_units(pool).await;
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

/// Insert the combined street and the RQA addresses, and allow the use code, one of a used unit (see `pr_used_units`),
/// and the physical links of the units, kept in the lookup tables
async fn insert_street_and_rqa(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, pr_name, is_complete) \
         VALUES ($1, $2, $3, $3, 'TEST', true)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(parse_street(STREET, MUNICIPALITY_CODE).unwrap().normalized)
    .bind(STREET)
    .execute(pool)
    .await
    .unwrap();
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
    for code in [DETACHED, IN_ROW, INTEGRATED] {
        sqlx::query(&format!(
            "INSERT INTO \"{}\".\"{}_code_lien_physique\" (code) VALUES ($1) ON CONFLICT DO NOTHING",
            shared::config::get_env_value("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry_2026"),
            shared::config::get_env_value(
                "DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX",
                "property_registry_lookups"
            ),
        ))
        .bind(code)
        .execute(pool)
        .await
        .unwrap();
    }
    for (id, unit, pr_unit) in RQA_ADDRESSES {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, numero_unite, \
             odonyme_recompose_normal, categorie, matricule_unite_evaluation, geog) \
             VALUES ($1, $2, 7, $3, $4, 'RESI', right($5, 18), ST_Point($6, $7, 4326)::geography)",
            get_full_rqa_table()
        ))
        .bind(id)
        .bind(MUNICIPALITY_CODE)
        .bind(unit)
        .bind(STREET)
        .bind(pr_unit)
        .bind(LONGITUDE)
        .bind(LATITUDE)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Insert the units 101 and 102 at `LATITUDE`, the unit 103 at `latitude_103` and the OSM address, if any
///
/// * `on_doors` - Whether the units were moved by hand on their door
/// * `physical_link` - `code_lien_physique` of the units
async fn insert_units(
    pool: &Pool<Postgres>,
    latitude_103: f64,
    osm_latitude: Option<f64>,
    on_doors: bool,
    physical_link: i16,
) {
    for (id_provinc, apartment, latitude) in [
        (UNIT_101, "101", LATITUDE),
        (UNIT_102, "102", LATITUDE),
        (UNIT_103, "103", latitude_103),
    ] {
        for sql in [
            format!(
                "INSERT INTO {} (id_provinc, code_int, code_utilisation, code_lien_physique, geog) \
                 VALUES ('{id_provinc}', {MUNICIPALITY_CODE}, 1000, {physical_link}, \
                 ST_Point({LONGITUDE}, {latitude}, 4326)::geography)",
                get_full_property_registry_table()
            ),
            format!(
                "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_app_number, \
                 address_street_name) VALUES ('{id_provinc}', {MUNICIPALITY_CODE}, 7, '{apartment}', 'TEST')",
                get_full_pr_addresses_table()
            ),
        ] {
            sqlx::query(&sql).execute(pool).await.unwrap();
        }
    }
    // A trigger sets it to true when a point is inserted
    if !on_doors {
        sqlx::query(&format!(
            "UPDATE {} SET geog_changed_entrance_aligned = NULL WHERE code_int = $1",
            get_full_property_registry_table()
        ))
        .bind(MUNICIPALITY_CODE)
        .execute(pool)
        .await
        .unwrap();
    }
    refresh_street_names(pool).await;
    if let Some(osm_latitude) = osm_latitude {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, housenumber, street, geog) \
             VALUES ('node/990000000071', 'node', 990000000071, $1, '7', $2, ST_Point($3, $4, 4326)::geography)",
            get_full_osm_addresses_table()
        ))
        .bind(MUNICIPALITY_CODE)
        .bind(STREET)
        .bind(LONGITUDE)
        .bind(osm_latitude)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Units, OSM status, distance and point of the addresses of the test municipality, by property registry unit
fn addresses(geojson: &Value) -> Vec<Value> {
    let mut addresses: Vec<Value> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| {
            let properties = &feature["properties"];
            json!({
                "id_provinc": properties["id_provinc"],
                "id_provinc_meme_adresse": properties["id_provinc_meme_adresse"],
                "combinee": properties["combinee"],
                "unites": properties["unites"],
                "sans_unite": properties["sans_unite"],
                "unites_manquantes_rqa": properties["unites_manquantes_rqa"],
                "a_corriger": properties["osm"] == "a_corriger",
                "deplacable": properties["deplacable"],
                "a_placer": properties["a_placer"],
                "latitude": feature["geometry"]["coordinates"][1],
            })
        })
        .collect();
    addresses.sort_by_key(|address| address["id_provinc"].as_str().map(String::from));
    addresses
}

/// Sorted values of a column in the rows of a source
fn values(rows: &[SourceRow], source: &str, column: &str) -> Vec<String> {
    let mut values: Vec<String> = rows
        .iter()
        .filter(|row| row.source == source)
        .filter_map(|row| {
            let attributes = row.attributes.as_array()?;
            let attribute = attributes.iter().find(|attribute| attribute[0] == column)?;
            Some(attribute[1].as_str().unwrap_or_default().to_string())
        })
        .collect();
    values.sort();
    values
}

#[tokio::test]
async fn test_units_of_a_building_are_a_single_address() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    insert_street_and_rqa(&pool).await;

    // The address of the three units, not moved on their door, at a latitude: its point is to place unless it is on
    // its OSM address, its point cannot be moved then
    let building = |a_corriger: bool, deplacable: bool, latitude: f64| {
        vec![json!({
            "id_provinc": UNIT_101,
            "id_provinc_meme_adresse": [UNIT_102, UNIT_103],
            "combinee": true,
            "unites": "101, 102, 104",
            "sans_unite": true,
            "unites_manquantes_rqa": "103",
            "a_corriger": a_corriger,
            "deplacable": deplacable,
            "a_placer": deplacable,
            "latitude": latitude,
        })]
    };
    // (description, latitude of the unit 103, latitude of the OSM address, expected addresses)
    let cases = [
        (
            "without OSM address",
            NEAR_LATITUDE,
            None,
            building(false, true, LATITUDE),
        ),
        (
            "OSM address about 4 m from the closest unit, 7 m from the others",
            NEAR_LATITUDE,
            Some(47.50006),
            building(false, false, 47.50006),
        ),
        (
            "OSM address about 7 m from the closest unit",
            NEAR_LATITUDE,
            Some(47.50008),
            building(true, true, NEAR_LATITUDE),
        ),
        (
            "unit 103 in another building, not on the OSM address of the first one: the RQA unit 104 is in the \
             building with the most units",
            FAR_LATITUDE,
            Some(LATITUDE),
            vec![
                json!({
                    "id_provinc": UNIT_101,
                    "id_provinc_meme_adresse": [UNIT_102],
                    "combinee": true,
                    "unites": "101, 102, 104",
                    "sans_unite": true,
                    "unites_manquantes_rqa": null,
                    "a_corriger": false,
                    "deplacable": false,
                    "a_placer": false,
                    "latitude": LATITUDE,
                }),
                json!({
                    "id_provinc": UNIT_103,
                    "id_provinc_meme_adresse": null,
                    "combinee": true,
                    "unites": null,
                    "sans_unite": false,
                    "unites_manquantes_rqa": "103",
                    "a_corriger": false,
                    "deplacable": true,
                    "a_placer": true,
                    "latitude": FAR_LATITUDE,
                }),
            ],
        ),
    ];
    for (description, latitude_103, osm_latitude, expected) in cases {
        delete_units(&pool).await;
        insert_units(&pool, latitude_103, osm_latitude, false, INTEGRATED).await;
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        assert_eq!(addresses(&geojson), expected, "{description}");
    }

    // The sources of the address are those of all its units
    let sources = get_matched_address_attributes(&MatchedAddress {
        id_provinc: Some(UNIT_101.to_string()),
        id_provinc_meme_adresse: Some(vec![UNIT_102.to_string(), UNIT_103.to_string()]),
        code: MUNICIPALITY_CODE,
        numero: 7,
        odonyme: STREET.to_string(),
        combinee: true,
        odonyme_rqa: None,
        odonyme_section: None,
        osm_id: None,
    })
    .await
    .unwrap();
    for (source, column, expected) in [
        ("pr", "id_provinc", vec![UNIT_101, UNIT_102, UNIT_103]),
        (
            "pr_address",
            "address_app_number",
            vec!["101", "102", "103"],
        ),
        ("rqa", "unite_corrigee", vec!["", "101", "102", "104"]),
    ] {
        assert_eq!(values(&sources.rows, source, column), expected, "{source}");
    }

    // The RQA unit 105, with its own point, is a single combined address, in the building with the most units
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, numero_unite, \
         odonyme_recompose_normal, categorie, type_unite, geog) VALUES ('pr-units-of-building-test-7-105', $1, 7, \
         '105', $2, 'RESI', 'Étalement Horizontal', ST_Point($3, $4, 4326)::geography)",
        get_full_rqa_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(STREET)
    .bind(LONGITUDE)
    .bind(LATITUDE_105)
    .execute(&pool)
    .await
    .unwrap();
    let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
        .await
        .unwrap();
    let unit_105: Vec<Value> = addresses(&geojson)
        .into_iter()
        .filter(|address| address["unites"] == "105")
        .map(|address| {
            json!([
                address["id_provinc"],
                address["id_provinc_meme_adresse"],
                address["latitude"]
            ])
        })
        .collect();
    assert_eq!(unit_105, [json!([UNIT_101, [UNIT_102], LATITUDE_105])]);

    cleanup(&pool).await;
}

#[tokio::test]
async fn test_units_with_distinct_doors() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    insert_street_and_rqa(&pool).await;

    // An address: its units, those of the RQA, its label and OSM status, whether its doors are to check and distinct
    // (none for a single unit).
    let address = |ids: [Value; 2], unites: Value, label: &str, osm: &str, doors: [bool; 2]| {
        let [id_provinc, id_provinc_meme_adresse] = ids;
        let [to_check, portes_distinctes] = doors;
        let portes_a_verifier = (!id_provinc_meme_adresse.is_null()).then_some(to_check);
        json!({
            "id_provinc": id_provinc,
            "id_provinc_meme_adresse": id_provinc_meme_adresse,
            "unites": unites,
            "etiquette": label,
            "osm": osm,
            "portes_a_verifier": portes_a_verifier,
            "portes_distinctes": portes_distinctes,
        })
    };
    let building = |to_check: bool| {
        vec![address(
            [json!(UNIT_101), json!([UNIT_102, UNIT_103])],
            json!("101, 102, 104"),
            "7",
            "a_completer",
            [to_check, false],
        )]
    };
    // (description, whether the units were moved on their door, physical link, expected addresses), the OSM address
    // being on the point of the unit 103
    let cases = [
        (
            "in a row, 101 and 102 on the same door, 103 on another one 2 m apart: the OSM address is the one of 103",
            true,
            IN_ROW,
            vec![
                address(
                    [json!(UNIT_101), json!([UNIT_102])],
                    json!("101, 102, 104"),
                    "7",
                    "absente",
                    [false, true],
                ),
                address(
                    [json!(UNIT_103), Value::Null],
                    Value::Null,
                    "103-7",
                    "a_completer",
                    [false, true],
                ),
            ],
        ),
        (
            "detached, not moved: a door each",
            false,
            DETACHED,
            vec![
                address(
                    [json!(UNIT_101), Value::Null],
                    json!("101, 104"),
                    "101-7",
                    "absente",
                    [false, true],
                ),
                address(
                    [json!(UNIT_102), Value::Null],
                    json!("102"),
                    "102-7",
                    "absente",
                    [false, true],
                ),
                address(
                    [json!(UNIT_103), Value::Null],
                    Value::Null,
                    "103-7",
                    "a_completer",
                    [false, true],
                ),
            ],
        ),
        ("integrated, not moved", false, INTEGRATED, building(false)),
        (
            "integrated, 103 alone 2 m from the door of 101 and 102: behind this door",
            true,
            INTEGRATED,
            building(false),
        ),
        ("in a row, not moved: doors to check", false, IN_ROW, building(true)),
    ];
    for (description, on_doors, physical_link, expected) in cases {
        delete_units(&pool).await;
        insert_units(
            &pool,
            NEAR_LATITUDE,
            Some(NEAR_LATITUDE),
            on_doors,
            physical_link,
        )
        .await;
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        let mut found: Vec<Value> = geojson["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|feature| {
                let properties = &feature["properties"];
                assert_eq!(properties["combinee"], true, "{description}");
                let mut address = json!({});
                for key in expected[0].as_object().unwrap().keys() {
                    address[key] = properties[key].clone();
                }
                address
            })
            .collect();
        found.sort_by_key(|address| address["id_provinc"].as_str().map(String::from));
        assert_eq!(found, expected, "{description}");
    }

    cleanup(&pool).await;
}
