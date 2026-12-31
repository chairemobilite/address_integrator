//! History of the RQA addresses through its versions. Each test runs in a transaction rolled back at its end, with
//! an empty history.

mod common;

use axum::{http::header, routing::get, Router};
use backend::cli::import_rqa::staging_table_name;
use backend::cli::update_rqa::{add_loaded_file, load_file, new_published_file, LoadedFile};
use backend::db::combined::connection::get_full_combined_street_validation_summaries_table;
use backend::db::rqa::address_history::{
    get_address_changes, get_removed_addresses_geojson, get_version_change_counts,
};
use backend::db::rqa::address_versions::{
    add_version, check_snapshot, has_file, latest_addresses_sql, load_snapshot, AddedVersion,
};
use backend::db::rqa::connection::{
    get_addresses_table, get_full_address_changes_table, get_full_address_history_table,
    get_full_address_versions_table, get_full_addresses_table, get_full_street_names_view,
    get_schema,
};
use serde_json::json;
use sqlx::{PgConnection, Row};
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::sync::Mutex;

/// Address of a RQA file, the fields as text as `ogr2ogr` loads those of a CSV file
#[derive(Clone)]
struct FileAddress {
    id: &'static str,
    end_date: &'static str,
    civic: &'static str,
    suffix: &'static str,
    unit: &'static str,
    street: &'static str,
    postal_code: &'static str,
    municipality: &'static str,
    lot: &'static str,
    latitude: &'static str,
}

/// Address without suffix, unit nor end date
fn address(id: &'static str) -> FileAddress {
    FileAddress {
        id,
        end_date: "",
        civic: "10",
        suffix: "",
        unit: "",
        street: "Rue des Tests",
        postal_code: "A1A1A1",
        municipality: "98795",
        lot: "1000001",
        latitude: "47.00000",
    }
}

/// Load the file of a version in the snapshot (see `load_snapshot`) and return its version
async fn load(
    conn: &mut PgConnection,
    version: &str,
    addresses: &[FileAddress],
) -> anyhow::Result<chrono::NaiveDate> {
    sqlx::query("DROP TABLE IF EXISTS pg_temp.loaded_file")
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "CREATE TEMP TABLE loaded_file (identifiant_unique_adresse text, date_diffusion_version text, \
         date_creation text, date_fin text, numero_municipal text, numero_municipal_suffixe text, \
         numero_unite text, odonyme_recompose_normal text, code_postal text, code_municipalite text, \
         numero_lot text, longitude text, latitude text)",
    )
    .execute(&mut *conn)
    .await?;
    for a in addresses {
        sqlx::query(
            "INSERT INTO pg_temp.loaded_file VALUES ($1, $2, '20160402201507', $3, $4, $5, $6, $7, $8, $9, \
             $10, '-70.00000', $11)",
        )
        .bind(a.id)
        .bind(version)
        .bind(a.end_date)
        .bind(a.civic)
        .bind(a.suffix)
        .bind(a.unit)
        .bind(a.street)
        .bind(a.postal_code)
        .bind(a.municipality)
        .bind(a.lot)
        .bind(a.latitude)
        .execute(&mut *conn)
        .await?;
    }
    load_snapshot(conn, "pg_temp.loaded_file").await
}

/// Load the file of a version and add it to the history
async fn add(
    conn: &mut PgConnection,
    version: &str,
    addresses: &[FileAddress],
) -> anyhow::Result<AddedVersion> {
    let version = load(conn, version, addresses).await?;
    add_version(conn, version, "test/RQA.zip").await
}

/// Empty the tables of the history, until the end of the transaction
async fn empty_history(conn: &mut PgConnection) {
    sqlx::query(&format!(
        "TRUNCATE {}, {}, {}",
        get_full_address_changes_table(),
        get_full_address_history_table(),
        get_full_address_versions_table()
    ))
    .execute(conn)
    .await
    .unwrap();
}

/// Changes of the history, `version id kind former -> new` in this order
async fn changes(conn: &mut PgConnection) -> Vec<String> {
    sqlx::query_scalar(&format!(
        "SELECT CONCAT(to_char(version, 'YYYY-MM'), ' ', identifiant_unique_adresse, ' ', kind, \
         ' ' || old_value, ' -> ' || new_value) FROM {} \
         ORDER BY version, identifiant_unique_adresse, kind",
        get_full_address_changes_table()
    ))
    .fetch_all(conn)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_add_versions_to_history() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let mut tx = pool.begin().await.unwrap();
    empty_history(&mut tx).await;

    let first = add(
        &mut tx,
        "20251001",
        &[
            address("ended"),
            address("gone"),
            address("moved_16_m"),
            address("moved_6_m"),
            address("returned"),
            address("same"),
            address("updated"),
        ],
    )
    .await
    .unwrap();
    assert_eq!((first.added, first.changes.len()), (7, 0));

    let second = add(
        &mut tx,
        "2026-03-01 00:00:00",
        &[
            FileAddress {
                end_date: "2026-02-12 00:00:00",
                ..address("ended")
            },
            FileAddress {
                latitude: "47.00015",
                ..address("moved_16_m")
            },
            FileAddress {
                latitude: "47.00005",
                ..address("moved_6_m")
            },
            address("new"),
            FileAddress {
                end_date: "2026-02-20 00:00:00",
                ..address("new_ended")
            },
            address("same"),
            FileAddress {
                civic: "12",
                suffix: "A",
                unit: "3",
                street: "Rue des Essais",
                postal_code: "B2B2B2",
                municipality: "98798",
                lot: "1000002",
                ..address("updated")
            },
        ],
    )
    .await
    .unwrap();
    assert_eq!(second.added, 2);
    assert_eq!(
        second.changes,
        [
            ("absent", 2),
            ("civic_number", 1),
            ("end_date", 2),
            ("lot", 1),
            ("municipality", 1),
            ("point", 1),
            ("postal_code", 1),
            ("street", 1),
            ("unit", 1),
        ]
        .map(|(kind, count)| (kind.to_string(), count))
    );

    let third = add(
        &mut tx,
        "20260701000000",
        &[
            address("new"),
            FileAddress {
                lot: "1000009",
                ..address("returned")
            },
            address("same"),
        ],
    )
    .await
    .unwrap();
    assert_eq!(third.added, 0);

    assert_eq!(
        changes(&mut tx).await,
        [
            "2026-03 ended end_date -> 2026-02-12",
            "2026-03 gone absent",
            "2026-03 moved_16_m point POINT(-70 47) -> POINT(-70 47.00015)",
            "2026-03 new_ended end_date -> 2026-02-20",
            "2026-03 returned absent",
            "2026-03 updated civic_number 10 -> 12 A",
            "2026-03 updated lot 1000001 -> 1000002",
            "2026-03 updated municipality 98795 -> 98798",
            "2026-03 updated postal_code A1A1A1 -> B2B2B2",
            "2026-03 updated street Rue des Tests -> Rue des Essais",
            "2026-03 updated unit -> 3",
            "2026-07 ended absent",
            "2026-07 moved_16_m absent",
            "2026-07 moved_6_m absent",
            "2026-07 new_ended absent",
            "2026-07 returned lot 1000001 -> 1000009",
            "2026-07 returned returned",
            "2026-07 updated absent",
        ]
    );
    // First and last versions, and last known state
    let history: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT CONCAT_WS(' ', identifiant_unique_adresse, to_char(first_version, 'YYYY-MM'), \
         COALESCE(to_char(last_version, 'YYYY-MM'), 'still'), numero_municipal, numero_municipal_suffixe, \
         numero_unite, odonyme_recompose_normal, municipality_code, ST_Y(geog::geometry)) FROM {} \
         ORDER BY identifiant_unique_adresse",
        get_full_address_history_table()
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        history,
        [
            "ended 2025-10 2026-03 10 Rue des Tests 98795 47",
            "gone 2025-10 2025-10 10 Rue des Tests 98795 47",
            "moved_16_m 2025-10 2026-03 10 Rue des Tests 98795 47.00015",
            "moved_6_m 2025-10 2026-03 10 Rue des Tests 98795 47.00005",
            "new 2026-03 still 10 Rue des Tests 98795 47",
            "new_ended 2026-03 2026-03 10 Rue des Tests 98795 47",
            "returned 2025-10 still 10 Rue des Tests 98795 47",
            "same 2025-10 still 10 Rue des Tests 98795 47",
            "updated 2025-10 2026-03 12 A 3 Rue des Essais 98798 47",
        ]
    );
    let row = sqlx::query(&format!(
        "SELECT string_agg(to_char(version, 'YYYY-MM-DD') || ' ' || address_count || ' ' || file_name, ', ' \
         ORDER BY version) AS versions, (SELECT date_creation::text FROM {} \
         WHERE identifiant_unique_adresse = 'same') AS created FROM {}",
        get_full_address_history_table(),
        get_full_address_versions_table()
    ))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        row.get::<String, _>("versions"),
        "2025-10-01 7 test/RQA.zip, 2026-03-01 7 test/RQA.zip, 2026-07-01 3 test/RQA.zip"
    );
    assert_eq!(row.get::<String, _>("created"), "2016-04-02");
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn test_add_version_refuses_out_of_order_versions() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    for version in ["20260201", "20260301"] {
        let mut tx = pool.begin().await.unwrap();
        empty_history(&mut tx).await;
        add(&mut tx, "20260301", &[address("a")]).await.unwrap();
        let error = add(&mut tx, version, &[address("a")]).await.unwrap_err();
        assert!(
            error.to_string().contains("2026-03-01"),
            "{version}: {error}"
        );
        tx.rollback().await.unwrap();
    }
}

#[tokio::test]
async fn test_load_snapshot_refuses_invalid_files() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    // (description, versions of the addresses, expected error)
    let cases: [(&str, &[&str], &str); 3] = [
        ("empty file", &[], "no address"),
        (
            "two versions",
            &["20260201", "20260301"],
            "several versions",
        ),
        ("no version", &[""], "version"),
    ];
    for (description, versions, expected) in cases {
        let mut tx = pool.begin().await.unwrap();
        load(&mut tx, "20260101", &[address("a")]).await.unwrap();
        sqlx::query("TRUNCATE pg_temp.loaded_file")
            .execute(&mut *tx)
            .await
            .unwrap();
        for (index, version) in versions.iter().enumerate() {
            sqlx::query(
                "INSERT INTO pg_temp.loaded_file (identifiant_unique_adresse, date_diffusion_version) \
                 VALUES ($1, $2)",
            )
            .bind(index.to_string())
            .bind(version)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        let error = load_snapshot(&mut tx, "pg_temp.loaded_file")
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "{description}: {error}"
        );
        tx.rollback().await.unwrap();
    }
}

#[tokio::test]
async fn test_check_snapshot() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    const IDS: [&str; 10] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    let all = IDS.map(address);
    let in_other_municipality = |a: FileAddress| FileAddress {
        municipality: "98798",
        ..a
    };
    let other_municipality = all.clone().map(in_other_municipality);
    let other_ids = ["k", "l", "m", "n", "o", "p", "q", "r", "s", "t"].map(address);
    let mut one_in_other_municipality = all.clone();
    one_in_other_municipality[0] = in_other_municipality(address("u"));
    struct Case<'a> {
        description: &'a str,
        previous: &'a [FileAddress],
        new: &'a [FileAddress],
        /// Parts of the expected messages
        expected: &'a [&'a str],
    }
    let cases = [
        Case {
            description: "first version",
            previous: &[],
            new: &all,
            expected: &[],
        },
        Case {
            description: "same addresses",
            previous: &all,
            new: &all,
            expected: &[],
        },
        Case {
            description: "fewer addresses",
            previous: &all,
            new: &all[..2],
            expected: &["2 addresses instead of 10"],
        },
        Case {
            description: "missing municipality",
            previous: &other_municipality,
            new: &other_ids,
            expected: &["98798"],
        },
        Case {
            description: "municipality merged with another one",
            previous: &other_municipality,
            new: &all,
            expected: &[],
        },
        Case {
            description: "missing municipality which had one address",
            previous: &one_in_other_municipality,
            new: &all,
            expected: &[],
        },
    ];
    for Case {
        description,
        previous,
        new,
        expected,
    } in cases
    {
        let mut tx = pool.begin().await.unwrap();
        empty_history(&mut tx).await;
        if !previous.is_empty() {
            add(&mut tx, "20260201", previous).await.unwrap();
        }
        load(&mut tx, "20260301", new).await.unwrap();
        let problems = check_snapshot(&mut tx, &latest_addresses_sql())
            .await
            .unwrap();
        assert_eq!(
            problems.len(),
            expected.len(),
            "{description}: {problems:?}"
        );
        for (problem, part) in problems.iter().zip(expected) {
            assert!(problem.contains(part), "{description}: {problem}");
        }
        tx.rollback().await.unwrap();
    }
}

/// Held by the tests of the files, which share their staging table
static STAGING_TABLE_LOCK: Mutex<()> = Mutex::const_new(());

/// Staging table of the files, see `load_file`
fn staging_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        staging_table_name(get_addresses_table())
    )
}

#[tokio::test]
async fn test_add_csv_file() {
    skip_if_no_integration_tests!();
    let _lock = STAGING_TABLE_LOCK.lock().await;
    let pool = common::create_test_pool().await;
    let directory = tempfile::tempdir().unwrap();
    let columns = [
        "identifiant_unique_adresse",
        "date_diffusion_version",
        "date_creation",
        "date_fin",
        "numero_municipal",
        "numero_municipal_suffixe",
        "numero_unite",
        "odonyme_recompose_normal",
        "code_postal",
        "code_municipalite",
        "numero_lot",
        "longitude",
        "latitude",
    ];
    let header = |separator: &str, quote: &str| {
        columns
            .map(|column| format!("{quote}{column}{quote}"))
            .join(separator)
    };
    // (file name, its contents): the formats of the versions of 2025 and of 2026, whose coordinates can differ in
    // their last decimals for the same point
    let cases = [
        (
            "RQA.csv",
            format!(
                "\u{feff}{}\na1;20251001;20160402;;10;;;Rue de l'Été;A1A1A1;01023;1 000 001;-70.50000000000001;47.50000000000001\n",
                header(";", "")
            ),
        ),
        (
            "CSV.csv",
            format!(
                "{}\n\"a1\",\"2025-10-01 00:00:00\",\"2016-04-02 00:00:00\",\"\",\"10\",\"\",\"\",\
                 \"Rue de l'Été\",\"A1A1A1\",\"01023\",\"1 000 001\",\"-70.5\",\"47.5\"\n",
                header(",", "\"")
            ),
        ),
    ];
    for (file_name, contents) in cases {
        let path = directory.path().join(file_name);
        std::fs::write(&path, contents).unwrap();
        let file = load_file(&path).unwrap();
        assert!(!file.is_gpkg);
        assert!(
            file.name.ends_with(&format!("/{file_name}")),
            "{}",
            file.name
        );

        let mut tx = pool.begin().await.unwrap();
        empty_history(&mut tx).await;
        let update = add_loaded_file(&mut tx, &file, false).await.unwrap();
        assert_eq!(update.version.to_string(), "2025-10-01");
        assert_eq!(update.added.unwrap().added, 1);
        assert!(!update.is_current_replaced);
        let state: String = sqlx::query_scalar(&format!(
            "SELECT CONCAT_WS(' | ', date_creation::date, numero_municipal, numero_municipal_suffixe, \
             numero_unite, odonyme_recompose_normal, code_postal, municipality_code, numero_lot, \
             ST_AsText(geog)) FROM {}",
            get_full_address_history_table()
        ))
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            state, "2016-04-02 | 10 | Rue de l'Été | A1A1A1 | 1023 | 1 000 001 | POINT(-70.5 47.5)",
            "{file_name}"
        );
        tx.rollback().await.unwrap();
    }
    sqlx::query(&format!("DROP TABLE {}", staging_table()))
        .execute(&pool)
        .await
        .unwrap();
}

/// Write a GPKG with one address of the version of November 2025, which ended on September 30 at the time
/// `end_time`. As the published file, it has typed dates, without time zone
fn write_gpkg(directory: &Path, end_time: &str) -> PathBuf {
    let csv = directory.join("source.csv");
    std::fs::write(
        &csv,
        format!(
            "identifiant_unique_adresse,date_diffusion_version,date_creation,date_fin,numero_municipal,\
             numero_municipal_suffixe,numero_unite,odonyme_recompose_normal,code_postal,code_municipalite,\
             numero_lot,longitude,latitude\n\
             a1,2025/11/01 00:00:00,2016/04/02 20:15:07,2025/09/30 {end_time},10,,,Rue des Tests,A1A1A1,\
             98795,1000001,-70.5,47.5\n"
        ),
    )
    .unwrap();
    std::fs::write(
        directory.join("source.csvt"),
        "String,DateTime,DateTime,DateTime,Integer,String,String,String,String,String,String,Real,Real",
    )
    .unwrap();
    let gpkg = directory.join("RQA.gpkg");
    let status = Command::new("ogr2ogr")
        .args(["-f", "GPKG", "-a_srs", "EPSG:4326"])
        .args(["-oo", "X_POSSIBLE_NAMES=longitude"])
        .args(["-oo", "Y_POSSIBLE_NAMES=latitude"])
        .args(["-oo", "KEEP_GEOM_COLUMNS=YES"])
        .args([&gpkg, &csv])
        .status()
        .unwrap();
    assert!(status.success());
    gpkg
}

/// The same dates are read in the text of a CSV file and in the typed columns of a GPKG
#[tokio::test]
async fn test_dates_of_csv_and_gpkg() {
    skip_if_no_integration_tests!();
    let _lock = STAGING_TABLE_LOCK.lock().await;
    let pool = common::create_test_pool().await;
    let directory = tempfile::tempdir().unwrap();
    // The day is not the one in UTC
    let gpkg = load_file(&write_gpkg(directory.path(), "22:16:16")).unwrap();
    assert!(gpkg.is_gpkg);

    let mut tx = pool.begin().await.unwrap();
    empty_history(&mut tx).await;
    let csv_address = FileAddress {
        end_date: "20250930221616",
        latitude: "47.5",
        ..address("a1")
    };
    add(&mut tx, "20251001", &[csv_address]).await.unwrap();
    let version = load_snapshot(&mut tx, &staging_table()).await.unwrap();
    assert_eq!(version.to_string(), "2025-11-01");
    add_version(&mut tx, version, &gpkg.name).await.unwrap();
    assert_eq!(
        changes(&mut tx).await,
        ["2025-11 a1 point POINT(-70 47.5) -> POINT(-70.5 47.5)"]
    );
    let dates: String = sqlx::query_scalar(&format!(
        "SELECT CONCAT_WS(' ', date_creation, date_fin) FROM {}",
        get_full_address_history_table()
    ))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(dates, "2016-04-02 2025-09-30");
    tx.rollback().await.unwrap();
    sqlx::query(&format!("DROP TABLE {}", staging_table()))
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_add_file_without_expected_column() {
    skip_if_no_integration_tests!();
    let _lock = STAGING_TABLE_LOCK.lock().await;
    let pool = common::create_test_pool().await;
    let mut tx = pool.begin().await.unwrap();
    for query in [
        format!("DROP TABLE IF EXISTS {}", staging_table()),
        format!(
            "CREATE TABLE {} (identifiant_unique_adresse text)",
            staging_table()
        ),
    ] {
        sqlx::query(&query).execute(&mut *tx).await.unwrap();
    }
    let file = LoadedFile {
        name: "test/RQA.csv".to_string(),
        is_gpkg: false,
    };
    let error = add_loaded_file(&mut tx, &file, false).await.unwrap_err();
    assert!(error.to_string().contains("numero_lot"), "{error}");
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn test_add_gpkg_replaces_current_addresses() {
    skip_if_no_integration_tests!();
    let _lock = STAGING_TABLE_LOCK.lock().await;
    let pool = common::create_test_pool().await;
    let mut tx = pool.begin().await.unwrap();
    empty_history(&mut tx).await;
    let addresses = get_full_addresses_table();
    let summaries = get_full_combined_street_validation_summaries_table();
    // Two municipalities validated on the current version, whose next version renames the street of 98795
    for query in [
        // As the connection of ogr2ogr
        "SET LOCAL TIME ZONE 'America/Toronto'".to_string(),
        format!("TRUNCATE {addresses}"),
        format!(
            "INSERT INTO {addresses} (identifiant_unique_adresse, date_diffusion_version, numero_municipal, \
             odonyme_recompose_normal, code_municipalite, municipality_code, longitude, latitude, geog) \
             SELECT code || '-10', '2026-09-01', 10, 'Rue des Tests', code, code::integer, -70, 47, \
             'POINT(-70 47)' FROM unnest(ARRAY['98795', '98798']) code"
        ),
        format!(
            "REFRESH MATERIALIZED VIEW {}",
            get_full_street_names_view()
        ),
        format!("DELETE FROM {summaries} WHERE municipality_code IN (98795, 98798)"),
        format!(
            "INSERT INTO {summaries} (municipality_code, summary) VALUES (98795, '{{}}'), (98798, '{{}}')"
        ),
        format!("DROP TABLE IF EXISTS {}", staging_table()),
        format!(
            "CREATE TABLE {} AS SELECT *, geog::geometry AS wkb_geometry FROM {addresses}",
            staging_table()
        ),
        format!(
            "UPDATE {} SET date_diffusion_version = '2027-01-01', odonyme_recompose_normal = \
             CASE code_municipalite WHEN '98795' THEN 'Rue des Essais' ELSE odonyme_recompose_normal END",
            staging_table()
        ),
    ] {
        sqlx::query(&query).execute(&mut *tx).await.unwrap();
    }
    let gpkg = LoadedFile {
        name: "2026-12-28/RQA_GPKG.zip".to_string(),
        is_gpkg: true,
    };

    // The same version as text does not have all the columns of the addresses table: it only fills the history
    let csv = LoadedFile {
        name: "test/RQA_CSV.zip".to_string(),
        is_gpkg: false,
    };
    let update = add_loaded_file(&mut tx, &csv, false).await.unwrap();
    assert!(update.added.is_some());
    assert!(!update.is_current_replaced);

    assert!(!has_file(&mut tx, &gpkg.name).await.unwrap());
    let update = add_loaded_file(&mut tx, &gpkg, false).await.unwrap();
    assert!(update.added.is_none());
    assert!(update.is_current_replaced);
    // The published file is not downloaded and loaded again
    assert!(has_file(&mut tx, &gpkg.name).await.unwrap());
    assert_eq!(update.municipalities_to_validate, [98795]);
    let current: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT CONCAT_WS(' ', a.municipality_code, date_diffusion_version::date, street_name) FROM {addresses} a \
         JOIN {} s ON s.municipality_code = a.municipality_code ORDER BY 1",
        get_full_street_names_view()
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        current,
        [
            "98795 2027-01-01 Rue des Essais",
            "98798 2027-01-01 Rue des Tests"
        ]
    );
    let validated: Vec<i32> = sqlx::query_scalar(&format!(
        "SELECT municipality_code FROM {summaries} WHERE municipality_code IN (98795, 98798)"
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    assert_eq!(validated, [98798]);

    // The addresses table already has this version
    let update = add_loaded_file(&mut tx, &gpkg, false).await.unwrap();
    assert!(update.added.is_none());
    assert!(!update.is_current_replaced);
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn test_new_published_file() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let router = Router::new().route(
        "/RQA.zip",
        get(async || [(header::LAST_MODIFIED, "Mon, 01 Jan 1900 12:00:00 GMT")]),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/RQA.zip", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let find = || new_published_file(&client, &url, Path::new("rqa"));

    let versions = get_full_address_versions_table();
    let delete_version = format!("DELETE FROM {versions} WHERE version = '1900-01-01'");
    sqlx::query(&delete_version).execute(&pool).await.unwrap();
    let before = find().await.unwrap();
    sqlx::query(&format!(
        "INSERT INTO {versions} (version, file_name, address_count) VALUES ('1900-01-01', '1900-01-01/RQA.zip', 0)"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let after = find().await.unwrap();
    sqlx::query(&delete_version).execute(&pool).await.unwrap();

    assert_eq!(before, Some(PathBuf::from("rqa/1900-01-01/RQA.zip")));
    assert_eq!(after, None);
}

/// The current addresses are not replaced by a GPKG with fewer addresses, even when the history cannot tell it: an empty
/// one, or one which has the version from a CSV file
#[tokio::test]
async fn test_incomplete_gpkg_does_not_replace_current_addresses() {
    skip_if_no_integration_tests!();
    let _lock = STAGING_TABLE_LOCK.lock().await;
    let pool = common::create_test_pool().await;
    let addresses = get_full_addresses_table();
    let file = |is_gpkg: bool| LoadedFile {
        name: "test/RQA.zip".to_string(),
        is_gpkg,
    };
    for has_version in [false, true] {
        let mut tx = pool.begin().await.unwrap();
        empty_history(&mut tx).await;
        for query in [
            // As the connection of ogr2ogr
            "SET LOCAL TIME ZONE 'America/Toronto'".to_string(),
            format!("TRUNCATE {addresses}"),
            format!(
                "INSERT INTO {addresses} (identifiant_unique_adresse, date_diffusion_version, numero_municipal, \
                 odonyme_recompose_normal, code_municipalite, municipality_code, longitude, latitude, geog) \
                 SELECT 'a' || civic, '2026-09-01', civic, 'Rue des Tests', '98795', 98795, -70, 47, \
                 'POINT(-70 47)' FROM generate_series(1, 5) civic"
            ),
            format!("DROP TABLE IF EXISTS {}", staging_table()),
            format!(
                "CREATE TABLE {} AS SELECT *, geog::geometry AS wkb_geometry FROM {addresses} \
                 WHERE numero_municipal = 1",
                staging_table()
            ),
            format!(
                "UPDATE {} SET date_diffusion_version = '2027-01-01'",
                staging_table()
            ),
        ] {
            sqlx::query(&query).execute(&mut *tx).await.unwrap();
        }
        if has_version {
            add_loaded_file(&mut tx, &file(false), false).await.unwrap();
        }
        let error = add_loaded_file(&mut tx, &file(true), false)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("1 addresses instead of 5"),
            "version in the history {has_version}: {error}"
        );
        let update = add_loaded_file(&mut tx, &file(true), true).await.unwrap();
        assert!(update.is_current_replaced);
        tx.rollback().await.unwrap();
    }
}

#[tokio::test]
async fn test_read_history_of_municipality() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let mut tx = pool.begin().await.unwrap();
    empty_history(&mut tx).await;
    assert_eq!(
        get_version_change_counts(98795, &mut *tx).await.unwrap(),
        []
    );

    let other_municipality = FileAddress {
        municipality: "98798",
        ..address("other_municipality")
    };
    let gone = FileAddress {
        civic: "12",
        suffix: "A",
        unit: "3",
        ..address("gone")
    };
    let same = address("same");
    for (version, addresses) in [
        (
            "20260201",
            vec![
                address("ended"),
                gone,
                same.clone(),
                other_municipality.clone(),
            ],
        ),
        (
            "20260301",
            vec![
                FileAddress {
                    end_date: "2026-02-12",
                    ..address("ended")
                },
                FileAddress {
                    civic: "8",
                    latitude: "47.00000",
                    ..address("new")
                },
                same.clone(),
            ],
        ),
        (
            "20260401",
            vec![
                FileAddress {
                    end_date: "2026-02-12",
                    ..address("ended")
                },
                FileAddress {
                    civic: "8",
                    latitude: "47.00015",
                    ..address("new")
                },
                same,
            ],
        ),
    ] {
        add(&mut tx, version, &addresses).await.unwrap();
    }
    // The current address with the civic number of the ended one
    sqlx::query(&format!(
        "INSERT INTO {} (identifiant_unique_adresse, municipality_code, numero_municipal, \
         odonyme_recompose_normal, geog) VALUES ('same', 98795, 10, 'Rue des Tests', \
         ST_GeogFromText('POINT(-70 47)'))",
        get_full_addresses_table()
    ))
    .execute(&mut *tx)
    .await
    .unwrap();

    let removed = get_removed_addresses_geojson(98795, &mut *tx)
        .await
        .unwrap();
    let properties: Vec<_> = removed["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| feature["properties"].clone())
        .collect();
    assert_eq!(
        properties,
        [
            json!({
                "adresse": "10 Rue des Tests",
                "etiquette": "10",
                "code_postal": "A1A1A1",
                "premiere_version": null,
                "derniere_version": null,
                "version_suivante": null,
                "date_fin": "2026-02-12",
                "remplacee": true,
                "identifiant_unique_adresse": "ended",
            }),
            json!({
                "adresse": "3-12A Rue des Tests",
                "etiquette": "3-12A",
                "code_postal": "A1A1A1",
                "premiere_version": null,
                "derniere_version": "2026-02-01",
                "version_suivante": "2026-03-01",
                "date_fin": null,
                "remplacee": false,
                "identifiant_unique_adresse": "gone",
            }),
        ]
    );
    assert_eq!(
        removed["features"][0]["geometry"]["coordinates"],
        json!([-70, 47])
    );

    // The first version is not a change, and the addresses of the other municipality are left out
    let counts: Vec<String> = get_version_change_counts(98795, &mut *tx)
        .await
        .unwrap()
        .iter()
        .map(|version| format!("{} {:?}", version.version, version.counts))
        .collect();
    assert_eq!(
        counts,
        [
            r#"2026-03-01 {"absent": 1, "added": 1, "end_date": 1}"#,
            r#"2026-04-01 {"point": 1}"#,
        ]
    );
    let changes: Vec<String> = get_address_changes(98795, &mut *tx)
        .await
        .unwrap()
        .iter()
        .map(|change| {
            format!(
                "{} {} {} {:?} {:?}",
                change.version, change.address, change.kind, change.old_value, change.new_value
            )
        })
        .collect();
    assert_eq!(
        changes,
        [
            "2026-03-01 8 Rue des Tests added None None",
            r#"2026-03-01 10 Rue des Tests end_date None Some("2026-02-12")"#,
            "2026-03-01 3-12A Rue des Tests absent None None",
            r#"2026-04-01 8 Rue des Tests point None Some("17")"#,
        ]
    );
    tx.rollback().await.unwrap();
}
