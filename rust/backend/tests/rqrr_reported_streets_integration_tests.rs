mod common;

// Streets with a report to send to the ministry (see `reported_differences`). The test has its own
// municipality, deleted with its data before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test rqrr_reported_streets_integration_tests

use backend::db::combined::combination_errors::{
    get_street_combinations, CombinationError, LeftOutReason,
};
use backend::db::combined::connection::get_full_combined_street_validation_summaries_table;
use backend::db::combined::validation_summaries::save_validation_summary;
use backend::db::openstreetmap::connection::get_full_streets_table;
use backend::db::quebec_municipalities::connection::get_full_municipalities_table;
use backend::db::rqrr::connection::{get_full_road_segments_table, get_schema};
use backend::db::rqrr::ignored_differences::{
    get_ignored_group_ids, get_lapsed_ignored_differences, set_ignored,
};
use backend::db::rqrr::osm_mismatch_reason::StreetSource;
use backend::db::rqrr::osm_mismatches::{
    get_names_near_decided_street, get_osm_mismatches, is_along_other_street_segments,
};
use backend::db::rqrr::reported_differences::{
    get_intervention_counts, get_postponed_rqrr_names, get_report_group_ids,
    get_reported_missing_osm_keys, get_reported_rqrr_names, get_reported_street_keys,
    get_reports_geojson, set_report, InterventionCounts, Report,
};
use sqlx::{Pool, Postgres};
use std::collections::{HashMap, HashSet};

const MUNICIPALITY: i32 = 98780;
/// RQRR classification of a street: a segment without classification is not compared (see
/// `is_excluded_sql`)
const STREET_CLASSIFICATION: &str = "Locale";
/// (RQRR road segment id, odonym, line, kind of its report) of each RQRR road segment
const RQRR_SEGMENTS: [(&str, &str, &str, Option<&str>); 10] = [
    (
        "test-98780-partly-1",
        "Rue Signalée en Partie",
        "LINESTRING(-73.58 45.58, -73.57 45.58)",
        Some("geometry"),
    ),
    (
        "test-98780-partly-2",
        "Rue Signalée en Partie",
        "LINESTRING(-73.57 45.58, -73.56 45.58)",
        None,
    ),
    (
        "test-98780-removed",
        "Rue Retirée",
        "LINESTRING(-73.58 45.56, -73.57 45.56)",
        Some("removed"),
    ),
    // Follows the previous segment, with the same report: one correction
    (
        "test-98780-removed-2",
        "Rue Retirée",
        "LINESTRING(-73.57 45.56, -73.56 45.56)",
        Some("removed"),
    ),
    (
        "test-98780-unreported",
        "Rue Sans Signalement",
        "LINESTRING(-73.58 45.54, -73.57 45.54)",
        None,
    ),
    (
        "test-98780-odonym-1",
        "Rue à l'Odonyme Incorrect",
        "LINESTRING(-73.58 45.42, -73.57 45.42)",
        Some("odonym"),
    ),
    (
        "test-98780-odonym-2",
        "Rue à l'Odonyme Incorrect",
        "LINESTRING(-73.57 45.42, -73.56 45.42)",
        None,
    ),
    (
        "test-98780-other-street-1",
        "Rue au Nom d'une Autre Rue",
        "LINESTRING(-73.58 45.40, -73.57 45.40)",
        Some("other_street"),
    ),
    (
        "test-98780-other-street-2",
        "Rue au Nom d'une Autre Rue",
        "LINESTRING(-73.57 45.40, -73.56 45.40)",
        None,
    ),
    (
        "test-98780-postponed",
        "Rue Reportée",
        "LINESTRING(-73.58 45.38, -73.57 45.38)",
        Some("postponed"),
    ),
];
/// (OSM id, name, line, kind of its report) of each OSM street
const OSM_STREETS: [(&str, &str, &str, Option<&str>); 11] = [
    (
        "way/990000000021",
        "Chemin Absent du RQRR",
        "LINESTRING(-73.58 45.52, -73.57 45.52)",
        Some("missing"),
    ),
    (
        "way/990000000022",
        "Chemin à Corriger dans OSM",
        "LINESTRING(-73.58 45.50, -73.57 45.50)",
        Some("osm_fix"),
    ),
    (
        UNREPORTED_OSM_STREET,
        "Chemin Sans Signalement",
        "LINESTRING(-73.58 45.48, -73.57 45.48)",
        None,
    ),
    (
        "way/990000000024",
        "Chemin Absent en Partie",
        "LINESTRING(-73.58 45.46, -73.57 45.46)",
        Some("missing"),
    ),
    (
        "way/990000000025",
        "Chemin Absent en Partie",
        "LINESTRING(-73.57 45.46, -73.56 45.46)",
        None,
    ),
    (
        MISSING_AND_IGNORED_OSM_STREET,
        "Chemin Absent et Ignoré",
        "LINESTRING(-73.58 45.44, -73.57 45.44)",
        Some("missing"),
    ),
    (
        IGNORED_OSM_STREET,
        "Chemin Absent et Ignoré",
        "LINESTRING(-73.57 45.44, -73.56 45.44)",
        None,
    ),
    (
        OSM_STREET_OF_OTHER_STREET_SEGMENT,
        "Chemin au Bon Nom",
        "LINESTRING(-73.58 45.40, -73.57 45.40)",
        None,
    ),
    // About 55 m north of the RQRR road segment of its street reported for its geometry
    (
        OSM_STREET_NEAR_REPORTED_SEGMENT,
        "Rue Signalée en Partie",
        "LINESTRING(-73.58 45.5805, -73.57 45.5805)",
        None,
    ),
    // About 550 m north of it
    (
        OSM_STREET_FAR_FROM_REPORTED_SEGMENT,
        "Rue Signalée en Partie",
        "LINESTRING(-73.58 45.585, -73.57 45.585)",
        None,
    ),
    (
        POSTPONED_OSM_STREET,
        "Chemin Reporté",
        "LINESTRING(-73.58 45.36, -73.57 45.36)",
        Some("postponed"),
    ),
];
/// OSM id of the OSM street whose difference with the RQRR is ignored
const IGNORED_OSM_STREET: &str = "way/990000000027";
/// OSM id of the OSM street reported as missing and ignored, which touches `IGNORED_OSM_STREET`
const MISSING_AND_IGNORED_OSM_STREET: &str = "way/990000000026";
/// OSM id of the OSM street along the RQRR road segment reported for having the name of another street
const OSM_STREET_OF_OTHER_STREET_SEGMENT: &str = "way/990000000028";
/// OSM id of the OSM street off the RQRR road segments of its street, near the one reported for its geometry
const OSM_STREET_NEAR_REPORTED_SEGMENT: &str = "way/990000000029";
/// OSM id of the OSM street off the RQRR road segments of its street, far from the reported one
const OSM_STREET_FAR_FROM_REPORTED_SEGMENT: &str = "way/990000000030";
/// OSM id of an OSM street without RQRR road segment, postponed
const POSTPONED_OSM_STREET: &str = "way/990000000031";
/// OSM id of an OSM street without RQRR road segment nor report
const UNREPORTED_OSM_STREET: &str = "way/990000000023";

/// Ids of the rows of the test municipality in the table
async fn ids(pool: &Pool<Postgres>, table: &str, municipality_column: &str) -> Vec<i32> {
    sqlx::query_scalar(&format!(
        "SELECT id FROM {table} WHERE {municipality_column} = $1"
    ))
    .bind(MUNICIPALITY)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Delete the test municipality with its reports, OSM streets and RQRR road segments
async fn delete_data(pool: &Pool<Postgres>) {
    let sources = [
        (
            StreetSource::Rqrr,
            get_full_road_segments_table(),
            "municipality_code_gauche",
        ),
        (
            StreetSource::Osm,
            get_full_streets_table(),
            "municipality_code",
        ),
    ];
    for (source, table, municipality_column) in sources {
        for id in ids(pool, &table, municipality_column).await {
            set_report(source, id, None).await.unwrap();
            set_ignored(source, id, false).await.unwrap();
        }
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE {municipality_column} = $1"
        ))
        .bind(MUNICIPALITY)
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_combined_street_validation_summaries_table()
    ))
    .bind(MUNICIPALITY)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "DELETE FROM {} WHERE code_int = $1",
        get_full_municipalities_table()
    ))
    .bind(MUNICIPALITY)
    .execute(pool)
    .await
    .unwrap();
}

/// Report the row inserted by the query when it has a kind of report
async fn report_inserted(source: StreetSource, id: i32, kind: Option<&str>) {
    if let Some(kind) = kind {
        let report = Report {
            kind: kind.to_string(),
            note: None,
        };
        set_report(source, id, Some(report)).await.unwrap();
    }
}

#[tokio::test]
async fn test_decisions_refused() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    /// Id of no RQRR road segment nor OSM street
    const UNKNOWN_ID: i32 = -1;
    let report = |kind: &str| {
        Some(Report {
            kind: kind.to_string(),
            note: None,
        })
    };
    // (description, result, expected error, none when accepted)
    let cases = [
        (
            "ignore an unknown RQRR road segment",
            set_ignored(StreetSource::Rqrr, UNKNOWN_ID, true).await,
            Some("Street to ignore not found"),
        ),
        (
            "ignore an unknown OSM street",
            set_ignored(StreetSource::Osm, UNKNOWN_ID, true).await,
            Some("Street to ignore not found"),
        ),
        (
            "stop ignoring an unknown OSM street",
            set_ignored(StreetSource::Osm, UNKNOWN_ID, false).await,
            None,
        ),
        (
            "report an unknown RQRR road segment",
            set_report(StreetSource::Rqrr, UNKNOWN_ID, report("removed")).await,
            Some("Street to report not found"),
        ),
        (
            "delete the report of an unknown OSM street",
            set_report(StreetSource::Osm, UNKNOWN_ID, None).await,
            None,
        ),
        (
            "OSM kind on a RQRR road segment",
            set_report(StreetSource::Rqrr, UNKNOWN_ID, report("missing")).await,
            Some("Report kind missing not accepted for this source"),
        ),
        (
            "RQRR kind on an OSM street",
            set_report(StreetSource::Osm, UNKNOWN_ID, report("removed")).await,
            Some("Report kind removed not accepted for this source"),
        ),
    ];
    pool.close().await;
    for (description, result, expected) in cases {
        assert_eq!(
            result.err().map(|error| error.to_string()).as_deref(),
            expected,
            "{description}"
        );
    }
}

#[tokio::test]
async fn test_reported_streets_of_a_municipality() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    let mut ids_by_segment_id = HashMap::new();
    for (segment_id, odonym, line, kind) in RQRR_SEGMENTS {
        let id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             classification_routiere, geog) \
             VALUES ($1, $2, $2, $3, $3, $4, ST_GeogFromText($5)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(segment_id)
        .bind(MUNICIPALITY)
        .bind(odonym)
        .bind(STREET_CLASSIFICATION)
        .bind(line)
        .fetch_one(&pool)
        .await
        .unwrap();
        ids_by_segment_id.insert(segment_id, id);
        report_inserted(StreetSource::Rqrr, id, kind).await;
    }
    let mut ids_by_osm_id = HashMap::new();
    for (osm_id, name, line, kind) in OSM_STREETS {
        let (element_type, element_id) = osm_id.split_once('/').unwrap();
        let id = sqlx::query_scalar(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
             VALUES ($1, $2, $3, $4, $5, ST_GeogFromText($6)) RETURNING id",
            get_full_streets_table()
        ))
        .bind(osm_id)
        .bind(element_type)
        .bind(element_id.parse::<i64>().unwrap())
        .bind(MUNICIPALITY)
        .bind(name)
        .bind(line)
        .fetch_one(&pool)
        .await
        .unwrap();
        ids_by_osm_id.insert(osm_id, id);
        report_inserted(StreetSource::Osm, id, kind).await;
        if [IGNORED_OSM_STREET, MISSING_AND_IGNORED_OSM_STREET].contains(&osm_id) {
            set_ignored(StreetSource::Osm, id, true).await.unwrap();
        }
    }

    let keys = get_reported_street_keys(MUNICIPALITY).await.unwrap();
    let mut entirely_reported = get_reported_rqrr_names(MUNICIPALITY).await.unwrap();
    entirely_reported.sort();
    let entirely_missing = get_reported_missing_osm_keys(MUNICIPALITY).await.unwrap();
    let entirely_postponed = get_postponed_rqrr_names(MUNICIPALITY).await.unwrap();
    let mismatches = get_osm_mismatches(MUNICIPALITY).await.unwrap();
    let differing_segment_ids = mismatches.rqrr_ids;
    let differing_osm_ids = mismatches.osm_ids;
    let interventions = get_intervention_counts(MUNICIPALITY).await.unwrap();
    // The combination errors are read once the street names of the municipality are validated
    save_validation_summary(MUNICIPALITY, &serde_json::json!({}))
        .await
        .unwrap();
    let combinations = get_street_combinations(MUNICIPALITY, None).await.unwrap();
    let mut report_groups = HashMap::new();
    for (&segment_id, &id) in &ids_by_segment_id {
        let group = get_report_group_ids(StreetSource::Rqrr, id).await.unwrap();
        report_groups.insert(segment_id, group);
    }
    let mut ignored_groups = HashMap::new();
    for (&osm_id, &id) in &ids_by_osm_id {
        let group = get_ignored_group_ids(StreetSource::Osm, id).await.unwrap();
        ignored_groups.insert(osm_id, group);
    }
    let reports: serde_json::Value =
        serde_json::from_str(&get_reports_geojson(MUNICIPALITY).await.unwrap()).unwrap();
    let mut along_other_street_segments = HashMap::new();
    let mut near_decided_streets = HashMap::new();
    for (&osm_id, &id) in &ids_by_osm_id {
        let is_along = is_along_other_street_segments(id).await.unwrap();
        along_other_street_segments.insert(osm_id, is_along);
        let names = get_names_near_decided_street(StreetSource::Osm, id)
            .await
            .unwrap();
        near_decided_streets.insert(osm_id, !names.is_empty());
    }

    delete_data(&pool).await;
    assert_eq!(
        keys,
        [
            "chemin absent du rqrr",
            "chemin absent en partie",
            "chemin absent et ignore",
            "rue a l'odonyme incorrect",
            "rue au nom d'une autre rue",
            "rue retiree",
            "rue signalee en partie"
        ]
    );
    assert_eq!(
        entirely_reported,
        ["Rue Retirée", "Rue à l'Odonyme Incorrect"]
    );
    assert_eq!(
        entirely_missing,
        ["chemin absent du rqrr", "chemin absent et ignore"]
    );
    // No street is combined: the road segment reported for having the name of another street is apart from
    // the errors, with the key of its name to replace, unlike the other segment of this name
    let other_name_ids = ["test-98780-other-street-1", "test-98780-other-street-2"]
        .map(|segment_id| ids_by_segment_id[segment_id]);
    let reported_names: Vec<_> = combinations
        .reported_names
        .iter()
        .map(|reported| (reported.id, reported.error, reported.key.as_str()))
        .collect();
    assert_eq!(
        reported_names,
        [(
            other_name_ids[0],
            CombinationError::ReportedNameNotCombined,
            "rue au nom d'une autre rue"
        )]
    );
    let errors: Vec<_> = combinations
        .errors
        .iter()
        .filter(|error| other_name_ids.contains(&error.id))
        .map(|error| (error.id, error.error))
        .collect();
    assert_eq!(errors, [(other_name_ids[1], CombinationError::NotCombined)]);
    // The postponed road segment is the only one of its street, which is not combined: no error for it
    assert_eq!(entirely_postponed, ["Rue Reportée"]);
    let postponed_id = ids_by_segment_id["test-98780-postponed"];
    assert!(!combinations
        .errors
        .iter()
        .any(|error| error.id == postponed_id));
    // Left out with its reason, as the road segment with the name of another street
    let mut left_out_segments: Vec<_> = combinations
        .left_out
        .iter()
        .filter(|street| street.id == postponed_id || street.id == other_name_ids[0])
        .map(|street| {
            (
                street.source,
                street.id,
                street.reason,
                street.name.as_str(),
            )
        })
        .collect();
    // Once per side
    left_out_segments.dedup();
    assert_eq!(
        left_out_segments,
        [
            (
                StreetSource::Rqrr,
                other_name_ids[0],
                LeftOutReason::OtherStreetName,
                "Rue au Nom d'une Autre Rue"
            ),
            (
                StreetSource::Rqrr,
                postponed_id,
                LeftOutReason::Postponed,
                "Rue Reportée"
            ),
        ]
    );
    // Every road segment not reported as no longer existing and every OSM street has an error, a combined
    // street or a reason to be left out
    let classified: HashSet<(StreetSource, i32)> = combinations
        .errors
        .iter()
        .map(|error| (error.source, error.id))
        .chain(combinations.combined.iter().copied())
        .chain(
            combinations
                .left_out
                .iter()
                .map(|street| (street.source, street.id)),
        )
        .collect();
    let unclassified_segments: Vec<&str> = RQRR_SEGMENTS
        .iter()
        .filter(|(_, _, _, kind)| *kind != Some("removed"))
        .map(|(segment_id, _, _, _)| *segment_id)
        .filter(|segment_id| {
            !classified.contains(&(StreetSource::Rqrr, ids_by_segment_id[segment_id]))
        })
        .collect();
    assert_eq!(unclassified_segments, Vec::<&str>::new());
    let unclassified_osm_streets: Vec<&&str> = ids_by_osm_id
        .iter()
        .filter(|(_, id)| !classified.contains(&(StreetSource::Osm, **id)))
        .map(|(osm_id, _)| osm_id)
        .collect();
    assert_eq!(unclassified_osm_streets, Vec::<&&str>::new());
    // A postponed road segment or OSM street no longer differs, and is not a report sent to the ministry
    assert!(!differing_segment_ids.contains(&ids_by_segment_id["test-98780-postponed"]));
    assert!(!differing_osm_ids.contains(&ids_by_osm_id[POSTPONED_OSM_STREET]));
    // The two segments of Rue Retirée are one correction among the 5 RQRR and 3 OSM reports sent to the ministry
    assert_eq!(
        interventions,
        InterventionCounts {
            ministry: 7,
            osm: 1
        }
    );
    let intervention_of = |segment_id: &str| {
        reports["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|feature| {
                feature["properties"]["identifiant_unique_reseau_routier"] == segment_id
            })
            .map(|feature| feature["properties"]["intervention"].clone())
            .unwrap()
    };
    assert_eq!(reports["features"].as_array().unwrap().len(), 8);
    assert_eq!(
        intervention_of("test-98780-removed"),
        intervention_of("test-98780-removed-2")
    );
    assert_ne!(
        intervention_of("test-98780-removed"),
        intervention_of("test-98780-partly-1")
    );
    // (RQRR road segment, the other segments of its correction)
    for (segment_id, expected) in [
        ("test-98780-removed", vec!["test-98780-removed-2"]),
        ("test-98780-removed-2", vec!["test-98780-removed"]),
        ("test-98780-partly-1", vec![]),
        ("test-98780-unreported", vec![]),
    ] {
        let expected: Vec<i32> = expected.iter().map(|id| ids_by_segment_id[id]).collect();
        assert_eq!(report_groups[segment_id], expected, "{segment_id}");
    }
    // (OSM street, the other streets ignored with it)
    for (osm_id, expected) in [
        (IGNORED_OSM_STREET, vec![MISSING_AND_IGNORED_OSM_STREET]),
        (MISSING_AND_IGNORED_OSM_STREET, vec![IGNORED_OSM_STREET]),
        (UNREPORTED_OSM_STREET, vec![]),
    ] {
        let expected: Vec<i32> = expected.iter().map(|id| ids_by_osm_id[id]).collect();
        assert_eq!(ignored_groups[osm_id], expected, "{osm_id}");
    }
    // (OSM street, whether it differs from the RQRR, whether it is along segments with the name of another
    // street, whether it is near a reported segment of its street)
    for (osm_id, expected, expected_along, expected_near) in [
        (UNREPORTED_OSM_STREET, true, false, false),
        (OSM_STREET_OF_OTHER_STREET_SEGMENT, false, true, false),
        (OSM_STREET_NEAR_REPORTED_SEGMENT, false, false, true),
        (OSM_STREET_FAR_FROM_REPORTED_SEGMENT, true, false, false),
    ] {
        assert_eq!(near_decided_streets[osm_id], expected_near, "{osm_id}");
        assert_eq!(
            differing_osm_ids.contains(&ids_by_osm_id[osm_id]),
            expected,
            "{osm_id}"
        );
        assert_eq!(
            along_other_street_segments[osm_id], expected_along,
            "{osm_id}"
        );
    }
}

#[tokio::test]
async fn test_names_near_decided_street_of_a_segment_with_two_names() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    // (RQRR road segment id, odonym of its left side, of its right side, line): the second segment is about
    // 55 m north of the first one, which is reported
    let segments = [
        (
            "test-98780-reported",
            "Rue Signalée",
            "Rue Signalée",
            "LINESTRING(-73.58 45.58, -73.57 45.58)",
        ),
        (
            "test-98780-two-names",
            "Rue Signalée",
            "Rue de l'Autre Côté",
            "LINESTRING(-73.58 45.5805, -73.57 45.5805)",
        ),
    ];
    let mut segment_ids = Vec::new();
    for (segment_id, left, right, line) in segments {
        let id: i32 = sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             classification_routiere, geog) \
             VALUES ($1, $2, $2, $3, $4, $5, ST_GeogFromText($6)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(segment_id)
        .bind(MUNICIPALITY)
        .bind(left)
        .bind(right)
        .bind(STREET_CLASSIFICATION)
        .bind(line)
        .fetch_one(&pool)
        .await
        .unwrap();
        segment_ids.push(id);
    }
    let [reported, with_two_names] = segment_ids[..] else {
        panic!("Two segments inserted");
    };
    report_inserted(StreetSource::Rqrr, reported, Some("geometry")).await;

    let names = get_names_near_decided_street(StreetSource::Rqrr, with_two_names)
        .await
        .unwrap();
    let differing_rqrr_ids = get_osm_mismatches(MUNICIPALITY).await.unwrap().rqrr_ids;

    delete_data(&pool).await;
    pool.close().await;
    // Decided by the name of one side only: it still differs from OSM by the other one
    assert_eq!(names, HashSet::from(["Rue Signalée".to_string()]));
    assert_eq!(differing_rqrr_ids, [with_two_names]);
}

#[tokio::test]
async fn test_get_lapsed_ignored_differences() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    // (OSM id, line) of each ignored OSM street
    let streets = [
        ("way/990000000041", "LINESTRING(-73.58 45.58, -73.57 45.58)"),
        ("way/990000000042", "LINESTRING(-73.58 45.56, -73.57 45.56)"),
    ];
    for (osm_id, line) in streets {
        let (element_type, element_id) = osm_id.split_once('/').unwrap();
        let id = sqlx::query_scalar(&format!(
            "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
             VALUES ($1, $2, $3, $4, 'Rue Ignorée', ST_GeogFromText($5)) RETURNING id",
            get_full_streets_table()
        ))
        .bind(osm_id)
        .bind(element_type)
        .bind(element_id.parse::<i64>().unwrap())
        .bind(MUNICIPALITY)
        .bind(line)
        .fetch_one(&pool)
        .await
        .unwrap();
        set_ignored(StreetSource::Osm, id, true).await.unwrap();
    }
    let none_lapsed = get_lapsed_ignored_differences(MUNICIPALITY).await.unwrap();
    // The second street is made longer in OSM
    sqlx::query(&format!(
        "UPDATE {} SET geog = ST_GeogFromText('LINESTRING(-73.58 45.56, -73.56 45.56)') WHERE osm_id = $1",
        get_full_streets_table()
    ))
    .bind(streets[1].0)
    .execute(&pool)
    .await
    .unwrap();

    // Ignored in the evening of the day before in a time zone west of UTC
    let ignored_at = "2026-12-24T00:41:18+00:00";
    sqlx::query(&format!(
        "UPDATE {}.ignored_differences SET created_at = $1::timestamptz WHERE source_id = $2",
        get_schema()
    ))
    .bind(ignored_at)
    .bind(streets[1].0)
    .execute(&pool)
    .await
    .unwrap();

    let lapsed = get_lapsed_ignored_differences(MUNICIPALITY).await.unwrap();

    delete_data(&pool).await;
    pool.close().await;
    assert_eq!(none_lapsed, []);
    let local_date = chrono::DateTime::parse_from_rfc3339(ignored_at)
        .unwrap()
        .with_timezone(&chrono::Local)
        .date_naive()
        .to_string();
    let lapsed: Vec<(&str, &str, &str)> = lapsed
        .iter()
        .map(|lapsed| {
            (
                lapsed.source.as_str(),
                lapsed.source_id.as_str(),
                lapsed.ignored_on.as_str(),
            )
        })
        .collect();
    assert_eq!(lapsed, [("osm", streets[1].0, local_date.as_str())]);
}
