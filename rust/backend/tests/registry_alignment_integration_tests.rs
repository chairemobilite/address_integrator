mod common;

// Alignment of the property registry units on their doors: lots of the cadastre, content of a tile, sectors and saved
// points. The cadastre and the units are made up, in the Atlantic Ocean, and deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test registry_alignment_integration_tests -- --test-threads=1

use backend::db::cadastre::lots::{lots_in_bounds, Bounds, LotState};
use sqlx::{Pool, Postgres};

/// Schema of the test cadastre, created and deleted by the tests
const CADASTRE_SCHEMA: &str = "test_cadastre";
/// South-west corner of the test area
const ORIGIN: (f64, f64) = (-50.0, 47.0);
/// Side of the test area, in thousandths of a degree
const AREA_SIDE: f64 = 10.0;
/// Test area
const BOUNDS: Bounds = [
    ORIGIN.0,
    ORIGIN.1,
    ORIGIN.0 + AREA_SIDE / 1000.0,
    ORIGIN.1 + AREA_SIDE / 1000.0,
];

/// Rectangle: west and south from `ORIGIN`, width and height, in thousandths of a degree
type Rectangle = (f64, f64, f64, f64);

/// Test database, with the names of the test cadastre, whose tables are deleted
async fn test_pool() -> Pool<Postgres> {
    for (key, value) in [
        ("TEST_DB_CADASTRE_SCHEMA", CADASTRE_SCHEMA),
        ("TEST_DB_CADASTRE_TABLE_LOTS", "lots"),
        ("TEST_DB_CADASTRE_FORMER_SCHEMA", CADASTRE_SCHEMA),
        ("TEST_DB_CADASTRE_FORMER_TABLE_LOTS", "former_lots"),
        ("TEST_DB_CADASTRE_FORMER_YEAR", "2025"),
    ] {
        std::env::set_var(key, value);
    }
    let pool = common::create_test_pool().await;
    delete_cadastre(&pool).await;
    pool
}

async fn execute(pool: &Pool<Postgres>, sql: &str) {
    sqlx::raw_sql(sql).execute(pool).await.unwrap();
}

async fn delete_cadastre(pool: &Pool<Postgres>) {
    execute(
        pool,
        &format!("DROP SCHEMA IF EXISTS {CADASTRE_SCHEMA} CASCADE"),
    )
    .await;
}

/// WKT of a rectangle, as the shapes of the cadastre
fn multi_polygon((west, south, width, height): Rectangle) -> String {
    let (west, south) = (ORIGIN.0 + west / 1000.0, ORIGIN.1 + south / 1000.0);
    let (east, north) = (west + width / 1000.0, south + height / 1000.0);
    format!(
        "SRID=4326;MULTIPOLYGON((({west} {south}, {east} {south}, {east} {north}, {west} {north}, {west} {south})))"
    )
}

/// Replace the test cadastre by these lots
///
/// * `lots` - Number and shape of the lots
/// * `former_lots` - Number, shape and owners of the former lots, no table when None
async fn create_cadastre(
    pool: &Pool<Postgres>,
    lots: &[(&str, Rectangle)],
    former_lots: Option<&[(&str, Option<Rectangle>, &str)]>,
) {
    delete_cadastre(pool).await;
    execute(
        pool,
        &format!(
            "CREATE SCHEMA {CADASTRE_SCHEMA}; \
             CREATE TABLE {CADASTRE_SCHEMA}.lots (no_lot varchar(10), shape geometry(MultiPolygon, 4326))"
        ),
    )
    .await;
    for (number, rectangle) in lots {
        sqlx::query(&format!(
            "INSERT INTO {CADASTRE_SCHEMA}.lots VALUES ($1, $2::geometry)"
        ))
        .bind(number)
        .bind(multi_polygon(*rectangle))
        .execute(pool)
        .await
        .unwrap();
    }
    let Some(former_lots) = former_lots else {
        return;
    };
    execute(
        pool,
        &format!(
            "CREATE TABLE {CADASTRE_SCHEMA}.former_lots \
             (no_lot varchar(10), shape geometry(MultiPolygon, 4326), proprios text)"
        ),
    )
    .await;
    for (number, rectangle, owners) in former_lots {
        sqlx::query(&format!(
            "INSERT INTO {CADASTRE_SCHEMA}.former_lots VALUES ($1, $2::geometry, $3)"
        ))
        .bind(number)
        .bind(rectangle.map(multi_polygon))
        .bind(owners)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn test_lots_in_bounds() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    assert_eq!(
        lots_in_bounds(BOUNDS).await.unwrap(),
        None,
        "without cadastre"
    );

    struct Case {
        description: &'static str,
        lots: &'static [(&'static str, Rectangle)],
        former_lots: Option<&'static [(&'static str, Option<Rectangle>, &'static str)]>,
        /// Number, state and owners, by number
        expected: &'static [(&'static str, LotState, &'static [&'static str])],
    }
    let cases = [
        Case {
            description: "no former lots",
            lots: &[("1", (1.0, 1.0, 2.0, 2.0)), ("2", (3.0, 1.0, 2.0, 2.0))],
            former_lots: None,
            expected: &[("1", LotState::Current, &[]), ("2", LotState::Current, &[])],
        },
        Case {
            description: "same number in both",
            lots: &[("1", (1.0, 1.0, 2.0, 2.0))],
            former_lots: Some(&[("1", Some((1.0, 1.0, 2.0, 2.0)), "Proprio A|Proprio B")]),
            expected: &[("1", LotState::Current, &["Proprio A", "Proprio B"])],
        },
        Case {
            description: "divided lot",
            lots: &[("2", (1.0, 1.0, 1.0, 2.0)), ("3", (2.0, 1.0, 1.0, 2.0))],
            former_lots: Some(&[("1", Some((1.0, 1.0, 2.0, 2.0)), "Proprio A")]),
            expected: &[
                ("1", LotState::Gone, &["Proprio A"]),
                ("2", LotState::New, &["Proprio A"]),
                ("3", LotState::New, &["Proprio A"]),
            ],
        },
        Case {
            description: "merged lots, one owner in both",
            lots: &[("3", (1.0, 1.0, 2.0, 2.0))],
            former_lots: Some(&[
                ("1", Some((1.0, 1.0, 1.0, 2.0)), "Proprio A|Proprio B"),
                ("2", Some((2.0, 1.0, 1.0, 2.0)), "Proprio B|Proprio C"),
            ]),
            expected: &[
                ("1", LotState::Gone, &["Proprio A", "Proprio B"]),
                ("2", LotState::Gone, &["Proprio B", "Proprio C"]),
                ("3", LotState::New, &["Proprio A", "Proprio B", "Proprio C"]),
            ],
        },
        Case {
            description: "neighbour over 1 % of the new lot",
            lots: &[("2", (1.0, 1.0, 2.0, 2.0)), ("9", (3.0, 1.0, 2.0, 2.0))],
            former_lots: Some(&[
                ("1", Some((1.0, 1.0, 2.0, 2.0)), "Proprio A"),
                ("9", Some((2.98, 1.0, 2.0, 2.0)), "Proprio Z"),
            ]),
            expected: &[
                ("1", LotState::Gone, &["Proprio A"]),
                ("2", LotState::New, &["Proprio A"]),
                ("9", LotState::Current, &["Proprio Z"]),
            ],
        },
        Case {
            description: "former lots without shape",
            lots: &[("1", (1.0, 1.0, 2.0, 2.0))],
            former_lots: Some(&[("1", None, "Proprio A"), ("2", None, "Proprio B")]),
            expected: &[("1", LotState::Current, &["Proprio A"])],
        },
        Case {
            description: "empty owners, and lots outside the area",
            lots: &[("1", (1.0, 1.0, 2.0, 2.0)), ("8", (20.0, 1.0, 2.0, 2.0))],
            former_lots: Some(&[
                ("1", Some((1.0, 1.0, 2.0, 2.0)), "| Proprio A |"),
                ("7", Some((20.0, 1.0, 2.0, 2.0)), "Proprio B"),
            ]),
            expected: &[("1", LotState::Current, &["Proprio A"])],
        },
    ];
    for case in cases {
        create_cadastre(&pool, case.lots, case.former_lots).await;
        let mut lots = lots_in_bounds(BOUNDS).await.unwrap().unwrap();
        lots.sort_by(|a, b| a.number.cmp(&b.number));
        let lots: Vec<_> = lots
            .into_iter()
            .map(|lot| (lot.number, lot.state, lot.owners))
            .collect();
        let expected: Vec<_> = case
            .expected
            .iter()
            .map(|(number, state, owners)| {
                (
                    number.to_string(),
                    *state,
                    owners.iter().map(|owner| owner.to_string()).collect(),
                )
            })
            .collect::<Vec<(String, LotState, Vec<String>)>>();
        assert_eq!(lots, expected, "{}", case.description);
    }
    delete_cadastre(&pool).await;
}

#[tokio::test]
async fn test_lots_in_bounds_shape() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    // Half of the lot is west of the area: its whole shape is sent
    create_cadastre(&pool, &[("1", (-1.0, 1.0, 2.0, 2.0))], None).await;
    let lots = lots_in_bounds(BOUNDS).await.unwrap().unwrap();
    assert_eq!(
        lots[0].shape,
        serde_json::json!([[[
            [-50.001, 47.001],
            [-49.999, 47.001],
            [-49.999, 47.003],
            [-50.001, 47.003],
            [-50.001, 47.001]
        ]]])
    );
    delete_cadastre(&pool).await;
}
