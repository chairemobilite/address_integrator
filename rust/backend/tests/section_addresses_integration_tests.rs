mod common;

// Street name, in the address validation, of the RQA addresses of the sections of a split street whose
// discriminator is to propose to the RQRR: the sources of a matched address on each section. The test sections and
// RQA addresses are deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test section_addresses_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::matched_address_attributes::{
    get_matched_address_attributes, MatchedAddress,
};
use backend::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};

const MUNICIPALITY_CODE: i32 = 98757;
/// RQRR name of the split street, without discriminator
const STREET: &str = "Chemin Central";
/// Civic number of every test RQA address: the same one on each section
const CIVIC: i32 = 230;
/// (discriminator, RQRR road segment, RQA address on this segment) of each section whose discriminator the RQA
/// has not
const SECTIONS: [(&str, &str, &str); 2] = [
    (
        "Cap-aux-Meules",
        "section-test-segment-1",
        "section-test-rqa-1",
    ),
    (
        "Havre-aux-Maisons",
        "section-test-segment-2",
        "section-test-rqa-2",
    ),
];
/// Section whose discriminator the RQA has: its RQA address is on the road segment of the first section
const OWN_DISCRIMINATOR: &str = "Fatima";
const OWN_DISCRIMINATOR_RQA_ID: &str = "section-test-rqa-own-discriminator";
/// Section of road segments attached to the OSM street of another discriminator: the RQRR and the RQA have the
/// wrong one
const ATTACHED_DISCRIMINATOR: &str = "Grande-Entrée";
const WRONG_DISCRIMINATOR: &str = "Havre-Aubert";
const ATTACHED_SEGMENT_ID: &str = "section-test-segment-4";
const ATTACHED_RQA_ID: &str = "section-test-rqa-attached";
/// RQA address on a road segment of no section
const NO_SECTION_RQA_ID: &str = "section-test-rqa-no-section";

/// Delete the test sections and RQA addresses
async fn cleanup(pool: &Pool<Postgres>) {
    for table in [get_full_combined_streets_table(), get_full_rqa_table()] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(MUNICIPALITY_CODE)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Insert a section of the split street, with its names in the RQA and the RQRR
async fn insert_section(
    pool: &Pool<Postgres>,
    discriminator: &str,
    segment_id: &str,
    rqa_name: &str,
    rqrr_name: &str,
) {
    let corrected = format!("{STREET} ({discriminator})");
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, rqrr_name, discriminator, \
         proposed_rqrr_discriminator, rqrr_segment_ids) VALUES ($1, $2, $3, $4, $5, $6, true, $7)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY_CODE)
    .bind(
        parse_street(&corrected, MUNICIPALITY_CODE)
            .unwrap()
            .normalized,
    )
    .bind(&corrected)
    .bind(rqa_name)
    .bind(rqrr_name)
    .bind(discriminator)
    .bind(vec![segment_id])
    .execute(pool)
    .await
    .unwrap();
}

/// Insert a current RQA address at the test civic number
async fn insert_rqa_address(
    pool: &Pool<Postgres>,
    id: &str,
    segment_id: &str,
    discriminator: Option<&str>,
) {
    let name = match discriminator {
        Some(discriminator) => format!("{STREET} ({discriminator})"),
        None => STREET.to_string(),
    };
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, discriminant_odonyme, identifiant_reseau_routier, geog) \
         VALUES ($1, $2, $3, $4, $5, $6, ST_GeogFromText('POINT(-61.88 47.37)'))",
        get_full_rqa_table()
    ))
    .bind(id)
    .bind(MUNICIPALITY_CODE)
    .bind(CIVIC)
    .bind(name)
    .bind(discriminator)
    .bind(segment_id)
    .execute(pool)
    .await
    .unwrap();
}

/// Value of an attribute of a source row (see `SourceRow::attributes`)
fn attribute<'a>(attributes: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    attributes
        .as_array()?
        .iter()
        .find(|pair| pair[0] == key)
        .map(|pair| &pair[1])
}

#[tokio::test]
async fn test_matched_address_attributes_of_sections() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    cleanup(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY_CODE)
        .await
        .unwrap();
    for (discriminator, segment_id, rqa_id) in SECTIONS {
        insert_section(&pool, discriminator, segment_id, STREET, STREET).await;
        insert_rqa_address(&pool, rqa_id, segment_id, None).await;
    }
    insert_section(
        &pool,
        OWN_DISCRIMINATOR,
        "section-test-segment-3",
        &format!("{STREET} ({OWN_DISCRIMINATOR})"),
        STREET,
    )
    .await;
    insert_rqa_address(
        &pool,
        OWN_DISCRIMINATOR_RQA_ID,
        SECTIONS[0].1,
        Some(OWN_DISCRIMINATOR),
    )
    .await;
    let wrong_name = format!("{STREET} ({WRONG_DISCRIMINATOR})");
    insert_section(
        &pool,
        ATTACHED_DISCRIMINATOR,
        ATTACHED_SEGMENT_ID,
        &wrong_name,
        &wrong_name,
    )
    .await;
    insert_rqa_address(
        &pool,
        ATTACHED_RQA_ID,
        ATTACHED_SEGMENT_ID,
        Some(WRONG_DISCRIMINATOR),
    )
    .await;
    insert_rqa_address(&pool, NO_SECTION_RQA_ID, "section-test-no-section", None).await;

    // (description, street name of the matched address, expected discriminator of its combined street, expected
    // RQA address)
    let cases = [
        (
            "first section",
            format!("{STREET} ({})", SECTIONS[0].0),
            Some(SECTIONS[0].0),
            SECTIONS[0].2,
        ),
        (
            "second section",
            format!("{STREET} ({})", SECTIONS[1].0),
            Some(SECTIONS[1].0),
            SECTIONS[1].2,
        ),
        (
            "section with its discriminator in the RQA",
            format!("{STREET} ({OWN_DISCRIMINATOR})"),
            Some(OWN_DISCRIMINATOR),
            OWN_DISCRIMINATOR_RQA_ID,
        ),
        (
            "section whose discriminator is wrong in the RQRR and the RQA",
            format!("{STREET} ({ATTACHED_DISCRIMINATOR})"),
            Some(ATTACHED_DISCRIMINATOR),
            ATTACHED_RQA_ID,
        ),
        (
            "road segment of no section",
            STREET.to_string(),
            None,
            NO_SECTION_RQA_ID,
        ),
    ];
    for (description, name, discriminator, rqa_id) in cases {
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
        // The discriminator is a component of its own, not a part of the specific
        let street = sources
            .street
            .map(|street| (street.specific, street.discriminator));
        assert_eq!(
            street,
            discriminator.map(|discriminator| (
                Some("Central".to_string()),
                Some(discriminator.to_string())
            )),
            "{description}"
        );
        let rows_of = |source: &str, key: &str| -> Vec<serde_json::Value> {
            sources
                .rows
                .iter()
                .filter(|row| row.source == source)
                .filter_map(|row| attribute(&row.attributes, key).cloned())
                .collect()
        };
        assert_eq!(
            rows_of("combined", "corrected"),
            discriminator
                .map(|_| serde_json::json!(name))
                .into_iter()
                .collect::<Vec<_>>(),
            "{description}"
        );
        assert_eq!(
            rows_of("rqa", "identifiant_unique_adresse"),
            vec![serde_json::json!(rqa_id)],
            "{description}"
        );
    }

    cleanup(&pool).await;
}
