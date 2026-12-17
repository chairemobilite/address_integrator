mod common;

// Links of the OSM streets to the sections of a split street (see `source_links`). Each test has its own
// municipality, deleted with its data before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_street_links_integration_tests

use backend::db::combined::completeness::refresh_completeness;
use backend::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
};
use backend::db::combined::source_links::{get_section_ids, link_sources};
use backend::db::openstreetmap::connection::{get_full_addresses_table, get_full_streets_table};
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
            "INSERT INTO {} (municipality_code, normalized, discriminator, corrected, rqrr_name, is_in_rqrr, \
             proposed_rqrr_discriminator, rqrr_segment_ids) VALUES ($1, $2, $3, $4, $5, true, true, $6)",
            get_full_combined_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(parse_street(name, MUNICIPALITY).unwrap().normalized)
        .bind(parse_street(name, MUNICIPALITY).unwrap().discriminator)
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
        "INSERT INTO {} (municipality_code, normalized, discriminator, corrected, rqrr_name, is_in_rqrr, \
         rqrr_segment_ids) VALUES ($1, $2, $3, $4, $5, true, $6) RETURNING id",
        get_full_combined_streets_table()
    ))
    .bind(SECTION_IDS_MUNICIPALITY)
    .bind(
        parse_street(name, SECTION_IDS_MUNICIPALITY)
            .unwrap()
            .normalized,
    )
    .bind(
        parse_street(name, SECTION_IDS_MUNICIPALITY)
            .unwrap()
            .discriminator,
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

/// Municipality of `test_addresses_are_linked_to_the_section_of_their_side`
const SIDES_MUNICIPALITY: i32 = 98789;

#[tokio::test]
async fn test_addresses_are_linked_to_the_section_of_their_side() {
    skip_if_no_integration_tests!();
    std::env::set_var("TEST_DB_PROPERTY_REGISTRY_REMOTE", "false");
    let pool = common::create_test_pool().await;
    let delete = async || {
        for (table, column) in [
            (get_full_combined_streets_table(), "municipality_code"),
            (get_full_addresses_table(), "municipality_code"),
            (get_full_road_segments_table(), "municipality_code_gauche"),
            (get_full_municipalities_table(), "code_int"),
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
                .bind(SIDES_MUNICIPALITY)
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    delete().await;
    common::ensure_test_municipality_exists(&pool, SIDES_MUNICIPALITY)
        .await
        .unwrap();
    // Drawn eastwards: its left side is the north one
    let (north, south) = ("Rue des Rives (Nord)", "Rue des Rives (Sud)");
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
         municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, geog) \
         VALUES ('test-98789-sides', $1, $1, $2, $3, ST_GeogFromText('LINESTRING(-73.58 45.58, -73.57 45.58)'))",
        get_full_road_segments_table()
    ))
    .bind(SIDES_MUNICIPALITY)
    .bind(north)
    .bind(south)
    .execute(&pool)
    .await
    .unwrap();
    let mut section_ids = Vec::new();
    for name in [north, south] {
        let id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (municipality_code, normalized, discriminator, corrected, rqrr_name, is_in_rqrr) \
             VALUES ($1, $2, $3, $4, $4, true) RETURNING id",
            get_full_combined_streets_table()
        ))
        .bind(SIDES_MUNICIPALITY)
        .bind(parse_street(name, SIDES_MUNICIPALITY).unwrap().normalized)
        .bind(parse_street(name, SIDES_MUNICIPALITY).unwrap().discriminator)
        .bind(name)
        .fetch_one(&pool)
        .await
        .unwrap();
        section_ids.push(id);
    }
    // About 30 m from the road segment, on each side
    let mut address_ids = Vec::new();
    for (element_id, latitude) in [(990000000041_i64, 45.58027), (990000000042, 45.57973)] {
        let id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, housenumber, street, geog) \
             VALUES ('node/' || $1, 'node', $1, $2, '10', 'Rue des Rives', \
             ST_SetSRID(ST_MakePoint(-73.575, $3), 4326)::geography) RETURNING id",
            get_full_addresses_table()
        ))
        .bind(element_id)
        .bind(SIDES_MUNICIPALITY)
        .bind(latitude)
        .fetch_one(&pool)
        .await
        .unwrap();
        address_ids.push(id.to_string());
    }
    let doubtful = link_sources(SIDES_MUNICIPALITY).await.unwrap();
    let mut links: Vec<(String, i32)> = sqlx::query_as(&format!(
        "SELECT source_id, combined_street_id FROM {} WHERE source = 'osm' AND combined_street_id = ANY($1)",
        get_full_combined_street_source_links_table()
    ))
    .bind(&section_ids)
    .fetch_all(&pool)
    .await
    .unwrap();
    links.sort();
    delete().await;
    pool.close().await;

    assert!(doubtful.is_empty(), "{doubtful:?}");
    let mut expected: Vec<(String, i32)> = address_ids.into_iter().zip(section_ids).collect();
    expected.sort();
    assert_eq!(links, expected);
}

/// Municipality of `test_osm_streets_are_linked_to_the_section_of_their_official_name`
const MEETING_MUNICIPALITY: i32 = 98727;

#[tokio::test]
async fn test_osm_streets_are_linked_to_the_section_of_their_official_name() {
    skip_if_no_integration_tests!();
    std::env::set_var("TEST_DB_PROPERTY_REGISTRY_REMOTE", "false");
    let pool = common::create_test_pool().await;
    let delete = async || {
        for (table, column) in [
            (get_full_combined_streets_table(), "municipality_code"),
            (get_full_streets_table(), "municipality_code"),
            (get_full_road_segments_table(), "municipality_code_gauche"),
            (get_full_municipalities_table(), "code_int"),
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
                .bind(MEETING_MUNICIPALITY)
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    delete().await;
    common::ensure_test_municipality_exists(&pool, MEETING_MUNICIPALITY)
        .await
        .unwrap();
    // (name, RQRR road segment id, OSM element id, line) of two sections meeting at -73.57: the OSM street of
    // each one touches the RQRR road segment of the other
    let sections = [
        (
            "Rue du Pont (Est)",
            "test-98727-est",
            990000000052_i64,
            "LINESTRING(-73.57 45.58, -73.56 45.58)",
        ),
        (
            "Rue du Pont (Ouest)",
            "test-98727-ouest",
            990000000051,
            "LINESTRING(-73.58 45.58, -73.57 45.58)",
        ),
    ];
    let mut expected = Vec::new();
    for (name, segment_id, element_id, line) in sections {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, geog) \
             VALUES ($1, $2, $2, 'Rue du Pont', 'Rue du Pont', ST_GeogFromText($3))",
            get_full_road_segments_table()
        ))
        .bind(segment_id)
        .bind(MEETING_MUNICIPALITY)
        .bind(line)
        .execute(&pool)
        .await
        .unwrap();
        let id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (municipality_code, normalized, discriminator, corrected, rqrr_name, is_in_rqrr, \
             proposed_rqrr_discriminator, rqrr_segment_ids) \
             VALUES ($1, $2, $3, $4, 'Rue du Pont', true, true, $5) RETURNING id",
            get_full_combined_streets_table()
        ))
        .bind(MEETING_MUNICIPALITY)
        .bind(parse_street(name, MEETING_MUNICIPALITY).unwrap().normalized)
        .bind(parse_street(name, MEETING_MUNICIPALITY).unwrap().discriminator)
        .bind(name)
        .bind(vec![segment_id])
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, official_name, geog) \
             VALUES ('way/' || $1, 'way', $1, $2, 'Rue du Pont', $3, ST_GeogFromText($4))",
            get_full_streets_table()
        ))
        .bind(element_id)
        .bind(MEETING_MUNICIPALITY)
        .bind(name)
        .bind(line)
        .execute(&pool)
        .await
        .unwrap();
        expected.push((format!("way/{element_id}"), id));
    }
    // The western OSM street was linked to the eastern section, e.g. before the western one existed
    sqlx::query(&format!(
        "INSERT INTO {} (source, source_id, source_street_name, combined_street_id, distance_m, method) \
         VALUES ('osm_street', $1, 'Rue du Pont', $2, 0, 'auto')",
        get_full_combined_street_source_links_table()
    ))
    .bind(&expected[1].0)
    .bind(expected[0].1)
    .execute(&pool)
    .await
    .unwrap();

    let doubtful = link_sources(MEETING_MUNICIPALITY).await.unwrap();
    let mut links: Vec<(String, i32)> = sqlx::query_as(&format!(
        "SELECT source_id, combined_street_id FROM {} WHERE source = 'osm_street' AND combined_street_id = ANY($1)",
        get_full_combined_street_source_links_table()
    ))
    .bind(expected.iter().map(|(_, id)| *id).collect::<Vec<i32>>())
    .fetch_all(&pool)
    .await
    .unwrap();
    links.sort();
    delete().await;
    pool.close().await;

    assert!(doubtful.is_empty(), "{doubtful:?}");
    expected.sort();
    assert_eq!(links, expected);
}
