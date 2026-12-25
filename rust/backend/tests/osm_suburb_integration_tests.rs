mod common;

// Former municipality and borough of the combined addresses (`ancienne_municipalite` and `arrondissement`, their
// `addr:suburb` and `addr:borough` in OSM) from their point in the districts and boroughs of the municipality, and
// their `addr:city` (`ville`): the name of the municipality in a former municipality or a borough, else the
// discriminator of their street. The test combined street, RQA addresses, OSM address and street, property registry
// unit and address, postal code, district and borough are deleted before and after, the property registry street names
// being refreshed. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_suburb_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_addresses::get_municipality_addresses_geojson;
use backend::db::dgeq::connection::get_full_postal_codes_table;
use backend::db::openstreetmap::connection::{
    get_full_addresses_table as get_full_osm_addresses_table,
    get_full_streets_table as get_full_osm_streets_table,
};
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use backend::db::quebec_municipalities::connection::{
    get_full_boroughs_table, get_full_districts_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98776;
/// Name of the test municipality, see `ensure_test_municipality_exists`
const MUNICIPALITY: &str = "Test Municipality 98776";
/// Discriminator of the street of the address
const DISCRIMINATOR: &str = "Laval-Ouest";
/// Canada Post municipality name of the postal code of the address
const POSTAL_CITY: &str = "Laval-sur-le-Lac";
const POSTAL_CODE: &str = "H9Z9Z9";
/// `no_sequence` of the test postal code
const POSTAL_CODE_SEQUENCE: i32 = 987760001;
const ID_PROVINC: &str = "98776000000000000001";
const OSM_ID: &str = "node/987760001";
/// Square around the address, at POINT(-73.88 45.54)
const AROUND: &str =
    "MULTIPOLYGON(((-73.89 45.53,-73.87 45.53,-73.87 45.55,-73.89 45.55,-73.89 45.53)))";
/// Square without the address
const ELSEWHERE: &str =
    "MULTIPOLYGON(((-73.79 45.53,-73.77 45.53,-73.77 45.55,-73.79 45.55,-73.79 45.53)))";

async fn execute(pool: &Pool<Postgres>, sql: String) {
    sqlx::query(&sql).execute(pool).await.unwrap();
}

/// Delete the test borough
async fn delete_boroughs(pool: &Pool<Postgres>) {
    execute(
        pool,
        format!(
            "DELETE FROM {} WHERE municipality_code = '{MUNICIPALITY_CODE}'",
            get_full_boroughs_table()
        ),
    )
    .await;
}

/// Delete the test rows, except the municipality
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [
        get_full_rqa_table(),
        get_full_osm_addresses_table(),
        get_full_osm_streets_table(),
        get_full_combined_streets_table(),
        get_full_districts_table(),
    ] {
        execute(
            pool,
            format!("DELETE FROM {table} WHERE municipality_code = {MUNICIPALITY_CODE}"),
        )
        .await;
    }
    delete_boroughs(pool).await;
    for table in [
        get_full_pr_addresses_table(),
        get_full_property_registry_table(),
    ] {
        execute(
            pool,
            format!("DELETE FROM {table} WHERE id_provinc = '{ID_PROVINC}'"),
        )
        .await;
    }
    execute(
        pool,
        format!(
            "DELETE FROM {} WHERE no_sequence = {POSTAL_CODE_SEQUENCE}",
            get_full_postal_codes_table()
        ),
    )
    .await;
    refresh_street_names(pool).await;
}

/// Refresh the street names of the property registry addresses, a materialized view
async fn refresh_street_names(pool: &Pool<Postgres>) {
    execute(
        pool,
        format!(
            "REFRESH MATERIALIZED VIEW {}",
            get_full_pr_street_names_view()
        ),
    )
    .await;
}

/// Insert the civic number 7 and its civic suffix 7A, whose own RQA point is in `ELSEWHERE`, on the street with
/// `DISCRIMINATOR`, 7 being in OSM without `addr:suburb`
async fn insert_address(pool: &Pool<Postgres>) {
    let street = format!("Allée du Test ({DISCRIMINATOR})");
    common::ensure_test_municipality_exists(pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    let normalized = parse_street(&street, MUNICIPALITY_CODE).unwrap().normalized;
    // The use code of the unit is one of a used unit (see `pr_used_units`), kept in the lookup table
    for sql in [
        format!(
            "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, discriminator, is_complete) \
             VALUES ({MUNICIPALITY_CODE}, '{normalized}', '{street}', '{street}', '{DISCRIMINATOR}', true)",
            get_full_combined_streets_table()
        ),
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
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 1000, ST_Point(-73.88, 45.54, 4326)::geography)",
            get_full_property_registry_table()
        ),
        format!(
            "INSERT INTO {} (id_provinc, code_int, address_civic_number_start, address_street_name) \
             VALUES ('{ID_PROVINC}', {MUNICIPALITY_CODE}, 7, 'TEST')",
            get_full_pr_addresses_table()
        ),
        format!(
            "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
             numero_municipal_suffixe, odonyme_recompose_normal, discriminant_odonyme, code_postal, categorie, \
             matricule_unite_evaluation, geog) \
             SELECT 'osm-suburb-test-' || lon, {MUNICIPALITY_CODE}, 7, suffix, '{street}', '{DISCRIMINATOR}', \
             '{POSTAL_CODE}', 'RESI', right('{ID_PROVINC}', 18), ST_Point(lon, 45.54, 4326)::geography \
             FROM (VALUES (-73.88, NULL), (-73.78, 'A')) AS t(lon, suffix)",
            get_full_rqa_table()
        ),
        format!(
            "INSERT INTO {} (no_sequence, postal_code, municipality_name_postal) \
             VALUES ({POSTAL_CODE_SEQUENCE}, '{POSTAL_CODE}', '{POSTAL_CITY}')",
            get_full_postal_codes_table()
        ),
        format!(
            "INSERT INTO {} (osm_id, element_type, element_id, highway, name, official_name, municipality_code, \
             geog) VALUES ('way/987760002', 'way', 987760002, 'residential', 'Allée du Test', '{street}', \
             {MUNICIPALITY_CODE}, ST_GeogFromText('LINESTRING(-73.881 45.54, -73.879 45.54)'))",
            get_full_osm_streets_table()
        ),
        format!(
            "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, postcode, city, \
             municipality_code, geog) VALUES ('{OSM_ID}', 'node', 987760001, '7', 'Allée du Test', '{POSTAL_CODE}', \
             '{MUNICIPALITY}', {MUNICIPALITY_CODE}, ST_Point(-73.88, 45.54, 4326)::geography)",
            get_full_osm_addresses_table()
        ),
    ] {
        execute(pool, sql).await;
    }
    refresh_street_names(pool).await;
}

/// A case of `test_former_municipality_and_borough`
struct Case {
    description: &'static str,
    /// Districts of the municipality: kind, name and polygon
    districts: &'static [(&'static str, &'static str, &'static str)],
    /// Name and polygon of the borough of the municipality, as in the arrondissements table
    borough: Option<(&'static str, &'static str)>,
    /// Expected `ancienne_municipalite`, `arrondissement`, `ville`, `ville_a_choisir`, `osm`, `osm_ville` and
    /// `osm_tags_manquants` of 7
    expected: Value,
    /// Expected `ancienne_municipalite` of 7A
    suffix_suburb: Option<&'static str>,
}

#[tokio::test]
async fn test_former_municipality_and_borough() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    insert_address(&pool).await;
    // `addr:city` of an address which is not in a former municipality: to choose between the discriminator of its
    // street and its Canada Post name
    let without_former_municipality = json!({
        "ancienne_municipalite": null,
        "arrondissement": null,
        "ville": DISCRIMINATOR,
        "ville_a_choisir": [POSTAL_CITY],
        "osm": "a_completer",
        "osm_ville": MUNICIPALITY,
        "osm_tags_manquants": null,
    });
    let cases = [
        Case {
            description: "in a former municipality, its civic suffix in another one",
            districts: &[
                ("former_municipality", "Sainte-Rose", AROUND),
                ("former_municipality", "Duvernay", ELSEWHERE),
            ],
            borough: None,
            expected: json!({
                "ancienne_municipalite": "Sainte-Rose",
                "arrondissement": null,
                "ville": MUNICIPALITY,
                "ville_a_choisir": null,
                "osm": "a_completer",
                "osm_ville": null,
                "osm_tags_manquants": ["addr:suburb"],
            }),
            suffix_suburb: Some("Duvernay"),
        },
        Case {
            description: "outside the former municipalities",
            districts: &[("former_municipality", "Duvernay", ELSEWHERE)],
            borough: None,
            expected: without_former_municipality.clone(),
            suffix_suburb: Some("Duvernay"),
        },
        Case {
            description: "in a district of another kind",
            districts: &[("arrondissement", "Sainte-Rose", AROUND)],
            borough: None,
            expected: without_former_municipality.clone(),
            suffix_suburb: None,
        },
        Case {
            description: "in a borough",
            districts: &[],
            borough: Some(("Rosemont - La Petite-Patrie", AROUND)),
            expected: json!({
                "ancienne_municipalite": null,
                "arrondissement": "Rosemont–La Petite-Patrie",
                "ville": MUNICIPALITY,
                "ville_a_choisir": null,
                "osm": "a_completer",
                "osm_ville": null,
                "osm_tags_manquants": ["addr:borough"],
            }),
            suffix_suburb: None,
        },
        Case {
            description: "outside the borough",
            districts: &[],
            borough: Some(("Verdun", ELSEWHERE)),
            expected: without_former_municipality.clone(),
            suffix_suburb: None,
        },
        Case {
            description: "municipality without districts",
            districts: &[],
            borough: None,
            expected: without_former_municipality,
            suffix_suburb: None,
        },
    ];
    for case in cases {
        execute(
            &pool,
            format!(
                "DELETE FROM {} WHERE municipality_code = {MUNICIPALITY_CODE}",
                get_full_districts_table()
            ),
        )
        .await;
        for (kind, name, polygon) in case.districts {
            execute(
                &pool,
                format!(
                    "INSERT INTO {} (municipality_code, kind, name, source, geog) \
                     VALUES ({MUNICIPALITY_CODE}, '{kind}', '{name}', 'test', ST_GeogFromText('{polygon}'))",
                    get_full_districts_table()
                ),
            )
            .await;
        }
        delete_boroughs(&pool).await;
        if let Some((name, polygon)) = case.borough {
            execute(
                &pool,
                format!(
                    "INSERT INTO {} (code, name, municipality_name, municipality_code, geog) VALUES ('TEST98776', \
                     '{name}', '{MUNICIPALITY}', '{MUNICIPALITY_CODE}', ST_GeogFromText('{polygon}'))",
                    get_full_boroughs_table()
                ),
            )
            .await;
        }
        let geojson = get_municipality_addresses_geojson(MUNICIPALITY_CODE)
            .await
            .unwrap();
        let find = |label: &str| {
            let features = geojson["features"].as_array().unwrap();
            features
                .iter()
                .map(|feature| &feature["properties"])
                .find(|properties| {
                    properties["combinee"] == true && properties["etiquette"] == label
                })
                .unwrap_or_else(|| panic!("{}: {label} is not combined", case.description))
        };
        let address = find("7");
        let mut properties = json!({});
        for key in case.expected.as_object().unwrap().keys() {
            properties[key] = address[key].clone();
        }
        assert_eq!(properties, case.expected, "{}", case.description);
        assert_eq!(
            find("7A")["ancienne_municipalite"].as_str(),
            case.suffix_suburb,
            "7A: {}",
            case.description
        );
    }

    cleanup(&pool).await;
}
