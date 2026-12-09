mod common;

// Links of the OSM streets to the sections of a split street (see `source_links`). Each test has its own
// municipality, deleted with its data before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_street_links_integration_tests

use backend::db::combined::completeness::refresh_completeness;
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::source_links::{get_section_ids, link_sources};
use backend::db::openstreetmap::connection::get_full_streets_table;
use backend::db::quebec_municipalities::connection::get_full_municipalities_table;
use backend::db::rqrr::connection::get_full_road_segments_table;
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};
use std::collections::HashSet;

const MUNICIPALITY: i32 = 98761;
/// Name without discriminator of the split street, in the RQRR and as OSM `name`
const STREET: &str = "Rue Principale";
/// (name, RQRR road segment id, OSM id, line) of each section of the split street, 6 km apart
const SECTIONS: [(&str, &str, &str, &str); 2] = [
    (
        "Rue Principale (Nord)",
        "test-98761-nord",
        "way/990000000011",
        "LINESTRING(-73.58 45.58, -73.57 45.58)",
    ),
    (
        "Rue Principale (Sud)",
        "test-98761-sud",
        "way/990000000012",
        "LINESTRING(-73.58 45.52, -73.57 45.52)",
    ),
];

/// Municipality of `test_get_section_ids`
const SECTION_IDS_MUNICIPALITY: i32 = 98787;

/// Delete the test municipality with its combined streets (and, by the cascading foreign key, their links),
/// OSM streets and RQRR road segments
async fn delete_data(pool: &Pool<Postgres>) {
    let queries = [
        format!(
            "DELETE FROM {} WHERE municipality_code = $1",
            get_full_combined_streets_table()
        ),
        format!(
            "DELETE FROM {} WHERE municipality_code = $1",
            get_full_streets_table()
        ),
        format!(
            "DELETE FROM {} WHERE municipality_code_gauche = $1",
            get_full_road_segments_table()
        ),
        format!(
            "DELETE FROM {} WHERE code_int = $1",
            get_full_municipalities_table()
        ),
    ];
    for query in queries {
        sqlx::query(&query)
            .bind(MUNICIPALITY)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Insert the OSM street of each section, on its RQRR road segment, with the name of the section as
/// `official_name`
async fn insert_osm_streets(pool: &Pool<Postgres>) {
    for (name, _, osm_id, line) in SECTIONS {
        let (element_type, element_id) = osm_id.split_once('/').unwrap();
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, official_name, geog) \
             VALUES ($1, $2, $3, $4, $5, $6, ST_GeogFromText($7))",
            get_full_streets_table()
        ))
        .bind(osm_id)
        .bind(element_type)
        .bind(element_id.parse::<i64>().unwrap())
        .bind(MUNICIPALITY)
        .bind(STREET)
        .bind(name)
        .bind(line)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Whether each section is in OSM, once the completeness of the combined streets is computed again
async fn sections_in_osm(pool: &Pool<Postgres>) -> Vec<bool> {
    refresh_completeness(MUNICIPALITY).await.unwrap();
    sqlx::query_scalar(&format!(
        "SELECT is_in_osm FROM {} WHERE municipality_code = $1 ORDER BY corrected",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_sections_stay_in_osm_after_a_download() {
    skip_if_no_integration_tests!();
    // The property registry of the test database is not the one of another server
    std::env::set_var("TEST_DB_PROPERTY_REGISTRY_REMOTE", "false");
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    for (name, segment_id, _, line) in SECTIONS {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, geog) \
             VALUES ($1, $2, $2, $3, $3, ST_GeogFromText($4))",
            get_full_road_segments_table()
        ))
        .bind(segment_id)
        .bind(MUNICIPALITY)
        .bind(STREET)
        .bind(line)
        .execute(&pool)
        .await
        .unwrap();
        // Section whose discriminator is to propose to the RQRR, on its RQRR road segment
        sqlx::query(&format!(
            "INSERT INTO {} (municipality_code, normalized, corrected, rqrr_name, is_in_rqrr, \
             proposed_rqrr_discriminator, rqrr_segment_ids) VALUES ($1, $2, $3, $4, true, true, $5)",
            get_full_combined_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(parse_street(name, MUNICIPALITY).unwrap().normalized)
        .bind(name)
        .bind(STREET)
        .bind(vec![segment_id])
        .execute(&pool)
        .await
        .unwrap();
    }
    insert_osm_streets(&pool).await;
    link_sources(MUNICIPALITY).await.unwrap();
    let linked = sections_in_osm(&pool).await;

    // A download deletes the OSM streets and inserts them again, with new ids in their table (see
    // `replace_osm_streets`)
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_streets_table()
    ))
    .bind(MUNICIPALITY)
    .execute(&pool)
    .await
    .unwrap();
    insert_osm_streets(&pool).await;
    let downloaded_again = sections_in_osm(&pool).await;

    delete_data(&pool).await;
    pool.close().await;
    assert_eq!(linked, vec![true, true], "linked");
    assert_eq!(downloaded_again, vec![true, true], "downloaded again");
}

/// Insert a combined street of `SECTION_IDS_MUNICIPALITY` and return its id
async fn insert_combined_street(
    pool: &Pool<Postgres>,
    name: &str,
    rqrr_name: &str,
    segment_ids: Option<Vec<&str>>,
) -> i32 {
    sqlx::query_scalar(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqrr_name, is_in_rqrr, rqrr_segment_ids) \
         VALUES ($1, $2, $3, $4, true, $5) RETURNING id",
        get_full_combined_streets_table()
    ))
    .bind(SECTION_IDS_MUNICIPALITY)
    .bind(
        parse_street(name, SECTION_IDS_MUNICIPALITY)
            .unwrap()
            .normalized,
    )
    .bind(name)
    .bind(rqrr_name)
    .bind(segment_ids)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_get_section_ids() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let delete_streets = format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    );
    let delete_municipality = format!(
        "DELETE FROM {} WHERE code_int = $1",
        get_full_municipalities_table()
    );
    for query in [&delete_streets, &delete_municipality] {
        sqlx::query(query)
            .bind(SECTION_IDS_MUNICIPALITY)
            .execute(&pool)
            .await
            .unwrap();
    }
    common::ensure_test_municipality_exists(&pool, SECTION_IDS_MUNICIPALITY)
        .await
        .unwrap();
    let without_sections = get_section_ids(SECTION_IDS_MUNICIPALITY).await.unwrap();
    // Two sections of the same RQRR street, then a street with one combined street
    let north = insert_combined_street(
        &pool,
        "Rue Principale (Nord)",
        STREET,
        Some(vec!["test-98787-nord"]),
    )
    .await;
    let south = insert_combined_street(
        &pool,
        "Rue Principale (Sud)",
        STREET,
        Some(vec!["test-98787-sud"]),
    )
    .await;
    insert_combined_street(&pool, "Rue des Érables", "Rue des Érables", None).await;
    let with_sections = get_section_ids(SECTION_IDS_MUNICIPALITY).await.unwrap();

    for query in [&delete_streets, &delete_municipality] {
        sqlx::query(query)
            .bind(SECTION_IDS_MUNICIPALITY)
            .execute(&pool)
            .await
            .unwrap();
    }
    pool.close().await;
    assert_eq!(without_sections, HashSet::new(), "without sections");
    assert_eq!(
        with_sections,
        HashSet::from([north, south]),
        "with sections"
    );
}
