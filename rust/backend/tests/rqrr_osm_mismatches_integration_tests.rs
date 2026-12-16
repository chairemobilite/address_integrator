mod common;

// RQRR road segments and OSM streets differing from the other source (see `get_osm_mismatches`) in a municipality
// without report. The test has its own municipality, deleted with its data before and after each case. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqrr_osm_mismatches_integration_tests

use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::combined::discriminated_names::get_discriminated_names;
use backend::db::openstreetmap::connection::{get_full_places_table, get_full_streets_table};
use backend::db::openstreetmap::name_fixes::get_name_fixes;
use backend::db::quebec_municipalities::connection::get_full_municipalities_table;
use backend::db::quebec_odonyms::connection::get_full_official_table;
use backend::db::rqrr::connection::get_full_road_segments_table;
use backend::db::rqrr::osm_mismatch_reason::{
    get_osm_mismatch_reasons, OsmMismatchKind, OsmMismatchReason, StreetSource,
};
use backend::db::rqrr::osm_mismatches::{get_osm_mismatched_streets, get_osm_mismatches};
use backend::db::rqrr::queries::{get_place_names_in_osm, get_place_normalizeds};
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};

const MUNICIPALITY: i32 = 98781;
/// RQRR classification of a street: a segment without classification is not compared (see
/// `is_excluded_sql`)
const STREET_CLASSIFICATION: &str = "Locale";
const RQRR_NAME: &str = "Rue des Oeillets";
/// Line of the RQRR road segment and of the OSM street
const LINE: &str = "LINESTRING(-73.58 45.58, -73.57 45.58)";

/// Delete the test municipality with its combined streets, OSM streets and RQRR road segments
async fn delete_data(pool: &Pool<Postgres>) {
    let tables = [
        (get_full_road_segments_table(), "municipality_code_gauche"),
        (get_full_streets_table(), "municipality_code"),
        (get_full_combined_streets_table(), "municipality_code"),
        (get_full_official_table(), "code_int"),
        (get_full_municipalities_table(), "code_int"),
    ];
    for (table, municipality_column) in tables {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE {municipality_column} = $1"
        ))
        .bind(MUNICIPALITY)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Insert the RQRR road segment named `RQRR_NAME`, its combined street with the corrected name and an OSM street
/// along it with the OSM name
/// Returns the ids of the RQRR road segment and of the OSM street
async fn insert_data(pool: &Pool<Postgres>, corrected: &str, osm_name: &str) -> (i32, i32) {
    common::ensure_test_municipality_exists(pool, MUNICIPALITY)
        .await
        .unwrap();
    let rqrr_id: i32 = sqlx::query_scalar(&format!(
        "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
         municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
         classification_routiere, geog) \
         VALUES ('test-98781-street', $1, $1, $2, $2, $3, ST_GeogFromText($4)) RETURNING id",
        get_full_road_segments_table()
    ))
    .bind(MUNICIPALITY)
    .bind(RQRR_NAME)
    .bind(STREET_CLASSIFICATION)
    .bind(LINE)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "INSERT INTO {} (municipality_code, normalized, corrected, rqrr_name) VALUES ($1, $2, $3, $4)",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY)
    .bind(parse_street(corrected, MUNICIPALITY).unwrap().normalized)
    .bind(corrected)
    .bind(RQRR_NAME)
    .execute(pool)
    .await
    .unwrap();
    let osm_id: i32 = sqlx::query_scalar(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
         VALUES ('way/990000000031', 'way', 990000000031, $1, $2, ST_GeogFromText($3)) RETURNING id",
        get_full_streets_table()
    ))
    .bind(MUNICIPALITY)
    .bind(osm_name)
    .bind(LINE)
    .fetch_one(pool)
    .await
    .unwrap();
    (rqrr_id, osm_id)
}

#[tokio::test]
async fn test_get_osm_mismatches_without_report() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let cases = [
        ("OSM name of the RQRR name", RQRR_NAME, RQRR_NAME, false),
        (
            "OSM name of another street",
            RQRR_NAME,
            "Rue des Lilas",
            true,
        ),
        // The RQRR name is compared with the spelling of the corrected name of its combined street
        (
            "OSM name spelled as the RQRR name, not as the corrected name",
            "Rue des Œillets",
            RQRR_NAME,
            true,
        ),
        (
            "OSM name spelled as the corrected name",
            "Rue des Œillets",
            "Rue des Œillets",
            false,
        ),
        (
            "corrected name with other words than the RQRR name: the RQRR name is compared",
            "Rue des Lilas",
            RQRR_NAME,
            false,
        ),
    ];
    for (description, corrected, osm_name, differ) in cases {
        delete_data(&pool).await;
        let (rqrr_id, osm_id) = insert_data(&pool, corrected, osm_name).await;
        let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
        delete_data(&pool).await;
        let expected = if differ {
            (vec![rqrr_id], vec![osm_id])
        } else {
            (vec![], vec![])
        };
        assert_eq!(
            (mismatches.rqrr_ids, mismatches.osm_ids),
            expected,
            "{description}"
        );
    }
}

/// A RQRR road segment whose end date (`date_fin`) is past is no longer in the RQRR: it is not compared, and the
/// OSM street of its name along it differs. A segment ending later is compared until then.
#[tokio::test]
async fn test_get_osm_mismatches_of_an_ended_segment() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let cases = [
        ("past end date", "now() - interval '1 day'", true),
        ("future end date", "now() + interval '1 day'", false),
    ];
    for (description, date_fin_sql, is_ended) in cases {
        delete_data(&pool).await;
        let (rqrr_id, osm_id) = insert_data(&pool, RQRR_NAME, RQRR_NAME).await;
        sqlx::query(&format!(
            "UPDATE {} SET date_fin = {date_fin_sql} WHERE id = $1",
            get_full_road_segments_table()
        ))
        .bind(rqrr_id)
        .execute(&pool)
        .await
        .unwrap();
        let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
        delete_data(&pool).await;
        let expected = if is_ended {
            (vec![], vec![osm_id])
        } else {
            (vec![], vec![])
        };
        assert_eq!(
            (mismatches.rqrr_ids, mismatches.osm_ids),
            expected,
            "{description}"
        );
    }
}

/// Line of `LINE` continued farther east, as an OSM street of a street longer than in the RQRR
const LONGER_LINE: &str = "LINESTRING(-73.58 45.58, -73.565 45.58)";

/// OSM street longer than the RQRR road segment of its name: the segment is within the tolerance of the OSM
/// street, and differs with it, by the part of the OSM street it does not cover
#[tokio::test]
async fn test_get_osm_mismatches_of_a_segment_along_a_longer_osm_street() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    let (rqrr_id, osm_id) = insert_data(&pool, RQRR_NAME, RQRR_NAME).await;
    sqlx::query(&format!(
        "UPDATE {} SET geog = ST_GeogFromText($2) WHERE id = $1",
        get_full_streets_table()
    ))
    .bind(osm_id)
    .bind(LONGER_LINE)
    .execute(&pool)
    .await
    .unwrap();
    // Odonymie Québec odonym of the street, and one of another street
    sqlx::query(&format!(
        "INSERT INTO {} (id, code_int, name, generic_part, specific_part) VALUES \
         (990000031, $1, 'Oeillets, Rue des', 'Rue des', 'Oeillets'), \
         (990000032, $1, 'Lilas, Rue des', 'Rue des', 'Lilas')",
        get_full_official_table()
    ))
    .bind(MUNICIPALITY)
    .execute(&pool)
    .await
    .unwrap();
    let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
    let rqrr_reasons = get_osm_mismatch_reasons(StreetSource::Rqrr, rqrr_id)
        .await
        .unwrap();
    let osm_reasons = get_osm_mismatch_reasons(StreetSource::Osm, osm_id)
        .await
        .unwrap();
    delete_data(&pool).await;
    assert_eq!(
        (mismatches.rqrr_ids, mismatches.osm_ids),
        (vec![rqrr_id], vec![osm_id])
    );
    let kinds = |reasons: &[OsmMismatchReason]| {
        reasons.iter().map(|reason| reason.kind).collect::<Vec<_>>()
    };
    assert_eq!(kinds(&rqrr_reasons), [OsmMismatchKind::OtherGeometry]);
    assert_eq!(kinds(&osm_reasons), [OsmMismatchKind::Geometry]);
    // Same part of the OSM street, seen from each source
    assert_eq!(rqrr_reasons[0].outside_meters, Some(0.0));
    assert!(osm_reasons[0].outside_meters.unwrap() > 300.0);
    assert_eq!(
        rqrr_reasons[0].other_outside_meters,
        osm_reasons[0].outside_meters
    );
    for reasons in [&rqrr_reasons, &osm_reasons] {
        let odonyms: Vec<&str> = reasons[0]
            .qo_streets
            .iter()
            .map(|odonym| odonym.original.as_str())
            .collect();
        assert_eq!(odonyms, [RQRR_NAME]);
    }
}

/// RQRR road segment shorter than the tolerance of the comparison (about 8 m): every OSM street within the
/// tolerance covers it entirely
const SHORT_LINE: &str = "LINESTRING(-73.58 45.58, -73.5799 45.58)";
/// OSM street crossing the short segment at its start
const CROSSING_LINE: &str = "LINESTRING(-73.58 45.578, -73.58 45.582)";
const OFFICIAL_NAME: &str = "Boulevard des Tests (Ouest)";

#[tokio::test]
async fn test_get_osm_mismatch_reasons_of_a_short_segment() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    let rqrr_id: i32 = sqlx::query_scalar(&format!(
        "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
         municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
         classification_routiere, geog) \
         VALUES ('test-98781-short', $1, $1, $2, $2, $3, ST_GeogFromText($4)) RETURNING id",
        get_full_road_segments_table()
    ))
    .bind(MUNICIPALITY)
    .bind(RQRR_NAME)
    .bind(STREET_CLASSIFICATION)
    .bind(SHORT_LINE)
    .fetch_one(&pool)
    .await
    .unwrap();
    // The crossing street first, the order of the rows deciding between equal coverages otherwise
    let osm_streets = [
        (990000000032_i64, "Rue des Lilas", None, CROSSING_LINE),
        (990000000033, RQRR_NAME, Some(OFFICIAL_NAME), SHORT_LINE),
    ];
    for (element_id, name, official_name, line) in osm_streets {
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, official_name, geog) \
             VALUES ('way/' || $1, 'way', $1, $2, $3, $4, ST_GeogFromText($5))",
            get_full_streets_table()
        ))
        .bind(element_id)
        .bind(MUNICIPALITY)
        .bind(name)
        .bind(official_name)
        .bind(line)
        .execute(&pool)
        .await
        .unwrap();
    }
    let reasons = get_osm_mismatch_reasons(StreetSource::Rqrr, rqrr_id)
        .await
        .unwrap();
    delete_data(&pool).await;
    // The street along the segment, not the crossing one, whose official_name differs from the RQRR
    let found: Vec<_> = reasons
        .iter()
        .map(|reason| {
            (
                reason.name.as_str(),
                reason.other_name.as_deref(),
                reason.is_official_name,
                reason.other_is_official_name,
            )
        })
        .collect();
    assert_eq!(found, [(RQRR_NAME, Some(OFFICIAL_NAME), false, true)]);
}

/// OSM id of the test place
const PLACE_OSM_ID: &str = "way/990000000040";
const PLACE_NAME: &str = "Île des Essais";
/// Island around the start of `SHORT_LINE`
const ISLAND: &str =
    "POLYGON((-73.581 45.579, -73.579 45.579, -73.579 45.581, -73.581 45.581, -73.581 45.579))";

#[tokio::test]
async fn test_osm_mismatches_of_a_place_segment() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    // (description, virtual segment, OSM place name, differs, reason other name)
    let cases = [
        (
            "virtual segment inside the OSM place of its name",
            true,
            Some(PLACE_NAME),
            false,
            None,
        ),
        ("virtual segment without OSM place", true, None, true, None),
        (
            "virtual segment inside an OSM place of another name",
            true,
            Some("Île Voisine"),
            true,
            Some("Île Voisine"),
        ),
        // Without OSM street of its name, a street segment differs, whatever the places
        (
            "segment with a road, compared with the OSM streets",
            false,
            Some(PLACE_NAME),
            true,
            None,
        ),
    ];
    for (description, is_virtual, place_name, differs, other_name) in cases {
        delete_data(&pool).await;
        delete_place(&pool).await;
        common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
            .await
            .unwrap();
        let rqrr_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             classification_routiere, caracteristique_route, geog) \
             VALUES ('test-98781-place', $1, $1, $2, $2, $3, $4, ST_GeogFromText($5)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(MUNICIPALITY)
        .bind(PLACE_NAME)
        .bind(STREET_CLASSIFICATION)
        .bind(is_virtual.then_some("Virtuel"))
        .bind(SHORT_LINE)
        .fetch_one(&pool)
        .await
        .unwrap();
        if let Some(place_name) = place_name {
            sqlx::query(&format!(
                "INSERT INTO {} (osm_id, element_type, element_id, name, kind, geog) \
                 VALUES ($1, 'way', 990000000040, $2, 'place=islet', ST_GeogFromText($3))",
                get_full_places_table()
            ))
            .bind(PLACE_OSM_ID)
            .bind(place_name)
            .bind(ISLAND)
            .execute(&pool)
            .await
            .unwrap();
        }
        let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
        let reasons = get_osm_mismatch_reasons(StreetSource::Rqrr, rqrr_id)
            .await
            .unwrap();
        let place_count = get_place_normalizeds(MUNICIPALITY).await.unwrap().len();
        let names_in_osm = get_place_names_in_osm(MUNICIPALITY).await.unwrap();
        delete_data(&pool).await;
        delete_place(&pool).await;
        // A place is a RQRR name on a virtual segment; its OSM name is the OSM place of its name
        assert_eq!(place_count, usize::from(is_virtual), "{description}");
        let expected_in_osm: Vec<&str> = if is_virtual && !differs {
            vec![PLACE_NAME]
        } else {
            vec![]
        };
        assert_eq!(names_in_osm, expected_in_osm, "{description}");
        let expected_ids = if differs { vec![rqrr_id] } else { vec![] };
        assert_eq!(mismatches.rqrr_ids, expected_ids, "{description}");
        let found: Vec<_> = reasons
            .iter()
            .map(|reason| (reason.is_place, reason.other_name.as_deref()))
            .collect();
        let expected_reasons = match (differs, is_virtual) {
            (false, _) => vec![],
            (true, true) => vec![(true, other_name)],
            (true, false) => vec![(false, None)],
        };
        assert_eq!(found, expected_reasons, "{description}");
    }
}

/// Delete the test OSM place
async fn delete_place(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE osm_id = $1",
        get_full_places_table()
    ))
    .bind(PLACE_OSM_ID)
    .execute(pool)
    .await
    .unwrap();
}

/// RQRR name with its discriminator before the orientation, as the RQRR writes it
const RQRR_NAME_WITH_DISCRIMINATOR: &str = "Boulevard des Essais (Secteur Nord) Ouest";
const DISCRIMINATOR: &str = "Secteur Nord";
/// `RQRR_NAME_WITH_DISCRIMINATOR` with its discriminator last, as in the OSM `official_name`
const NAME_WITH_DISCRIMINATOR_LAST: &str = "Boulevard des Essais Ouest (Secteur Nord)";

#[tokio::test]
async fn test_osm_mismatches_of_a_discriminator_before_the_orientation() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    // (description, OSM official_name, differs)
    let cases = [
        (
            "official_name with the discriminator last",
            Some(NAME_WITH_DISCRIMINATOR_LAST),
            false,
        ),
        ("no official_name", None, true),
    ];
    for (description, official_name, differs) in cases {
        delete_data(&pool).await;
        common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
            .await
            .unwrap();
        let rqrr_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             discriminant_odonyme_gauche, discriminant_odonyme_droite, classification_routiere, geog) \
             VALUES ('test-98781-discriminator', $1, $1, $2, $2, $3, $3, $4, ST_GeogFromText($5)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(MUNICIPALITY)
        .bind(RQRR_NAME_WITH_DISCRIMINATOR)
        .bind(DISCRIMINATOR)
        .bind(STREET_CLASSIFICATION)
        .bind(LINE)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, official_name, geog) \
             VALUES ('way/990000000032', 'way', 990000000032, $1, 'Boulevard des Essais Ouest', $2, \
             ST_GeogFromText($3))",
            get_full_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(official_name)
        .bind(LINE)
        .execute(&pool)
        .await
        .unwrap();
        let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
        let streets = get_osm_mismatched_streets(MUNICIPALITY).await.unwrap();
        let reasons = get_osm_mismatch_reasons(StreetSource::Rqrr, rqrr_id)
            .await
            .unwrap();
        delete_data(&pool).await;
        let expected_ids = if differs { vec![rqrr_id] } else { vec![] };
        assert_eq!(mismatches.rqrr_ids, expected_ids, "{description}");
        // The OSM street without `official_name` misses the discriminator of the RQRR street
        let key_of = |source: &str| {
            let street = streets.iter().find(|street| street.source == source);
            street.map(|street| street.key.clone())
        };
        let discriminated_keys: Vec<_> = streets
            .iter()
            .filter_map(|street| street.discriminated_key.clone())
            .collect();
        let expected_keys: Vec<String> = key_of("rqrr").into_iter().collect();
        assert_eq!(discriminated_keys, expected_keys, "{description}");
        assert_eq!(key_of("osm").is_some(), differs, "{description}");
        let names: Vec<_> = reasons.iter().map(|reason| reason.name.as_str()).collect();
        let expected_names = if differs {
            vec![NAME_WITH_DISCRIMINATOR_LAST]
        } else {
            vec![]
        };
        assert_eq!(names, expected_names, "{description}");
    }
}

#[tokio::test]
async fn test_osm_mismatches_of_a_discriminator_per_side() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let (north, south) = (
        "Boulevard des Essais (Secteur Nord)",
        "Boulevard des Essais (Secteur Sud)",
    );
    // The RQRR road segment has the north discriminator on its left side and the south one on its right side
    let cases = [
        {
            let description = "official_name of each side";
            (description, None, Some(north), Some(south), false, false)
        },
        {
            let description = "sides of an OSM way drawn the other way";
            (description, None, Some(south), Some(north), false, false)
        },
        {
            let description = "official_name of one side for both";
            (description, Some(north), None, None, true, false)
        },
        {
            let description = "official_name of one side only";
            (description, None, Some(north), None, true, true)
        },
        ("no official_name", None, None, None, true, true),
    ];
    for (description, official_name, left, right, rqrr_differs, osm_differs) in cases {
        delete_data(&pool).await;
        common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
            .await
            .unwrap();
        let rqrr_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             discriminant_odonyme_gauche, discriminant_odonyme_droite, classification_routiere, geog) \
             VALUES ('test-98781-sides', $1, $1, $2, $3, 'Secteur Nord', 'Secteur Sud', $4, \
             ST_GeogFromText($5)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(MUNICIPALITY)
        .bind(north)
        .bind(south)
        .bind(STREET_CLASSIFICATION)
        .bind(LINE)
        .fetch_one(&pool)
        .await
        .unwrap();
        let osm_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, official_name, \
             official_name_left, official_name_right, geog) \
             VALUES ('way/990000000033', 'way', 990000000033, $1, 'Boulevard des Essais', $2, $3, $4, \
             ST_GeogFromText($5)) RETURNING id",
            get_full_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(official_name)
        .bind(left)
        .bind(right)
        .bind(LINE)
        .fetch_one(&pool)
        .await
        .unwrap();
        let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
        delete_data(&pool).await;
        let expected = |differs: bool, id: i32| if differs { vec![id] } else { vec![] };
        assert_eq!(
            (mismatches.rqrr_ids, mismatches.osm_ids),
            (
                expected(rqrr_differs, rqrr_id),
                expected(osm_differs, osm_id)
            ),
            "{description}"
        );
    }
}

#[tokio::test]
async fn test_get_name_fixes_of_a_discriminator_per_side() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let (north, south) = (
        "Boulevard des Essais (Secteur Nord)",
        "Boulevard des Essais (Secteur Sud)",
    );
    // The RQRR road segment, drawn eastwards along `LINE`, has the north discriminator on its left side
    let cases = [
        {
            let description = "way drawn as the road segment";
            (description, LINE, north, south, false)
        },
        {
            let description = "way drawn the other way";
            let line = "LINESTRING(-73.57 45.58, -73.58 45.58)";
            (description, line, south, north, false)
        },
        {
            let description = "way going beyond the road segment";
            let line = "LINESTRING(-73.58 45.58, -73.56 45.58)";
            (description, line, north, south, true)
        },
    ];
    for (description, osm_line, left, right, is_to_split) in cases {
        delete_data(&pool).await;
        common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
            .await
            .unwrap();
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             discriminant_odonyme_gauche, discriminant_odonyme_droite, classification_routiere, geog) \
             VALUES ('test-98781-side-fixes', $1, $1, $2, $3, 'Secteur Nord', 'Secteur Sud', $4, \
             ST_GeogFromText($5))",
            get_full_road_segments_table()
        ))
        .bind(MUNICIPALITY)
        .bind(north)
        .bind(south)
        .bind(STREET_CLASSIFICATION)
        .bind(LINE)
        .execute(&pool)
        .await
        .unwrap();
        let osm_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
             VALUES ('way/990000000034', 'way', 990000000034, $1, 'Boulevard des Essais', \
             ST_GeogFromText($2)) RETURNING id",
            get_full_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(osm_line)
        .fetch_one(&pool)
        .await
        .unwrap();
        let fixes = get_name_fixes(osm_id).await.unwrap();
        delete_data(&pool).await;
        let fixed: Vec<_> = fixes
            .iter()
            .map(|fix| {
                (
                    fix.fixed_name.as_deref(),
                    fix.fixed_official_name.clone(),
                    fix.fixed_official_name_left.as_deref(),
                    fix.fixed_official_name_right.as_deref(),
                    fix.is_to_split,
                    fix.is_spelling_only,
                )
            })
            .collect();
        let list = format!("{left};{right}");
        let expected = (None, Some(list), Some(left), Some(right), is_to_split, true);
        assert_eq!(fixed, vec![expected], "{description}");
    }
}

#[tokio::test]
async fn test_osm_mismatch_reasons_of_disagreeing_official_names() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    for official_names_disagree in [true, false] {
        delete_data(&pool).await;
        common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
            .await
            .unwrap();
        let rqrr_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             discriminant_odonyme_gauche, discriminant_odonyme_droite, classification_routiere, geog) \
             VALUES ('test-98781-disagree', $1, $1, $2, $2, $3, $3, $4, ST_GeogFromText($5)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(MUNICIPALITY)
        .bind(RQRR_NAME_WITH_DISCRIMINATOR)
        .bind(DISCRIMINATOR)
        .bind(STREET_CLASSIFICATION)
        .bind(LINE)
        .fetch_one(&pool)
        .await
        .unwrap();
        // The official name tags of the OSM way were refused at import: only its name is left
        let osm_id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, \
             official_names_disagree, geog) \
             VALUES ('way/990000000036', 'way', 990000000036, $1, $2, $3, ST_GeogFromText($4)) RETURNING id",
            get_full_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(RQRR_NAME)
        .bind(official_names_disagree)
        .bind(LINE)
        .fetch_one(&pool)
        .await
        .unwrap();
        let mut flags = Vec::new();
        for (source, id) in [(StreetSource::Rqrr, rqrr_id), (StreetSource::Osm, osm_id)] {
            let reasons = get_osm_mismatch_reasons(source, id).await.unwrap();
            flags.push(
                reasons
                    .iter()
                    .map(|reason| reason.osm_official_names_disagree)
                    .collect::<Vec<bool>>(),
            );
        }
        delete_data(&pool).await;
        // One reason for the road segment, whose sides have the same name, and one for the OSM street
        assert_eq!(flags, vec![vec![official_names_disagree]; 2]);
    }
}

#[tokio::test]
async fn test_get_discriminated_names() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    // (segment, odonym, discriminator): the last odonym has parentheses that are not its discriminator
    let segments = [
        ("a", RQRR_NAME_WITH_DISCRIMINATOR, Some(DISCRIMINATOR)),
        ("b", RQRR_NAME, None),
        ("c", "Canton des Essais (Non-divisée)", None),
    ];
    for (segment, name, discriminator) in segments {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             discriminant_odonyme_gauche, discriminant_odonyme_droite, classification_routiere, geog) \
             VALUES ('test-98781-names-' || $1, $2, $2, $3, $3, $4, $4, $5, ST_GeogFromText($6))",
            get_full_road_segments_table()
        ))
        .bind(segment)
        .bind(MUNICIPALITY)
        .bind(name)
        .bind(discriminator)
        .bind(STREET_CLASSIFICATION)
        .bind(LINE)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, official_name_left, \
         official_name_right, geog) VALUES ('way/990000000035', 'way', 990000000035, $1, 'Rue A (B)', \
         'Rue A (Nord)', 'Rue A (Sud)', ST_GeogFromText($2))",
        get_full_streets_table()
    ))
    .bind(MUNICIPALITY)
    .bind(LINE)
    .execute(&pool)
    .await
    .unwrap();
    let mut names = get_discriminated_names(MUNICIPALITY).await.unwrap();
    delete_data(&pool).await;
    names.sort();
    assert_eq!(
        names,
        vec![RQRR_NAME_WITH_DISCRIMINATOR, "Rue A (Nord)", "Rue A (Sud)"]
    );
}

#[tokio::test]
async fn test_get_osm_mismatched_streets_after_a_source_change() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    // The second street, without OSM street, always differs: its comparison is kept while the other changes
    for (segment_id, name) in [
        ("test-98781-compared", "Rue Comparée"),
        ("test-98781-alone", "Rue Seule"),
    ] {
        sqlx::query(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             classification_routiere, geog) VALUES ($1, $2, $2, $3, $3, $4, ST_GeogFromText($5))",
            get_full_road_segments_table()
        ))
        .bind(segment_id)
        .bind(MUNICIPALITY)
        .bind(name)
        .bind(STREET_CLASSIFICATION)
        .bind(LINE)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
         VALUES ('way/990000000033', 'way', 990000000033, $1, 'Rue Comparée', ST_GeogFromText($2))",
        get_full_streets_table()
    ))
    .bind(MUNICIPALITY)
    .bind(LINE)
    .execute(&pool)
    .await
    .unwrap();
    // Number of differing road segments and OSM streets, compared twice with each name of the OSM street: a
    // comparison kept for unchanged sources is made again, for the streets changed, once a row is changed in
    // place
    let mut counts = Vec::new();
    for osm_name in ["Rue Comparée", "Rue Renommée", "Rue Comparée"] {
        sqlx::query(&format!(
            "UPDATE {} SET name = $1 WHERE osm_id = 'way/990000000033'",
            get_full_streets_table()
        ))
        .bind(osm_name)
        .execute(&pool)
        .await
        .unwrap();
        for _ in 0..2 {
            let streets = get_osm_mismatched_streets(MUNICIPALITY).await.unwrap();
            counts.push(streets.len());
        }
    }

    delete_data(&pool).await;
    pool.close().await;
    assert_eq!(counts, [1, 1, 3, 3, 1, 1]);
}
