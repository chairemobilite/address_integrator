mod common;

// OSM addresses among the sources of an address on a section of a street in sections, whose `addr:street` has no
// discriminator: those with its civic number on its section (their closest OSM street), or with the discriminator
// of the corrected name of its combined street or a Canada Post municipality name of its RQA postal code as
// `addr:city`, not the one of another address with the same civic number on another section. The test combined
// street, RQA address, OSM streets and addresses and postal code are deleted before and after each case. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_section_rows_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress,
};
use backend::db::dgeq::connection::get_full_postal_codes_table;
use backend::db::openstreetmap::connection::{
    get_full_addresses_table as get_full_osm_addresses_table,
    get_full_streets_table as get_full_osm_streets_table,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98769;
/// Name of the street in OSM, without discriminator
const STREET: &str = "Chemin Central";
/// Discriminator of the section of the address
const SECTION: &str = "Cap-aux-Meules";
/// Discriminator of the other section of the street
const OTHER_SECTION: &str = "Havre-aux-Maisons";
/// Canada Post municipality name of the postal code of the RQA address
const POSTAL_CITY: &str = "L'Étang-du-Nord";
const CIVIC: i32 = 230;
/// Postal code of the RQA address, of the Canada Post municipality `POSTAL_CITY`
const POSTAL_CODE: &str = "G9Z9Z9";
/// `no_sequence` of the test postal code
const POSTAL_CODE_SEQUENCE: i32 = 987690001;
/// OSM streets of the two sections, 7 km apart: (OSM id, element id, section, line)
const OSM_STREETS: [(&str, i64, &str, &str); 2] = [
    (
        "way/987690001",
        987690001,
        SECTION,
        "LINESTRING(-61.501 47.5, -61.499 47.5)",
    ),
    (
        "way/987690002",
        987690002,
        OTHER_SECTION,
        "LINESTRING(-61.401 47.5, -61.399 47.5)",
    ),
];
/// OSM addresses with the civic number: (OSM id, element id, `addr:city`, point)
const OSM_ADDRESSES: [(&str, i64, Option<&str>, &str); 4] = [
    // On the section of the address
    ("node/987690011", 987690011, None, "POINT(-61.5 47.5001)"),
    // On the other section, with its discriminator: another address
    (
        "node/987690012",
        987690012,
        Some(OTHER_SECTION),
        "POINT(-61.4 47.5001)",
    ),
    // On the other section, in the Canada Post municipality of the address
    (
        "node/987690013",
        987690013,
        Some(POSTAL_CITY),
        "POINT(-61.4 47.5002)",
    ),
    // On the other section, with the discriminator of the section of the address
    (
        "node/987690014",
        987690014,
        Some(SECTION),
        "POINT(-61.4 47.5003)",
    ),
];

/// Delete the test combined street, RQA address, OSM streets and addresses, and postal code
async fn cleanup(pool: &Pool<Postgres>) {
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
    sqlx::query(&format!(
        "DELETE FROM {} WHERE no_sequence = $1",
        get_full_postal_codes_table()
    ))
    .bind(POSTAL_CODE_SEQUENCE)
    .execute(pool)
    .await
    .unwrap();
}

/// Insert the test combined street, RQA address, postal code, OSM streets and addresses, the RQA street name being
/// `name` and the corrected name of the combined street `corrected`
async fn insert_section(pool: &Pool<Postgres>, name: &str, corrected: &str) {
    common::ensure_test_municipality_exists(pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, discriminator, is_complete) \
         VALUES ($1, $2, $3, $4, $5, true)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(parse_street(corrected, MUNICIPALITY_CODE).unwrap().normalized)
    .bind(corrected)
    .bind(name)
    .bind(SECTION)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, discriminant_odonyme, code_postal, geog) \
         VALUES ('osm-section-rows-test', $1, $2, $3, $4, $5, ST_GeogFromText('POINT(-61.5 47.5001)'))",
        get_full_rqa_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(CIVIC)
    .bind(name)
    .bind(SECTION)
    .bind(POSTAL_CODE)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (no_sequence, postal_code, municipality_name_postal) VALUES ($1, $2, $3)",
        get_full_postal_codes_table()
    ))
    .bind(POSTAL_CODE_SEQUENCE)
    .bind(POSTAL_CODE)
    .bind(POSTAL_CITY)
    .execute(pool)
    .await
    .unwrap();
    for (osm_id, element_id, section, line) in OSM_STREETS {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, highway, name, official_name, \
             municipality_code, geog) \
             VALUES ($1, 'way', $2, 'residential', $3, $4, $5, ST_GeogFromText($6))",
            get_full_osm_streets_table()
        ))
        .bind(osm_id)
        .bind(element_id)
        .bind(STREET)
        .bind(format!("{STREET} ({section})"))
        .bind(MUNICIPALITY_CODE)
        .bind(line)
        .execute(pool)
        .await
        .unwrap();
    }
    for (osm_id, element_id, city, point) in OSM_ADDRESSES {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, city, \
             municipality_code, geog) VALUES ($1, 'node', $2, $3, $4, $5, $6, ST_GeogFromText($7))",
            get_full_osm_addresses_table()
        ))
        .bind(osm_id)
        .bind(element_id)
        .bind(CIVIC.to_string())
        .bind(STREET)
        .bind(city)
        .bind(MUNICIPALITY_CODE)
        .bind(point)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn test_osm_rows_of_the_section() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let name = format!("{STREET} ({SECTION})");
    // (case, corrected name of the combined street, expected OSM ids among the sources)
    let cases = [
        (
            "corrected name with the discriminator",
            name.clone(),
            vec!["node/987690011", "node/987690013", "node/987690014"],
        ),
        (
            "corrected name without the discriminator of the RQA: the municipality is the addr:city",
            STREET.to_string(),
            vec!["node/987690011", "node/987690013"],
        ),
    ];
    for (label, corrected, expected) in cases {
        cleanup(&pool).await;
        insert_section(&pool, &name, &corrected).await;

        let sources = get_matched_address_attributes(&MatchedAddress {
            id_provinc: None,
            id_provinc_meme_adresse: None,
            code: MUNICIPALITY_CODE,
            numero: CIVIC,
            odonyme: name.clone(),
            combinee: true,
            odonyme_rqa: None,
            odonyme_section: None,
            osm_id: None,
        })
        .await
        .unwrap();
        let mut osm_ids: Vec<Value> = sources
            .rows
            .iter()
            .filter(|row| row.source == "osm")
            .filter_map(|row| {
                row.attributes
                    .as_array()?
                    .iter()
                    .find(|attribute| attribute[0] == "osm_id")
                    .map(|attribute| attribute[1].clone())
            })
            .collect();
        osm_ids.sort_by_key(|id| id.as_str().map(String::from));
        let expected: Vec<Value> = expected.into_iter().map(|id| json!(id)).collect();
        assert_eq!(osm_ids, expected, "{label}");
    }

    cleanup(&pool).await;
}
