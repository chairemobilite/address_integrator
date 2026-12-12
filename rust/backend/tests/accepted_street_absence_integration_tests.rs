mod common;

// Completeness of the combined streets absent from the RQRR or from OSM (see `refresh_completeness`). The
// test has its own municipality, deleted with its data before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test accepted_street_absence_integration_tests

use backend::db::combined::completeness::refresh_completeness;
use backend::db::combined::connection::get_full_combined_streets_table;
use backend::db::openstreetmap::connection::get_full_streets_table;
use backend::db::quebec_municipalities::connection::get_full_municipalities_table;
use backend::db::rqrr::connection::{get_full_road_segments_table, get_schema};
use backend::db::rqrr::ignored_differences::set_ignored;
use backend::db::rqrr::osm_mismatch_reason::StreetSource;
use backend::db::rqrr::reported_differences::{
    get_reported_missing_osm_keys, get_reported_rqrr_names, set_report, Report,
};
use backend::utils::street_names::parse_street;
use sqlx::{Pool, Postgres};

const MUNICIPALITY: i32 = 98786;
/// RQRR classification of a local street
const STREET_CLASSIFICATION: &str = "Locale";

/// RQRR road segment or OSM street of a street of the test
struct Piece {
    /// RQRR road segment id or OSM id
    id: &'static str,
    line: &'static str,
    /// Whether its difference with the other source is accepted
    is_accepted: bool,
    /// (kind, age in days) of its report
    report: Option<(&'static str, i32)>,
    /// Line replacing `line` once the difference is accepted or reported, as a new version of the source would
    changed_line: Option<&'static str>,
}

/// Combined street in one source only
struct Street {
    description: &'static str,
    source: StreetSource,
    name: &'static str,
    pieces: &'static [Piece],
    expected_complete: bool,
}

const STREETS: [Street; 10] = [
    Street {
        description: "OSM street with all its differences accepted",
        source: StreetSource::Osm,
        name: "Chemin Accepté",
        pieces: &[
            Piece {
                id: "way/990009878601",
                line: "LINESTRING(-73.58 45.58, -73.57 45.58)",
                is_accepted: true,
                report: None,
                changed_line: None,
            },
            Piece {
                id: "way/990009878602",
                line: "LINESTRING(-73.57 45.58, -73.56 45.58)",
                is_accepted: true,
                report: None,
                changed_line: None,
            },
        ],
        expected_complete: true,
    },
    Street {
        description: "OSM street with one of its differences accepted",
        source: StreetSource::Osm,
        name: "Chemin Accepté en Partie",
        pieces: &[
            Piece {
                id: "way/990009878603",
                line: "LINESTRING(-73.58 45.56, -73.57 45.56)",
                is_accepted: true,
                report: None,
                changed_line: None,
            },
            Piece {
                id: "way/990009878604",
                line: "LINESTRING(-73.57 45.56, -73.56 45.56)",
                is_accepted: false,
                report: None,
                changed_line: None,
            },
        ],
        expected_complete: false,
    },
    Street {
        description: "OSM street changed since its difference was accepted",
        source: StreetSource::Osm,
        name: "Chemin Modifié",
        pieces: &[Piece {
            id: "way/990009878605",
            line: "LINESTRING(-73.58 45.54, -73.57 45.54)",
            is_accepted: true,
            report: None,
            changed_line: Some("LINESTRING(-73.58 45.54, -73.56 45.54)"),
        }],
        expected_complete: false,
    },
    Street {
        description: "RQRR street with its difference accepted",
        source: StreetSource::Rqrr,
        name: "Rue Acceptée",
        pieces: &[Piece {
            id: "test-98786-accepted",
            line: "LINESTRING(-73.58 45.52, -73.57 45.52)",
            is_accepted: true,
            report: None,
            changed_line: None,
        }],
        expected_complete: true,
    },
    Street {
        description: "RQRR street without accepted difference",
        source: StreetSource::Rqrr,
        name: "Rue non Acceptée",
        pieces: &[Piece {
            id: "test-98786-not-accepted",
            line: "LINESTRING(-73.58 45.50, -73.57 45.50)",
            is_accepted: false,
            report: None,
            changed_line: None,
        }],
        expected_complete: false,
    },
    Street {
        description: "OSM street reported as missing and accepted",
        source: StreetSource::Osm,
        name: "Chemin Signalé",
        pieces: &[
            Piece {
                id: "way/990009878606",
                line: "LINESTRING(-73.58 45.48, -73.57 45.48)",
                is_accepted: false,
                report: Some(("missing", 364)),
                changed_line: None,
            },
            Piece {
                id: "way/990009878607",
                line: "LINESTRING(-73.57 45.48, -73.56 45.48)",
                is_accepted: true,
                report: None,
                changed_line: None,
            },
        ],
        expected_complete: true,
    },
    Street {
        description: "OSM street reported as missing more than a year ago",
        source: StreetSource::Osm,
        name: "Chemin Signalé l'An Dernier",
        pieces: &[Piece {
            id: "way/990009878608",
            line: "LINESTRING(-73.58 45.46, -73.57 45.46)",
            is_accepted: false,
            report: Some(("missing", 366)),
            changed_line: None,
        }],
        expected_complete: false,
    },
    Street {
        description: "OSM street to correct in OSM",
        source: StreetSource::Osm,
        name: "Chemin à Corriger",
        pieces: &[Piece {
            id: "way/990009878609",
            line: "LINESTRING(-73.58 45.44, -73.57 45.44)",
            is_accepted: false,
            report: Some(("osm_fix", 0)),
            changed_line: None,
        }],
        expected_complete: false,
    },
    Street {
        description: "RQRR street reported as removed",
        source: StreetSource::Rqrr,
        name: "Rue Retirée",
        pieces: &[Piece {
            id: "test-98786-removed",
            line: "LINESTRING(-73.58 45.42, -73.57 45.42)",
            is_accepted: false,
            report: Some(("removed", 364)),
            changed_line: None,
        }],
        expected_complete: true,
    },
    Street {
        description: "RQRR street reported as removed more than a year ago",
        source: StreetSource::Rqrr,
        name: "Rue Retirée l'An Dernier",
        pieces: &[Piece {
            id: "test-98786-removed-last-year",
            line: "LINESTRING(-73.58 45.40, -73.57 45.40)",
            is_accepted: false,
            report: Some(("removed", 366)),
            changed_line: None,
        }],
        expected_complete: false,
    },
];

/// Table, municipality column and stable id column of the RQRR road segments or OSM streets
fn source_table(source: StreetSource) -> (String, &'static str, &'static str) {
    match source {
        StreetSource::Rqrr => (
            get_full_road_segments_table(),
            "municipality_code_gauche",
            "identifiant_unique_reseau_routier",
        ),
        StreetSource::Osm => (get_full_streets_table(), "municipality_code", "osm_id"),
    }
}

/// Delete the test municipality with its combined streets, accepted differences, reports, OSM streets and
/// RQRR road segments
async fn delete_data(pool: &Pool<Postgres>) {
    for source in [StreetSource::Rqrr, StreetSource::Osm] {
        let (table, municipality_column, _) = source_table(source);
        let ids: Vec<i32> = sqlx::query_scalar(&format!(
            "SELECT id FROM {table} WHERE {municipality_column} = $1"
        ))
        .bind(MUNICIPALITY)
        .fetch_all(pool)
        .await
        .unwrap();
        for id in ids {
            set_ignored(source, id, false).await.unwrap();
            set_report(source, id, None).await.unwrap();
        }
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE {municipality_column} = $1"
        ))
        .bind(MUNICIPALITY)
        .execute(pool)
        .await
        .unwrap();
    }
    for (table, municipality_column) in [
        (get_full_combined_streets_table(), "municipality_code"),
        (get_full_municipalities_table(), "code_int"),
    ] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE {municipality_column} = $1"
        ))
        .bind(MUNICIPALITY)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Insert the RQRR road segment or OSM street of the street and return its id
async fn insert_piece(pool: &Pool<Postgres>, street: &Street, piece: &Piece) -> i32 {
    if street.source == StreetSource::Rqrr {
        return sqlx::query_scalar(&format!(
            "INSERT INTO {} (identifiant_unique_reseau_routier, municipality_code_gauche, \
             municipality_code_droite, odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite, \
             classification_routiere, geog) \
             VALUES ($1, $2, $2, $3, $3, $4, ST_GeogFromText($5)) RETURNING id",
            get_full_road_segments_table()
        ))
        .bind(piece.id)
        .bind(MUNICIPALITY)
        .bind(street.name)
        .bind(STREET_CLASSIFICATION)
        .bind(piece.line)
        .fetch_one(pool)
        .await
        .unwrap();
    }
    let (element_type, element_id) = piece.id.split_once('/').unwrap();
    sqlx::query_scalar(&format!(
        "INSERT INTO {} (osm_id, element_type, element_id, municipality_code, name, geog) \
         VALUES ($1, $2, $3, $4, $5, ST_GeogFromText($6)) RETURNING id",
        get_full_streets_table()
    ))
    .bind(piece.id)
    .bind(element_type)
    .bind(element_id.parse::<i64>().unwrap())
    .bind(MUNICIPALITY)
    .bind(street.name)
    .bind(piece.line)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_completeness_of_streets_in_one_source() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_data(&pool).await;
    common::ensure_test_municipality_exists(&pool, MUNICIPALITY)
        .await
        .unwrap();
    for street in &STREETS {
        let is_rqrr = street.source == StreetSource::Rqrr;
        sqlx::query(&format!(
            "INSERT INTO {} (municipality_code, normalized, corrected, rqrr_name, is_in_rqrr, is_in_osm) \
             VALUES ($1, $2, $3, $4, $5, $6)",
            get_full_combined_streets_table()
        ))
        .bind(MUNICIPALITY)
        .bind(parse_street(street.name, MUNICIPALITY).unwrap().normalized)
        .bind(street.name)
        .bind(is_rqrr.then_some(street.name))
        .bind(is_rqrr)
        .bind(!is_rqrr)
        .execute(&pool)
        .await
        .unwrap();
        for piece in street.pieces {
            let id = insert_piece(&pool, street, piece).await;
            if piece.is_accepted {
                set_ignored(street.source, id, true).await.unwrap();
            }
            if let Some((kind, age_days)) = piece.report {
                let report = Report {
                    kind: kind.to_string(),
                    note: None,
                };
                set_report(street.source, id, Some(report)).await.unwrap();
                sqlx::query(&format!(
                    "UPDATE {}.reported_differences SET created_at = NOW() - make_interval(days => $1) \
                     WHERE source_id = $2",
                    get_schema()
                ))
                .bind(age_days)
                .bind(piece.id)
                .execute(&pool)
                .await
                .unwrap();
            }
            if let Some(changed_line) = piece.changed_line {
                let (table, _, _) = source_table(street.source);
                sqlx::query(&format!(
                    "UPDATE {table} SET geog = ST_GeogFromText($1) WHERE id = $2"
                ))
                .bind(changed_line)
                .bind(id)
                .execute(&pool)
                .await
                .unwrap();
            }
        }
    }

    refresh_completeness(MUNICIPALITY).await.unwrap();
    let complete: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT corrected FROM {} WHERE municipality_code = $1 AND is_complete ORDER BY corrected",
        get_full_combined_streets_table()
    ))
    .bind(MUNICIPALITY)
    .fetch_all(&pool)
    .await
    .unwrap();
    let reported_rqrr_names = get_reported_rqrr_names(MUNICIPALITY).await.unwrap();
    let reported_missing_osm_keys = get_reported_missing_osm_keys(MUNICIPALITY).await.unwrap();
    // Computed again without a change: no combined street is written (`xmin` is the transaction that wrote a row)
    let versions_query = format!(
        "SELECT xmin::text FROM {} WHERE municipality_code = $1 ORDER BY id",
        get_full_combined_streets_table()
    );
    let get_versions = || async {
        sqlx::query_scalar::<_, String>(&versions_query)
            .bind(MUNICIPALITY)
            .fetch_all(&pool)
            .await
            .unwrap()
    };
    let versions = get_versions().await;
    refresh_completeness(MUNICIPALITY).await.unwrap();
    let versions_computed_again = get_versions().await;

    delete_data(&pool).await;
    pool.close().await;
    assert_eq!(reported_rqrr_names, ["Rue Retirée"]);
    assert_eq!(reported_missing_osm_keys, ["chemin signale"]);
    assert_eq!(versions_computed_again, versions);
    for street in &STREETS {
        assert_eq!(
            complete.contains(&street.name.to_string()),
            street.expected_complete,
            "{}",
            street.description
        );
    }
}
