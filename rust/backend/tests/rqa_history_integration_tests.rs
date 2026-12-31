//! History of the RQA addresses through its versions. Each test runs in a transaction rolled back at its end, with
//! an empty history.

mod common;

use backend::db::rqa::address_versions::{
    add_version, check_snapshot, latest_addresses_sql, load_snapshot, AddedVersion,
};
use backend::db::rqa::connection::{
    get_full_address_changes_table, get_full_address_history_table, get_full_address_versions_table,
};
use sqlx::{PgConnection, Row};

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
