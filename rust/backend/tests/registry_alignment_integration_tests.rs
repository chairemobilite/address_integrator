mod common;

// Alignment of the property registry units on their doors: lots of the cadastre, content of a tile, sectors and saved
// points. The cadastre and the units are made up, in the Atlantic Ocean, and deleted before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test registry_alignment_integration_tests -- --test-threads=1

use backend::db::cadastre::lots::{lots_in_bounds, Bounds, LotState};
use backend::db::combined::address_decisions::{
    decide_address, get_pr_address_decisions, unaccept_osm_address, undo_address_action,
    undo_address_report, unforce_osm_address, AddressAction, DecidedAddress, PrAddressKey,
};
use backend::db::combined::connection::{
    get_full_combined_address_decisions_table, get_full_combined_addresses_to_process_table,
    get_full_combined_checked_warnings_table, get_full_combined_ignored_addresses_table,
    get_full_combined_separated_units_table, get_full_combined_street_source_links_table,
    get_full_combined_streets_table,
};
use backend::db::combined::matched_addresses::AddressProblem;
use backend::db::combined::registry_alignment::addresses::{Address, AddressSource};
use backend::db::combined::registry_alignment::decisions::{
    decide, undo_decision, DoorAddresses, DoorDecision, Postponed, Remark,
};
use backend::db::combined::registry_alignment::details::{
    address_details, AddressDetails, DgeqAddressDetails,
};
use backend::db::combined::registry_alignment::new_units::{place_new_units, NewUnitsReport};
use backend::db::combined::registry_alignment::points::{
    save_points, MovedRqaPoint, RqaPointMove, UnitsPoint,
};
use backend::db::combined::registry_alignment::sector::{sector_at, sector_named, Sector};
use backend::db::combined::registry_alignment::tile::{
    registry_tile, DestroyedAddress, RegistryUnit, RemovedAddress, RqaLink, RqaPoint,
};
use backend::db::combined::registry_alignment::to_process::{
    saved_addresses_to_process, sector_addresses_to_process,
};
use backend::db::combined::registry_alignment::warnings::{
    check_warning, sector_warnings, Warning, WarningKind, WarningSource,
};
use backend::db::dgeq::connection::{
    get_full_addresses_table as get_full_dgeq_table, get_full_element_code_values_table,
    get_schema as get_dgeq_schema,
};
use backend::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_table;
use backend::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table, get_schema as get_property_registry_schema,
};
use backend::db::quebec_municipalities::connection::{
    get_full_boroughs_table, get_full_districts_table, get_full_municipalities_table,
};
use backend::db::rqa::address_history::AddressChange;
use backend::db::rqa::connection::{
    get_full_address_changes_table, get_full_address_history_table,
    get_full_address_versions_table, get_full_addresses_table as get_full_rqa_table,
    get_full_moved_points_table,
};
use backend::db::rqa::reports::get_reports_geojson;
use chrono::NaiveDate;
use serde_json::json;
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

/// Start of the `id_provinc` of the test units and of the ids of the test RQA addresses
const ID_PREFIX: &str = "test-align-";
/// Code of the generic `Rue` added by the tests
const STREET_CODE: &str = "ZZ";
/// Description of the use codes added by the tests
const TEST_USE: &str = "test-align";

/// Rectangle: west and south from `ORIGIN`, width and height, in thousandths of a degree
type Rectangle = (f64, f64, f64, f64);

/// Test database, with the names of the test cadastre, without any test lot, unit, RQA address,
/// street or municipality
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
    delete_units(&pool).await;
    delete_streets(&pool).await;
    delete_municipalities(&pool).await;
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

fn use_codes_table() -> String {
    format!(
        "{}.property_registry_lookups_code_utilisation",
        get_property_registry_schema()
    )
}

fn generics_table() -> String {
    format!(
        "{}.property_registry_lookups_code_generique_adresse",
        get_property_registry_schema()
    )
}

async fn delete_units(pool: &Pool<Postgres>) {
    execute(
        pool,
        &format!(
            "DELETE FROM {unit_addresses} WHERE id_provinc LIKE '{ID_PREFIX}%'; \
             DELETE FROM {units} WHERE id_provinc LIKE '{ID_PREFIX}%'; \
             DELETE FROM {rqa} WHERE identifiant_unique_adresse LIKE '{ID_PREFIX}%'; \
             DELETE FROM {moved} WHERE identifiant_unique_adresse LIKE '{ID_PREFIX}%'; \
             DELETE FROM {changes} WHERE identifiant_unique_adresse LIKE '{ID_PREFIX}%'; \
             DELETE FROM {history} WHERE identifiant_unique_adresse LIKE '{ID_PREFIX}%'; \
             DELETE FROM {versions} WHERE file_name = '{ID_PREFIX}'; \
             DELETE FROM {separated} WHERE id_provinc LIKE '{ID_PREFIX}%'; \
             DELETE FROM {osm} WHERE osm_id LIKE '{ID_PREFIX}%'; \
             DELETE FROM {checked} WHERE source_id LIKE '{ID_PREFIX}%'; \
             DELETE FROM {decisions} WHERE source_id LIKE '{ID_PREFIX}%'; \
             DELETE FROM {generics} WHERE code = '{STREET_CODE}'; \
             DELETE FROM {codes} WHERE descriptio = '{TEST_USE}'",
            units = get_full_property_registry_table(),
            unit_addresses = get_full_pr_addresses_table(),
            rqa = get_full_rqa_table(),
            moved = get_full_moved_points_table(),
            changes = get_full_address_changes_table(),
            history = get_full_address_history_table(),
            versions = get_full_address_versions_table(),
            separated = get_full_combined_separated_units_table(),
            osm = get_full_osm_table(),
            checked = get_full_combined_checked_warnings_table(),
            decisions = get_full_combined_address_decisions_table(),
            generics = generics_table(),
            codes = use_codes_table(),
        ),
    )
    .await;
}

/// Location, in thousandths of a degree from `ORIGIN`
type Place = (f64, f64);

fn lon_lat((x, y): Place) -> (f64, f64) {
    (ORIGIN.0 + x / 1000.0, ORIGIN.1 + y / 1000.0)
}

/// Add a house to the property registry
///
/// * `id` - `id_provinc` after `ID_PREFIX`
/// * `changes` - SQL assignments of its other columns, ex: `code_utilisation = 4500`, applied after its insertion
async fn add_unit(pool: &Pool<Postgres>, id: &str, place: Place, changes: &str) {
    let (lon, lat) = lon_lat(place);
    let codes = use_codes_table();
    let units = get_full_property_registry_table();
    // The insertion of a unit flags it as aligned (a trigger): not flagged at first
    execute(
        pool,
        &format!(
            "INSERT INTO {codes} (code, descriptio) \
             SELECT c, '{TEST_USE}' \
             FROM unnest(ARRAY[1000, 4111, 4215, 4499, 4500, 4599, 4600, 9100, 9900]) AS c \
             WHERE c NOT IN (SELECT code FROM {codes}); \
             INSERT INTO {units} (id_provinc, code_utilisation, value_building, geog) \
             VALUES ('{ID_PREFIX}{id}', 1000, 250000, ST_Point({lon}, {lat}, 4326)::geography); \
             UPDATE {units} SET geog_changed_entrance_aligned = NULL WHERE id_provinc = '{ID_PREFIX}{id}'; \
             UPDATE {units} SET {changes} WHERE id_provinc = '{ID_PREFIX}{id}'"
        ),
    )
    .await;
}

/// Add an address to a unit
///
/// * `columns` - Names of its columns after `address_`, ex: `civic_number_start, app_number`
/// * `values` - Their SQL values
async fn add_unit_address(pool: &Pool<Postgres>, id: &str, columns: &str, values: &str) {
    let columns: Vec<String> = columns
        .split(", ")
        .map(|column| format!("address_{column}"))
        .collect();
    execute(
        pool,
        &format!(
            "INSERT INTO {} (id_provinc, {}) VALUES ('{ID_PREFIX}{id}', {values})",
            get_full_pr_addresses_table(),
            columns.join(", ")
        ),
    )
    .await;
}

/// Add an address to the RQA
///
/// * `id` - Id after `ID_PREFIX`
/// * `changes` - SQL assignments of its other columns, applied after its insertion
async fn add_rqa_address(pool: &Pool<Postgres>, id: &str, place: Place, changes: &str) {
    let (lon, lat) = lon_lat(place);
    let table = get_full_rqa_table();
    execute(
        pool,
        &format!(
            "INSERT INTO {table} (identifiant_unique_adresse, numero_municipal, odonyme_recompose_normal, \
             categorie, geog) \
             VALUES ('{ID_PREFIX}{id}', 12, 'Rue A', 'RESI', ST_Point({lon}, {lat}, 4326)::geography); \
             UPDATE {table} SET {changes} WHERE identifiant_unique_adresse = '{ID_PREFIX}{id}'"
        ),
    )
    .await;
}

/// Move a RQA address to another point, linked to the unit `unit`, the lot `1 234 567` and the OSM node 42
async fn move_rqa_address(pool: &Pool<Postgres>, id: &str, place: Place) {
    let (lon, lat) = lon_lat(place);
    execute(
        pool,
        &format!(
            "INSERT INTO {} (identifiant_unique_adresse, geog, id_provinc, no_lot, osm_node_id) \
             VALUES ('{ID_PREFIX}{id}', ST_Point({lon}, {lat}, 4326)::geography, 'unit', '1 234 567', 42)",
            get_full_moved_points_table()
        ),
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

#[tokio::test]
async fn test_registry_tile_units() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    // (id, changes of a house, sent)
    let cases = [
        ("house", "code_utilisation = 1000", true),
        ("parking", "code_utilisation = 4215", false),
        ("railway", "code_utilisation = 4111", false),
        ("vacant", "code_utilisation = 9100", false),
        ("vacant-other", "code_utilisation = 9900", false),
        ("road-first", "code_utilisation = 4500", false),
        ("road-last", "code_utilisation = 4599", false),
        ("before-roads", "code_utilisation = 4499", true),
        ("after-roads", "code_utilisation = 4600", true),
        ("ignored", "is_ignored = true", false),
        (
            "no-building",
            "code_utilisation = 4600, value_building = 0, building_flats = NULL",
            false,
        ),
        ("aligned", "geog_changed_entrance_aligned = true", true),
        ("not-aligned", "geog_changed_entrance_aligned = false", true),
    ];
    for (index, (id, changes, _)) in cases.iter().enumerate() {
        add_unit(&pool, id, (1.0 + index as f64 / 10.0, 1.0), changes).await;
    }
    add_unit(&pool, "outside", (20.0, 1.0), "code_utilisation = 1000").await;
    execute(
        &pool,
        &format!(
            "INSERT INTO {} (id_provinc) VALUES ('{ID_PREFIX}aligned')",
            get_full_combined_separated_units_table()
        ),
    )
    .await;
    let units = registry_tile(BOUNDS).await.unwrap().units;
    let mut expected: Vec<String> = cases
        .iter()
        .filter(|(_, _, sent)| *sent)
        .map(|(id, _, _)| format!("{ID_PREFIX}{id}"))
        .collect();
    expected.sort();
    let ids: Vec<&String> = units.iter().map(|unit| &unit.id).collect();
    assert_eq!(ids, expected.iter().collect::<Vec<_>>());
    for (id, aligned, separated) in [
        ("house", None, false),
        ("aligned", Some(true), true),
        ("not-aligned", Some(false), false),
    ] {
        let id = format!("{ID_PREFIX}{id}");
        let unit = units.iter().find(|unit| unit.id == id).unwrap();
        assert_eq!((unit.aligned, unit.separated), (aligned, separated), "{id}");
    }
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_registry_tile_unit_civics() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    let number = "civic_number_start";
    let range = "civic_number_start, civic_letter_start, civic_number_end, civic_letter_end";
    /// Columns and values of an address
    type Address = (&'static str, &'static str);
    // (id, its addresses, expected civic number)
    let cases: [(&str, &[Address], Option<&str>); 13] = [
        ("number", &[(number, "12")], Some("12")),
        (
            "apartment",
            &[("civic_number_start, app_number", "12, '407'")],
            Some("12"),
        ),
        ("suffix", &[(range, "12, 'a', NULL, NULL")], Some("12A")),
        ("dash-suffix", &[(range, "12, '-A', 12, '-A'")], Some("12A")),
        ("numeric", &[(range, "12, '1', 12, '4'")], Some("12")),
        ("same-end", &[(range, "12, NULL, 12, NULL")], Some("12")),
        ("range", &[(range, "12, NULL, 14, NULL")], None),
        ("letter-range", &[(range, "12, NULL, 12, 'B'")], None),
        ("same-twice", &[(number, "12"), (number, "12")], Some("12")),
        ("two-numbers", &[(number, "12"), (number, "14")], None),
        ("corner", &[(number, "NULL"), (number, "12")], Some("12")),
        (
            "corner-range",
            &[(range, "12, NULL, 14, NULL"), (number, "0")],
            None,
        ),
        ("none", &[], None),
    ];
    for (index, (id, addresses, _)) in cases.iter().enumerate() {
        let place = (1.0 + index as f64 / 10.0, 1.0);
        add_unit(&pool, id, place, "code_utilisation = 1000").await;
        for (columns, values) in *addresses {
            add_unit_address(&pool, id, columns, values).await;
        }
    }
    let units = registry_tile(BOUNDS).await.unwrap().units;
    for (id, _, expected) in cases {
        let unit_id = format!("{ID_PREFIX}{id}");
        let unit = units.iter().find(|unit| unit.id == unit_id).unwrap();
        assert_eq!(unit.civic.as_deref(), expected, "{id}");
    }
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_registry_tile_unit_attributes() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_unit(
        &pool,
        "all",
        (1.0, 1.0),
        "building_flats = 6, building_rental_rooms = 2, building_non_flats_spaces = 1, building_levels = 3, \
         building_start_date = 1965, building_levels_area_sq_m = 812.4, land_area_sq_m = 1010.25, \
         code_utilisation_description = 'Logement', geog_approximate = true, geog_approximate_max_error_distance_m = 30",
    )
    .await;
    for number in [3, 1, 3] {
        let values = format!("{number}, 'RUE A'");
        add_unit_address(&pool, "all", "civic_number_start, street_name", &values).await;
    }
    add_unit(&pool, "none", (2.0, 1.0), "value_building = NULL").await;
    let (lon, lat) = lon_lat((1.0, 1.0));
    let (other_lon, other_lat) = lon_lat((2.0, 1.0));
    assert_eq!(
        registry_tile(BOUNDS).await.unwrap().units,
        [
            RegistryUnit {
                id: format!("{ID_PREFIX}all"),
                lon,
                lat,
                aligned: None,
                separated: false,
                approximate: true,
                max_error_m: Some(30),
                flats: Some(6),
                rental_rooms: Some(2),
                other_spaces: Some(1),
                levels: Some(3),
                built_year: Some(1965),
                levels_area_m2: Some(812.4),
                land_area_m2: Some(1010.25),
                building_value: Some(250000),
                use_code: Some(1000),
                use_description: Some("Logement".to_string()),
                addresses: vec![
                    address("3 RUE A", None, &["3"], &[]),
                    address("1 RUE A", None, &["1"], &[]),
                ],
                civic: None,
                postponed: None,
                remarks: vec![],
            },
            RegistryUnit {
                id: format!("{ID_PREFIX}none"),
                lon: other_lon,
                lat: other_lat,
                aligned: None,
                separated: false,
                approximate: false,
                max_error_m: None,
                flats: None,
                rental_rooms: None,
                other_spaces: None,
                levels: None,
                built_year: None,
                levels_area_m2: None,
                land_area_m2: None,
                building_value: None,
                use_code: Some(1000),
                use_description: None,
                addresses: vec![],
                civic: None,
                postponed: None,
                remarks: vec![],
            },
        ]
    );
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_registry_tile_rqa_points() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    for (id, place, changes) in [
        (
            "unit-2",
            (1.0, 1.0),
            "numero_unite = '2', numero_lot = '1234567,1234568,'",
        ),
        (
            "unit-1",
            (1.0, 1.0),
            "numero_unite = '1', numero_lot = '1234567;234569'",
        ),
        (
            "unit-3",
            (1.0, 1.0),
            "numero_unite = '3', categorie = 'COMM'",
        ),
        ("without-unit", (1.0, 1.0), "numero_unite = NULL"),
        ("suffix", (2.0, 1.0), "numero_municipal_suffixe = 'a'"),
        ("number", (3.5, 1.0), "numero_municipal_suffixe = '1'"),
        (
            "no-number",
            (4.0, 1.0),
            "numero_municipal = NULL, numero_lot = ''",
        ),
        ("ended", (3.0, 1.0), "date_fin = '2026-01-01'"),
        ("outside", (20.0, 1.0), "numero_municipal = 99"),
    ] {
        add_rqa_address(&pool, id, place, changes).await;
    }
    let point = |ids: &[&str], place, civic: Option<&str>, text: &str, lots: &[&str]| {
        let (lon, lat) = lon_lat(place);
        RqaPoint {
            ids: ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect(),
            lon,
            lat,
            civic: civic.map(str::to_string),
            address: address(text, None, civic.as_slice(), &[]),
            category: Some("RESI".to_string()),
            unit_count: 0,
            declared_lots: lots.iter().map(|lot| lot.to_string()).collect(),
            link: None,
            osm_tags: None,
            postponed: None,
            remarks: vec![],
        }
    };
    assert_eq!(
        rqa_points_from_west().await,
        [
            RqaPoint {
                unit_count: 3,
                ..point(
                    &["unit-1", "unit-2", "unit-3", "without-unit"],
                    (1.0, 1.0),
                    Some("12"),
                    "12 Rue A",
                    &["1 234 567", "1 234 568", "234 569"]
                )
            },
            point(&["suffix"], (2.0, 1.0), Some("12A"), "12A Rue A", &[]),
            point(&["number"], (3.5, 1.0), Some("12 1"), "12 1 Rue A", &[]),
            point(&["no-number"], (4.0, 1.0), None, "Rue A", &[]),
        ]
    );
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_registry_tile_destroyed_addresses() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    let destroyed = "etat = 'Détruite', date_fin";
    for (id, place, changes) in [
        ("unit-2", (1.0, 1.0), format!("{destroyed} = '2026-02-01', numero_unite = '2'")),
        ("unit-1", (1.0, 1.0), format!("{destroyed} = '2026-01-01', numero_unite = '1'")),
        ("suffix", (2.0, 1.0), format!("{destroyed} = '2026-02-01', numero_municipal_suffixe = 'A'")),
        // The RQA still has this address, at another point
        ("replaced", (3.0, 1.0), format!("{destroyed} = '2026-02-01', numero_municipal = 14")),
        ("current", (3.5, 1.0), "numero_municipal = 14".to_string()),
        // The other street, municipality and suffix of the current addresses are other addresses
        ("other-street", (4.0, 1.0), format!("{destroyed} = '2026-02-01', numero_municipal = 14, odonyme_recompose_normal = 'Rue B'")),
        ("other-city", (5.0, 1.0), format!("{destroyed} = '2026-02-01', numero_municipal = 14, municipality_code = {MERGED_CITY}")),
        ("later", (6.0, 1.0), format!("{destroyed} = now() + interval '1 day', numero_municipal = 16")),
        ("out", (10.0, 1.0), format!("{destroyed} = '2026-02-01', numero_municipal = 18")),
    ] {
        add_rqa_address(&pool, id, place, &changes).await;
    }

    let mut tile = registry_tile(BOUNDS).await.unwrap();
    tile.destroyed_addresses
        .sort_by(|a, b| a.lon.total_cmp(&b.lon));
    let address = |id: &str, place: Place, text: &str| {
        let (lon, lat) = lon_lat(place);
        DestroyedAddress {
            id: format!("{ID_PREFIX}{id}"),
            lon,
            lat,
            text: text.to_string(),
            destroyed_on: "2026-02-01".to_string(),
        }
    };
    assert_eq!(
        tile.destroyed_addresses,
        [
            address("unit-1", (1.0, 1.0), "12 Rue A"),
            address("suffix", (2.0, 1.0), "12A Rue A"),
            address("other-street", (4.0, 1.0), "14 Rue B"),
            address("other-city", (5.0, 1.0), "14 Rue A"),
        ]
    );
    delete_units(&pool).await;
}

/// Versions of the history added by the tests, older than any real one
const VERSIONS: [&str; 3] = ["1900-01-01", "1900-02-01", "1900-04-01"];

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

async fn add_versions(pool: &Pool<Postgres>) {
    for version in VERSIONS {
        execute(
            pool,
            &format!(
                "INSERT INTO {} (version, file_name, address_count) VALUES ('{version}', '{ID_PREFIX}', 0)",
                get_full_address_versions_table()
            ),
        )
        .await;
    }
}

/// Add to the history the address `12 Rue A`, in all its versions, then change some of its columns, e.g.
/// `last_version = '1900-01-01'`
async fn add_to_history(pool: &Pool<Postgres>, id: &str, place: Place, changes: &str) {
    let (lon, lat) = lon_lat(place);
    let history = get_full_address_history_table();
    execute(
        pool,
        &format!(
            "INSERT INTO {history} (identifiant_unique_adresse, first_version, numero_municipal, \
             odonyme_recompose_normal, geog) \
             VALUES ('{ID_PREFIX}{id}', '{}', 12, 'Rue A', 'POINT({lon} {lat})'); \
             UPDATE {history} SET {changes} WHERE identifiant_unique_adresse = '{ID_PREFIX}{id}'",
            VERSIONS[0]
        ),
    )
    .await;
}

#[tokio::test]
async fn test_registry_tile_removed_addresses() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_versions(&pool).await;
    let [first, second, _] = VERSIONS;
    let removed = format!("last_version = '{first}'");
    for (id, place, changes) in [
        ("unit-2", (1.0, 1.0), format!("{removed}, numero_unite = '2'")),
        ("unit-1", (1.0, 1.0), format!("first_version = '{second}', last_version = '{second}', numero_unite = '1'")),
        ("destroyed", (2.0, 1.0), format!("first_version = '{second}', last_version = '{second}', date_fin = '1900-01-15', numero_municipal_suffixe = 'A'")),
        ("no-number", (3.0, 1.0), format!("{removed}, numero_municipal = NULL")),
        // The RQA still has these numbers, under another id, the second one as destroyed
        ("replaced", (4.0, 1.0), format!("{removed}, numero_municipal = 14")),
        ("still-destroyed", (5.0, 1.0), format!("{removed}, numero_municipal = 16")),
        ("other-street", (6.0, 1.0), format!("{removed}, numero_municipal = 14, odonyme_recompose_normal = 'Rue B'")),
        ("in-latest", (7.0, 1.0), "numero_municipal = 18, date_fin = '1900-01-15'".to_string()),
        ("out", (10.0, 1.0), format!("{removed}, numero_municipal = 20")),
    ] {
        add_to_history(&pool, id, place, &changes).await;
    }
    add_rqa_address(&pool, "current", (4.0, 1.0), "numero_municipal = 14").await;
    add_rqa_address(
        &pool,
        "ended",
        (5.0, 1.0),
        "numero_municipal = 16, etat = 'Détruite', date_fin = '2026-02-01'",
    )
    .await;

    let mut addresses = registry_tile(BOUNDS).await.unwrap().removed_addresses;
    addresses.sort_by(|a, b| a.lon.total_cmp(&b.lon));
    let address = |id: &str, place: Place, text: &str| {
        let (lon, lat) = lon_lat(place);
        RemovedAddress {
            id: format!("{ID_PREFIX}{id}"),
            lon,
            lat,
            text: text.to_string(),
            first_version: None,
            last_version: date(first),
            destroyed_on: None,
        }
    };
    assert_eq!(
        addresses,
        [
            RemovedAddress {
                last_version: date(second),
                ..address("unit-1", (1.0, 1.0), "12 Rue A")
            },
            RemovedAddress {
                first_version: Some(date(second)),
                last_version: date(second),
                destroyed_on: Some(date("1900-01-15")),
                ..address("destroyed", (2.0, 1.0), "12A Rue A")
            },
            address("no-number", (3.0, 1.0), "Rue A"),
            address("other-street", (6.0, 1.0), "14 Rue B"),
        ]
    );
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_address_details_rqa_changes() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_versions(&pool).await;
    let [_, second, third] = VERSIONS;
    for (id, changes) in [
        ("unit-1", "numero_unite = '1'".to_string()),
        ("unit-2", "numero_unite = '2'".to_string()),
        (
            "added",
            format!("first_version = '{second}', numero_municipal_suffixe = 'A'"),
        ),
        ("other", "numero_municipal = 14".to_string()),
    ] {
        add_to_history(&pool, id, (1.0, 1.0), &changes).await;
    }
    for (id, version, kind, old, new) in [
        ("unit-1", third, "postal_code", "G4T6A6", "G4T6A7"),
        ("unit-2", third, "postal_code", "G4T6A6", "G4T6A7"),
        (
            "unit-1",
            second,
            "point",
            "POINT(-50 47)",
            "POINT(-50 47.001)",
        ),
        ("other", second, "postal_code", "G4T6A6", "G4T6A8"),
    ] {
        execute(
            &pool,
            &format!(
                "INSERT INTO {} (identifiant_unique_adresse, version, kind, old_value, new_value) \
                 VALUES ('{ID_PREFIX}{id}', '{version}', '{kind}', '{old}', '{new}')",
                get_full_address_changes_table()
            ),
        )
        .await;
    }
    let change =
        |version, address: &str, kind: &str, old: Option<&str>, new: Option<&str>| AddressChange {
            version: date(version),
            address: address.to_string(),
            kind: kind.to_string(),
            old_value: old.map(str::to_string),
            new_value: new.map(str::to_string),
        };
    let ids = ids_of(&["unit-1", "unit-2", "added"]);
    assert_eq!(
        address_details(&[], &ids, &[]).await.unwrap().rqa_changes,
        [
            change(second, "12 Rue A", "point", None, Some("111")),
            change(second, "12A Rue A", "added", None, None),
            // Once for both units
            change(
                third,
                "12 Rue A",
                "postal_code",
                Some("G4T6A6"),
                Some("G4T6A7")
            ),
        ]
    );
    delete_units(&pool).await;
}

/// Address of a unit or of a RQA point, see `Address`
fn address(
    text: &str,
    street: Option<&str>,
    civics: &[&str],
    sources: &[AddressSource],
) -> Address {
    Address {
        text: text.to_string(),
        street: street.map(str::to_string),
        civics: civics.iter().map(|civic| civic.to_string()).collect(),
        sources: sources.to_vec(),
    }
}

/// Ids of the DGEQ odonym and addresses added by the tests start with it
const DGEQ_ID: i32 = 987_000_000;

async fn delete_streets(pool: &Pool<Postgres>) {
    let ids = format!("BETWEEN {DGEQ_ID} AND {DGEQ_ID} + 9");
    execute(
        pool,
        &format!(
            "DELETE FROM {} WHERE municipality_code = {MERGED_CITY}; \
             DELETE FROM {} WHERE no_sequence {ids}; DELETE FROM {}.odonyms WHERE no_sequence {ids}",
            get_full_combined_streets_table(),
            get_full_dgeq_table(),
            get_dgeq_schema()
        ),
    )
    .await;
}

/// Combined streets of `MERGED_CITY`: `Rue de l'Île`, in the DGEQ with the numbers 12, 14B and 16, and the sections
/// `1re Rue (Est)` and `1re Rue (Ouest)`, sharing their names in the property registry and in the RQA
async fn create_streets(pool: &Pool<Postgres>) {
    execute(
        pool,
        &format!(
            "INSERT INTO {dgeq}.odonyms (no_sequence) VALUES ({DGEQ_ID}); \
             INSERT INTO {addresses} (no_sequence, no_sequence_odonym, civic_number, civic_number_suffix) \
             VALUES ({DGEQ_ID}, {DGEQ_ID}, '12', NULL), ({DGEQ_ID} + 1, {DGEQ_ID}, '14', 'B'), \
                 ({DGEQ_ID} + 2, {DGEQ_ID}, '16', NULL); \
             INSERT INTO {streets} (municipality_code, normalized, corrected, pr_name, rqa_name, \
                 dgeq_odonym_no_sequence, discriminator, proposed_rqrr_discriminator) \
             VALUES ({MERGED_CITY}, 'rue de l''ile', 'Rue de l''Île', 'Rue de l''ILE', 'Rue de L''île', {DGEQ_ID}, \
                     NULL, false), \
                 ({MERGED_CITY}, '1re rue (est)', '1re Rue (Est)', 'Rue 1RE', '1re Rue', NULL, 'Est', true), \
                 ({MERGED_CITY}, '1re rue (ouest)', '1re Rue (Ouest)', 'Rue 1RE', '1re Rue', NULL, 'Ouest', true)",
            dgeq = get_dgeq_schema(),
            addresses = get_full_dgeq_table(),
            streets = get_full_combined_streets_table()
        ),
    )
    .await;
}

#[tokio::test]
async fn test_registry_tile_address_names_and_sources() {
    skip_if_no_integration_tests!();
    use AddressSource::{Dgeq, Pr, Rqa};
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    create_streets(&pool).await;
    let (island, first) = ("'Rue de l'' ILE'", "'Rue 1RE'");
    let island_name = Some("Rue de l'Île");
    // (id, civic number, its letter, last number, its letter, apartment, street, expected address)
    let units = [
        (
            "all-sources",
            "12, NULL, NULL, NULL, NULL",
            island,
            address("12 Rue de l'Île", island_name, &["12"], &[Pr, Rqa, Dgeq]),
        ),
        (
            "typographic",
            "18, NULL, NULL, NULL, NULL",
            "'Rue de l’ILE'",
            address("18 Rue de l'Île", island_name, &["18"], &[Pr, Rqa]),
        ),
        (
            "alone",
            "99, NULL, NULL, NULL, NULL",
            island,
            address("99 Rue de l'Île", island_name, &["99"], &[Pr]),
        ),
        (
            "apartment",
            "12, NULL, NULL, NULL, '407'",
            island,
            address(
                "407 12 Rue de l'Île",
                island_name,
                &["12"],
                &[Pr, Rqa, Dgeq],
            ),
        ),
        (
            "suffix",
            "14, '-b', NULL, NULL, NULL",
            island,
            address("14B Rue de l'Île", island_name, &["14B"], &[Pr, Dgeq]),
        ),
        (
            "units",
            "12, '1', 12, '4', NULL",
            island,
            address(
                "12-1 - 12-4 Rue de l'Île",
                island_name,
                &["12"],
                &[Pr, Rqa, Dgeq],
            ),
        ),
        (
            "range",
            "12, NULL, 16, NULL, NULL",
            island,
            address(
                "12 - 16 Rue de l'Île",
                island_name,
                &["12", "16"],
                &[Pr, Dgeq],
            ),
        ),
        (
            "letters",
            "14, NULL, 14, 'B', NULL",
            island,
            address("14 - 14B Rue de l'Île", island_name, &["14", "14B"], &[Pr]),
        ),
        (
            "no-number",
            "NULL, NULL, NULL, NULL, NULL",
            island,
            address("Rue de l'Île", island_name, &[], &[Pr]),
        ),
        (
            "not-combined",
            "12, NULL, NULL, NULL, NULL",
            "'Rue NEUVE'",
            address("12 Rue NEUVE", None, &["12"], &[]),
        ),
        (
            "east",
            "3, NULL, NULL, NULL, NULL",
            first,
            address("3 1re Rue (Est)", Some("1re Rue (Est)"), &["3"], &[Pr, Rqa]),
        ),
        (
            "west",
            "3, NULL, NULL, NULL, NULL",
            first,
            address("3 1re Rue (Ouest)", Some("1re Rue (Ouest)"), &["3"], &[Pr]),
        ),
        (
            "which",
            "3, NULL, NULL, NULL, NULL",
            first,
            address("3 1re Rue", Some("1re Rue"), &["3"], &[Pr, Rqa]),
        ),
    ];
    let code = format!("code_int = {MERGED_CITY}");
    for (index, (id, numbers, street, _)) in units.iter().enumerate() {
        add_unit(&pool, id, (1.0 + index as f64 / 10.0, 1.0), &code).await;
        let columns = "civic_number_start, civic_letter_start, civic_number_end, civic_letter_end, app_number, \
                       street_name";
        add_unit_address(&pool, id, columns, &format!("{numbers}, {street}")).await;
    }
    execute(
        &pool,
        &format!(
            "UPDATE {} SET {code} WHERE id_provinc LIKE '{ID_PREFIX}%'; \
             INSERT INTO {} (source, source_id, source_street_name, combined_street_id, method) \
             SELECT 'pr', '{ID_PREFIX}' || side, 'Rue 1RE', id, 'auto' \
             FROM (VALUES ('east', 'Est'), ('west', 'Ouest')) AS sides (side, name) \
             JOIN {} c ON c.municipality_code = {MERGED_CITY} AND c.discriminator = name; \
             UPDATE {} SET rqrr_segment_ids = ARRAY[{DGEQ_ID}], rqrr_name = corrected \
             WHERE municipality_code = {MERGED_CITY} AND discriminator = 'Est'",
            get_full_pr_addresses_table(),
            get_full_combined_street_source_links_table(),
            get_full_combined_streets_table(),
            get_full_combined_streets_table()
        ),
    )
    .await;
    let island = "odonyme_recompose_normal = 'Rue de L''île'";
    let section =
        format!("odonyme_recompose_normal = '1re Rue', identifiant_reseau_routier = {DGEQ_ID}");
    let rqa = [
        (
            "b-pr-dgeq",
            island,
            address("12 Rue de l'Île", island_name, &["12"], &[Pr, Rqa, Dgeq]),
        ),
        (
            "c-range",
            "odonyme_recompose_normal = 'Rue de L''île', numero_municipal = 14",
            address("14 Rue de l'Île", island_name, &["14"], &[Pr, Rqa]),
        ),
        (
            "d-pr",
            "odonyme_recompose_normal = 'Rue de L''île', numero_municipal = 18",
            address("18 Rue de l'Île", island_name, &["18"], &[Pr, Rqa]),
        ),
        (
            "e-odd",
            "odonyme_recompose_normal = 'Rue de L''île', numero_municipal = 13",
            address("13 Rue de l'Île", island_name, &["13"], &[Rqa]),
        ),
        (
            "f-section",
            &format!("{section}, numero_municipal = 3"),
            address("3 1re Rue (Est)", Some("1re Rue (Est)"), &["3"], &[Pr, Rqa]),
        ),
        (
            "g-not-combined",
            "odonyme_recompose_normal = 'Rue Neuve'",
            address("12 Rue Neuve", None, &["12"], &[]),
        ),
    ];
    for (index, (id, changes, _)) in rqa.iter().enumerate() {
        let changes = format!("{changes}, municipality_code = {MERGED_CITY}");
        add_rqa_address(&pool, id, (1.0 + index as f64 / 10.0, 2.0), &changes).await;
    }
    let ended = format!("{island}, numero_municipal = 99, municipality_code = {MERGED_CITY}, date_fin = '2026-01-01'");
    add_rqa_address(&pool, "ended", (3.0, 2.0), &ended).await;

    let tile = registry_tile(BOUNDS).await.unwrap();
    for (id, _, _, expected) in units {
        let unit_id = format!("{ID_PREFIX}{id}");
        let unit = tile.units.iter().find(|unit| unit.id == unit_id).unwrap();
        assert_eq!(unit.addresses, [expected], "{id}");
    }
    for (id, _, expected) in rqa {
        let ids = [format!("{ID_PREFIX}{id}")];
        let point = tile
            .rqa_points
            .iter()
            .find(|point| point.ids == ids)
            .unwrap();
        assert_eq!(point.address, expected, "{id}");
    }
    assert_eq!(
        serde_json::to_value(address(
            "12 Rue A",
            Some("Rue A"),
            &["12"],
            &[Pr, Rqa, Dgeq]
        ))
        .unwrap(),
        serde_json::json!({
            "text": "12 Rue A", "street": "Rue A", "civics": ["12"], "sources": ["PR", "RQA", "DGEQ"]
        })
    );
    delete_streets(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// Ids of test units or RQA addresses
fn ids_of(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect()
}

fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[tokio::test]
async fn test_address_details_rqa() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    let all = "numero_municipal_suffixe = 'a', type_unite = 'Étalement Vertical', numero_unite = '101', \
               code_postal = 'G4T6A6', nom_municipalite = 'Merged City', nom_arrondissement = 'West', \
               etat = 'Certifiée', code_utilisation = '1000', nombre_unite = 4, \
               qualite_positionnement_geometrique = 'Géocodée', caracteristique_adresse = 'Isolée', \
               numero_lot = '1234567,1234568', matricule_unite_evaluation = '804847398510000000', \
               date_creation = '2020-01-31 12:00', date_modification = '2026-02-01 12:00'";
    let none =
        "numero_municipal = NULL, odonyme_recompose_normal = '', categorie = ' ', type_unite = ''";
    for (id, changes) in [
        ("none", none),
        ("all", all),
        ("unit-10", "numero_unite = '10'"),
        ("unit-9", "numero_unite = '9'"),
        ("other", "id = id"),
    ] {
        add_rqa_address(&pool, id, (1.0, 1.0), changes).await;
    }
    let ids = ids_of(&["none", "all", "unit-10", "unit-9", "unknown"]);
    let AddressDetails { rqa, dgeq, .. } =
        address_details(&[], &ids, &strings(&["12"])).await.unwrap();
    assert_eq!(dgeq, []);
    assert_eq!(
        Vec::from_iter(rqa.iter().map(|address| address.id.clone())),
        ids_of(&["all", "unit-9", "unit-10", "none"])
    );
    assert_eq!(
        serde_json::to_value(&rqa[0]).unwrap(),
        serde_json::json!({
            "id": format!("{ID_PREFIX}all"), "civic": "12A", "street": "Rue A", "unitType": "Étalement Vertical",
            "unitNumber": "101", "postalCode": "G4T6A6", "municipality": "Merged City", "borough": "West",
            "state": "Certifiée", "category": "RESI", "useCode": "1000", "unitCount": 4,
            "positioning": "Géocodée", "characteristic": "Isolée", "lots": "1234567,1234568",
            "assessmentId": "804847398510000000", "createdOn": "2020-01-31", "modifiedOn": "2026-02-01"
        })
    );
    let empty = &rqa[3];
    assert_eq!(
        [
            &empty.civic,
            &empty.street,
            &empty.category,
            &empty.unit_type
        ],
        [&None; 4]
    );
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_address_details_dgeq() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    create_streets(&pool).await;
    let code = format!("code_int = {MERGED_CITY}");
    for (id, street) in [("range", "Rue de l'' ILE"), ("not-combined", "Rue NEUVE")] {
        add_unit(&pool, id, (1.0, 1.0), &code).await;
        let columns = "civic_number_start, civic_number_end, street_name";
        add_unit_address(&pool, id, columns, &format!("12, 16, '{street}'")).await;
    }
    let of_city = |street: &str| {
        format!("municipality_code = {MERGED_CITY}, odonyme_recompose_normal = '{street}'")
    };
    add_rqa_address(&pool, "island", (1.0, 1.0), &of_city("Rue de L''île")).await;
    add_rqa_address(&pool, "first", (1.0, 1.0), &of_city("1re Rue")).await;
    execute(
        &pool,
        &format!(
            "UPDATE {} SET {code} WHERE id_provinc LIKE '{ID_PREFIX}%'; \
             INSERT INTO {dgeq} (no_sequence, no_sequence_odonym, civic_number, unit_number, unit_number_suffix, \
                 postal_code, address_category, last_update) \
             VALUES ({DGEQ_ID} + 3, {DGEQ_ID}, '12', '10', NULL, 'G4T6A6', 'C', '2026-01-31'), \
                 ({DGEQ_ID} + 4, {DGEQ_ID}, '12', '9', 'A', '', '', NULL)",
            get_full_pr_addresses_table(),
            dgeq = get_full_dgeq_table()
        ),
    )
    .await;
    let description: Option<String> = sqlx::query_scalar(&format!(
        "SELECT description FROM {} WHERE shortname = 'CO_CATGR_ADRS' AND value = 'C'",
        get_full_element_code_values_table()
    ))
    .fetch_optional(&pool)
    .await
    .unwrap();
    let details = |id: i32, civic: &str| DgeqAddressDetails {
        id: DGEQ_ID + id,
        civic: civic.to_string(),
        unit_number: None,
        postal_code: None,
        category: None,
        category_description: None,
        modified_on: None,
    };
    let twelve = [
        DgeqAddressDetails {
            unit_number: Some("9A".to_string()),
            ..details(4, "12")
        },
        DgeqAddressDetails {
            unit_number: Some("10".to_string()),
            postal_code: Some("G4T6A6".to_string()),
            category: Some("C".to_string()),
            category_description: description,
            modified_on: Some("2026-01-31".to_string()),
            ..details(3, "12")
        },
        details(0, "12"),
    ];
    let with_suffix = [details(1, "14B")];
    type Ids<'a> = &'a [&'a str];
    // (description, units, RQA addresses, civic numbers, expected)
    let cases: [(&str, Ids, Ids, Ids, &[DgeqAddressDetails]); 7] = [
        ("street of a unit", &["range"], &[], &["12"], &twelve),
        ("street of an address", &[], &["island"], &["12"], &twelve),
        ("suffix", &["range"], &["island"], &["14B"], &with_suffix),
        ("number not in the DGEQ", &["range"], &[], &["14"], &[]),
        ("street not combined", &["not-combined"], &[], &["12"], &[]),
        ("street not in the DGEQ", &[], &["first"], &["12"], &[]),
        ("no number", &["range"], &["island"], &[], &[]),
    ];
    for (description, units, rqa, civics, expected) in cases {
        let details = address_details(&ids_of(units), &ids_of(rqa), &strings(civics)).await;
        assert_eq!(details.unwrap().dgeq, expected, "{description}");
    }
    delete_streets(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_registry_tile_osm_tags() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    create_streets(&pool).await;
    let (combined, code) = (
        "odonyme_recompose_normal = 'Rue de L''île'",
        "code_postal = 'G4T6A6'",
    );
    // (id, place, changes, whether it has tags)
    let cases = [
        ("a-whole", 1.0, format!("{combined}, {code}"), true),
        ("b-no-postal-code", 2.0, combined.to_string(), false),
        ("c-not-combined", 3.0, code.to_string(), false),
    ];
    for (id, x, changes, _) in &cases {
        let changes = format!("{changes}, municipality_code = {MERGED_CITY}");
        add_rqa_address(&pool, id, (*x, 1.0), &changes).await;
    }
    // Units of a building with other postal codes than the one of their point
    for (id, postal_code) in [("d-unit-1", "G4T6A6"), ("d-unit-2", "G4T6A7")] {
        let changes =
            format!("{combined}, code_postal = '{postal_code}', municipality_code = {MERGED_CITY}");
        add_rqa_address(&pool, id, (4.0, 1.0), &changes).await;
    }
    let tags = serde_json::json!({
        "addr:housenumber": "12", "addr:street": "Rue de l'Île", "addr:postcode": "G4T 6A6",
        "addr:city": "Merged City", "addr:suburb": "West Town"
    });
    let expected: Vec<_> = (cases.iter())
        .map(|(_, _, _, has_tags)| has_tags.then(|| tags.clone()))
        .chain([None])
        .collect();
    let points = rqa_points_from_west().await;
    assert_eq!(
        Vec::from_iter(points.into_iter().map(|point| point.osm_tags)),
        expected
    );
    delete_streets(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// An address decided without postal code has no `addr:postcode`, whether the RQA has one or not, until it is undone
#[tokio::test]
async fn test_decide_no_postal_code() {
    skip_if_no_integration_tests!();
    use DoorDecision::{NoPostalCode, Note};
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    create_streets(&pool).await;
    let combined =
        format!("odonyme_recompose_normal = 'Rue de L''île', municipality_code = {MERGED_CITY}");
    let with_code = format!("{combined}, code_postal = 'G4T6A6'");
    add_rqa_address(&pool, "a-with", (1.0, 1.0), &with_code).await;
    add_rqa_address(&pool, "b-without", (2.0, 1.0), &combined).await;
    let whole = serde_json::json!({
        "addr:housenumber": "12", "addr:street": "Rue de l'Île", "addr:postcode": "G4T 6A6",
        "addr:city": "Merged City", "addr:suburb": "West Town"
    });
    let mut without = whole.clone();
    without.as_object_mut().unwrap().remove("addr:postcode");
    let tags = async || {
        let points = rqa_points_from_west().await;
        Vec::from_iter(points.into_iter().map(|point| point.osm_tags))
    };
    let both = door(&[], &["a-with", "b-without"]);

    decide(&both, NoPostalCode, None, true).await.unwrap();
    assert_eq!(tags().await, [Some(without.clone()), Some(without.clone())]);
    decide(&both, Note, Some("A text"), true).await.unwrap();
    undo_decision(&both, Note, true).await.unwrap();
    assert_eq!(
        tags().await,
        [Some(without.clone()), Some(without)],
        "once its note is removed"
    );
    undo_decision(&both, NoPostalCode, true).await.unwrap();
    assert_eq!(tags().await, [Some(whole), None], "undone");
    delete_streets(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// RQA points of the test area, from west to east
async fn rqa_points_from_west() -> Vec<RqaPoint> {
    let mut points = registry_tile(BOUNDS).await.unwrap().rqa_points;
    points.sort_by(|a, b| a.lon.total_cmp(&b.lon));
    points
}

#[tokio::test]
async fn test_registry_tile_moved_rqa_points() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    let outside = (20.0, 1.0);
    let (current, ended) = ("date_fin = NULL", "date_fin = '2026-01-01'");
    // (id, point of the RQA, moved point, changes, expected point)
    let cases = [
        (
            "moved",
            (1.0, 1.0),
            Some((2.0, 2.0)),
            current,
            Some((2.0, 2.0)),
        ),
        ("moved-out", (1.0, 1.0), Some(outside), current, None),
        (
            "moved-in",
            outside,
            Some((3.0, 1.0)),
            current,
            Some((3.0, 1.0)),
        ),
        ("not-moved", (4.0, 1.0), None, current, Some((4.0, 1.0))),
        ("ended", (5.0, 1.0), Some((5.0, 2.0)), ended, None),
    ];
    for (id, place, moved, changes, _) in cases {
        add_rqa_address(&pool, id, place, changes).await;
        if let Some(moved) = moved {
            move_rqa_address(&pool, id, moved).await;
        }
    }
    let points: Vec<_> = rqa_points_from_west()
        .await
        .into_iter()
        .map(|point| (point.ids, (point.lon, point.lat), point.link))
        .collect();
    let expected: Vec<_> = cases
        .into_iter()
        .filter_map(|(id, _, moved, _, expected)| {
            Some((
                vec![format!("{ID_PREFIX}{id}")],
                lon_lat(expected?),
                moved.map(|_| RqaLink {
                    unit_id: Some("unit".to_string()),
                    lot: Some("1 234 567".to_string()),
                    osm_node_id: Some(42),
                }),
            ))
        })
        .collect();
    assert_eq!(points, expected);
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_registry_tile_cadastre() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_unit(&pool, "house", (1.0, 1.0), "code_utilisation = 1000").await;
    let tile = registry_tile(BOUNDS).await.unwrap();
    assert_eq!(tile.lots, None, "without cadastre");
    assert_eq!(tile.units.len(), 1);

    create_cadastre(&pool, &[("1", (0.5, 0.5, 1.0, 1.0))], None).await;
    let tile = registry_tile(BOUNDS).await.unwrap();
    assert_eq!(tile.lots.unwrap().len(), 1);
    assert_eq!(tile.former_year, Some(2025));
    delete_cadastre(&pool).await;
    delete_units(&pool).await;
}

/// Point to save for the units with these ids after `ID_PREFIX`
fn units_point(ids: &[&str], place: Place, aligned: Option<bool>) -> UnitsPoint {
    let (lon, lat) = lon_lat(place);
    UnitsPoint {
        ids: ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect(),
        lon,
        lat,
        aligned,
        separated: false,
        approximate: false,
        max_error_m: None,
    }
}

/// Number of test units on this place with this alignment
async fn count_units(pool: &Pool<Postgres>, place: Place, aligned: Option<bool>) -> i64 {
    let (lon, lat) = lon_lat(place);
    sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {} WHERE id_provinc LIKE '{ID_PREFIX}%' \
         AND ST_Equals(geog::geometry, ST_Point($1, $2, 4326)) \
         AND geog_changed_entrance_aligned IS NOT DISTINCT FROM $3",
        get_full_property_registry_table()
    ))
    .bind(lon)
    .bind(lat)
    .bind(aligned)
    .fetch_one(pool)
    .await
    .unwrap()
}

const FIRST_PLACE: Place = (1.0, 1.0);
const DOOR: Place = (2.0, 2.0);
const OTHER_DOOR: Place = (3.0, 3.0);

#[tokio::test]
async fn test_save_points() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    for id in ["a", "b", "c", "d"] {
        add_unit(&pool, id, FIRST_PLACE, "code_utilisation = 1000").await;
    }

    // Two points, one with three units
    save_points(
        &[
            units_point(&["a", "b", "c"], DOOR, Some(true)),
            units_point(&["d"], OTHER_DOOR, Some(true)),
        ],
        &[],
        true,
    )
    .await
    .unwrap();
    assert_eq!(count_units(&pool, DOOR, Some(true)).await, 3);
    assert_eq!(count_units(&pool, OTHER_DOOR, Some(true)).await, 1);

    // Undone moves: the former value is back, although a trigger flags the moved units as aligned
    save_points(
        &[
            units_point(&["a", "b", "c"], FIRST_PLACE, None),
            units_point(&["d"], FIRST_PLACE, Some(false)),
        ],
        &[],
        true,
    )
    .await
    .unwrap();
    assert_eq!(count_units(&pool, FIRST_PLACE, None).await, 3);
    assert_eq!(count_units(&pool, FIRST_PLACE, Some(false)).await, 1);

    // Nothing to save
    save_points(&[], &[], true).await.unwrap();
    delete_units(&pool).await;
}

/// The approximation of a point is saved with it, until it is an exact point again
#[tokio::test]
async fn test_save_points_approximate() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_unit(&pool, "a", FIRST_PLACE, "code_utilisation = 1000").await;
    for (approximate, max_error_m) in [
        (true, Some(42)),
        (true, None),
        (true, Some(60)),
        (false, None),
    ] {
        let point = UnitsPoint {
            approximate,
            max_error_m,
            ..units_point(&["a"], DOOR, Some(true))
        };
        save_points(&[point], &[], true).await.unwrap();
        let unit = registry_tile(BOUNDS).await.unwrap().units.remove(0);
        assert_eq!(
            (unit.aligned, unit.approximate, unit.max_error_m),
            (Some(true), approximate, max_error_m)
        );
    }
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_save_points_refused() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    for id in ["a", "b"] {
        add_unit(&pool, id, FIRST_PLACE, "code_utilisation = 1000").await;
        add_rqa_address(&pool, id, FIRST_PLACE, "categorie = 'RESI'").await;
    }
    let point = |ids: &[&str]| units_point(ids, DOOR, Some(true));
    let separated = |ids: &[&str]| UnitsPoint {
        separated: true,
        ..point(ids)
    };
    let rqa = |ids: &[&str]| rqa_move(ids, Some((DOOR, None)));
    let back = |ids: &[&str]| rqa_move(ids, None);
    let far = (300_000.0, 0.0);
    /// Units and RQA points to save
    type Points = (Vec<UnitsPoint>, Vec<RqaPointMove>);
    // (description, points, reference, text of the error)
    let approximate = |approximate, max_error_m| UnitsPoint {
        approximate,
        max_error_m: Some(max_error_m),
        ..point(&["a"])
    };
    let cases: [(&str, Points, bool, &str); 14] = [
        (
            "largest error of zero",
            (vec![approximate(true, 0)], vec![]),
            true,
            "Invalid largest error",
        ),
        (
            "largest error of an exact point",
            (vec![approximate(false, 30)], vec![]),
            true,
            "Invalid largest error",
        ),
        (
            "unknown unit among three",
            (vec![point(&["a", "unknown", "b"])], vec![]),
            true,
            "not found",
        ),
        (
            "unknown unit of another point",
            (vec![separated(&["a", "b"]), point(&["unknown"])], vec![]),
            true,
            "not found",
        ),
        (
            "unit on two points",
            (vec![point(&["a"]), point(&["b", "a"])], vec![]),
            true,
            "twice",
        ),
        (
            "point without unit",
            (vec![point(&["a"]), point(&[])], vec![]),
            true,
            "without unit",
        ),
        (
            "longitude out of range",
            (vec![units_point(&["a"], far, Some(true))], vec![]),
            true,
            "Invalid moved point",
        ),
        (
            "latitude not a number",
            (
                vec![UnitsPoint {
                    lat: f64::NAN,
                    ..point(&["a"])
                }],
                vec![],
            ),
            true,
            "Invalid moved point",
        ),
        (
            "unknown RQA address",
            (vec![separated(&["a"])], vec![rqa(&["a", "unknown"])]),
            true,
            "RQA address not found",
        ),
        (
            "RQA address on two points",
            (vec![separated(&["a"])], vec![rqa(&["a"]), back(&["a"])]),
            true,
            "RQA address moved twice",
        ),
        (
            "same RQA address twice in a point",
            (vec![separated(&["a"])], vec![rqa(&["a", "a"])]),
            true,
            "RQA address moved twice",
        ),
        (
            "point without RQA address",
            (vec![separated(&["a"])], vec![rqa(&[])]),
            true,
            "without RQA address",
        ),
        (
            "RQA point out of range",
            (
                vec![separated(&["a"])],
                vec![rqa_move(&["a"], Some((far, None)))],
            ),
            true,
            "Invalid moved point",
        ),
        (
            "copy of the property registry",
            (vec![separated(&["a", "b"])], vec![rqa(&["a"])]),
            false,
            "DB_PROPERTY_REGISTRY_IS_REFERENCE",
        ),
    ];
    for (description, (points, rqa_points), reference, expected) in cases {
        let error = save_points(&points, &rqa_points, reference)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "{description}: {error}"
        );
        assert_eq!(
            count_units(&pool, FIRST_PLACE, None).await,
            2,
            "{description}"
        );
        assert_eq!(separated_units(&pool).await, [""; 0], "{description}");
        assert_eq!(moved_rqa_points(&pool).await, [], "{description}");
    }
    delete_units(&pool).await;
}

/// Ids after `ID_PREFIX` of the test units separated from their OSM door
async fn separated_units(pool: &Pool<Postgres>) -> Vec<String> {
    sqlx::query_scalar(&format!(
        "SELECT replace(id_provinc, '{ID_PREFIX}', '') FROM {} WHERE id_provinc LIKE '{ID_PREFIX}%' ORDER BY 1",
        get_full_combined_separated_units_table()
    ))
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_save_points_separated() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    for id in ["a", "b", "c"] {
        add_unit(&pool, id, FIRST_PLACE, "code_utilisation = 1000").await;
    }
    // (units to save, whether they are separated, expected separated units), one after the other
    let steps: [(&[&str], bool, &[&str]); 4] = [
        (&["a", "b"], true, &["a", "b"]),
        (&["b", "c"], true, &["a", "b", "c"]),
        (&["a", "b"], false, &["c"]),
        (&["a"], false, &["c"]),
    ];
    for (ids, separated, expected) in steps {
        let point = UnitsPoint {
            separated,
            ..units_point(ids, DOOR, Some(true))
        };
        save_points(&[point], &[], true).await.unwrap();
        assert_eq!(separated_units(&pool).await, expected);
    }
    delete_units(&pool).await;
}

/// Move of the RQA addresses with these ids after `ID_PREFIX`
///
/// * `moved` - Their new place and OSM door, None to put them back at the point of the RQA
fn rqa_move(ids: &[&str], moved: Option<(Place, Option<i64>)>) -> RqaPointMove {
    RqaPointMove {
        ids: ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect(),
        moved: moved.map(|(place, osm_node_id)| {
            let (lon, lat) = lon_lat(place);
            let (unit_id, lot) = (Some("unit".to_string()), Some("1 234 567".to_string()));
            MovedRqaPoint {
                lon,
                lat,
                link: RqaLink {
                    unit_id,
                    lot,
                    osm_node_id,
                },
            }
        }),
    }
}

/// Id after `ID_PREFIX`, longitude, latitude, unit, lot and OSM door of the moved test RQA addresses, by id
type MovedRqaRow = (
    String,
    f64,
    f64,
    Option<String>,
    Option<String>,
    Option<i64>,
);

async fn moved_rqa_points(pool: &Pool<Postgres>) -> Vec<MovedRqaRow> {
    sqlx::query_as(&format!(
        "SELECT replace(identifiant_unique_adresse, '{ID_PREFIX}', '') AS id, ST_X(geog::geometry), \
         ST_Y(geog::geometry), id_provinc::text, no_lot::text, osm_node_id \
         FROM {} WHERE identifiant_unique_adresse LIKE '{ID_PREFIX}%' ORDER BY id",
        get_full_moved_points_table()
    ))
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_save_points_rqa() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    for id in ["a", "b", "c"] {
        add_rqa_address(&pool, id, FIRST_PLACE, "categorie = 'RESI'").await;
    }
    let row = |id: &str, place, osm_node_id| {
        let (lon, lat) = lon_lat(place);
        let (unit, lot) = (Some("unit".to_string()), Some("1 234 567".to_string()));
        (id.to_string(), lon, lat, unit, lot, osm_node_id)
    };
    // (description, moves, expected moved addresses), one after the other
    let steps = [
        (
            "moved, one without OSM door",
            vec![
                rqa_move(&["a", "b"], Some((DOOR, Some(42)))),
                rqa_move(&["c"], Some((OTHER_DOOR, None))),
            ],
            vec![
                row("a", DOOR, Some(42)),
                row("b", DOOR, Some(42)),
                row("c", OTHER_DOOR, None),
            ],
        ),
        (
            "moved again, its door now in OSM",
            vec![rqa_move(&["c"], Some((DOOR, Some(43))))],
            vec![
                row("a", DOOR, Some(42)),
                row("b", DOOR, Some(42)),
                row("c", DOOR, Some(43)),
            ],
        ),
        (
            "back at the point of the RQA",
            vec![rqa_move(&["a"], None)],
            vec![row("b", DOOR, Some(42)), row("c", DOOR, Some(43))],
        ),
        (
            "back although it was not moved",
            vec![rqa_move(&["a"], None)],
            vec![row("b", DOOR, Some(42)), row("c", DOOR, Some(43))],
        ),
    ];
    for (description, moves, expected) in steps {
        save_points(&[], &moves, true).await.unwrap();
        assert_eq!(moved_rqa_points(&pool).await, expected, "{description}");
    }
    let (lon, lat) = lon_lat(FIRST_PLACE);
    let at_first_place: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {} WHERE identifiant_unique_adresse LIKE '{ID_PREFIX}%' \
         AND ST_Equals(geog::geometry, ST_Point($1, $2, 4326))",
        get_full_rqa_table()
    ))
    .bind(lon)
    .bind(lat)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(at_first_place, 3, "the points of the RQA stay as imported");
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_save_points_rqa_without_unit() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_rqa_address(&pool, "a", (1.0, 1.0), "categorie = 'RESI'").await;
    let (lon, lat) = lon_lat((2.0, 2.0));
    // (description, lot)
    let cases = [
        ("in a lot", Some("1 234 567".to_string())),
        ("outside any lot", None),
    ];
    for (description, lot) in cases {
        let link = RqaLink {
            unit_id: None,
            lot: lot.clone(),
            osm_node_id: None,
        };
        let point = RqaPointMove {
            ids: vec![format!("{ID_PREFIX}a")],
            moved: Some(MovedRqaPoint {
                lon,
                lat,
                link: link.clone(),
            }),
        };
        save_points(&[], &[point], true).await.unwrap();
        assert_eq!(
            moved_rqa_points(&pool).await,
            [("a".to_string(), lon, lat, None, lot, None)],
            "{description}"
        );
        let points = rqa_points_from_west().await;
        assert_eq!(points.len(), 1, "{description}");
        assert_eq!((points[0].lon, points[0].lat), (lon, lat), "{description}");
        assert_eq!(points[0].link, Some(link), "{description}");
    }
    delete_units(&pool).await;
}

/// Place a RQA address by hand without unit, saved with the lot where it is
async fn place_without_unit(id: &str, place: Place) {
    let (lon, lat) = lon_lat(place);
    let link = RqaLink {
        unit_id: None,
        lot: Some("1 000 001".to_string()),
        osm_node_id: None,
    };
    let moved = Some(MovedRqaPoint { lon, lat, link });
    let ids = vec![format!("{ID_PREFIX}{id}")];
    save_points(&[], &[RqaPointMove { ids, moved }], true)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_place_new_units() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_cadastre(&pool, &WARNING_LOTS, None).await;
    let node: Place = (1.15, 1.15);
    let (lon, lat) = lon_lat(node);
    add_rqa_address(&pool, "rqa", FAR_LOT, "municipality_code = 65005").await;
    place_without_unit("rqa", FIRST_LOT).await;
    add_osm_address(&pool, "node", "node", node, "12").await;
    for id in ["a", "b"] {
        add_house(&pool, id, (1.2, 1.2), "12, NULL, NULL").await;
    }
    let report = NewUnitsReport {
        placed: strings(&["12 Rue A"]),
        ..Default::default()
    };

    assert_eq!(place_new_units(false, true).await.unwrap(), report);
    let error = place_new_units(false, false).await.unwrap_err();
    assert!(error
        .to_string()
        .contains("DB_PROPERTY_REGISTRY_IS_REFERENCE"));
    assert_eq!(
        count_units(&pool, node, Some(true)).await,
        0,
        "nothing written"
    );

    assert_eq!(place_new_units(true, false).await.unwrap(), report);
    assert_eq!(count_units(&pool, node, Some(true)).await, 2);
    let (unit, lot) = (Some(format!("{ID_PREFIX}a")), Some("1 000 001".to_string()));
    assert_eq!(
        moved_rqa_points(&pool).await,
        [("rqa".to_string(), lon, lat, unit, lot, Some(-1))]
    );
    assert_eq!(
        place_new_units(true, false).await.unwrap(),
        NewUnitsReport::default(),
        "nothing left"
    );

    delete_cadastre(&pool).await;
    let error = place_new_units(true, false).await.unwrap_err();
    assert!(error.to_string().contains("cadastre is missing"));
    delete_units(&pool).await;
}

#[tokio::test]
async fn test_place_new_units_left() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_cadastre(&pool, &WARNING_LOTS, None).await;
    let unit_place: Place = (1.2, 1.2);
    let house = ("a", unit_place, "12, NULL, NULL");
    /// Id, place and civic numbers of a house
    type House = (&'static str, Place, &'static str);
    struct Case {
        description: &'static str,
        /// Where the RQA point is placed
        point: Place,
        houses: Vec<House>,
        /// Type of the elements with the address, and their place
        osm: Vec<(&'static str, Place)>,
        /// SQL run after the rest
        change: String,
        /// Why it is left, None when it waits for its unit
        reason: Option<&'static str>,
    }
    let case = |description, reason| Case {
        description,
        point: FIRST_LOT,
        houses: vec![house],
        osm: vec![("node", FIRST_LOT)],
        change: String::new(),
        reason,
    };
    let units = get_full_property_registry_table();
    let cases = [
        Case {
            houses: vec![("neighbour", NEIGHBOUR_LOT, "12, NULL, NULL")],
            ..case("no unit in its lot yet", None)
        },
        Case {
            change: format!(
                "UPDATE {units} SET code_utilisation = 9100 WHERE id_provinc = '{ID_PREFIX}a'"
            ),
            ..case("vacant land", None)
        },
        Case {
            point: (0.5, 1.2),
            ..case("outside any lot", Some("not in a single lot"))
        },
        Case {
            houses: vec![house, ("b", (1.3, 1.2), "12, NULL, NULL")],
            ..case("two places", Some("units at several places in its lot"))
        },
        Case {
            houses: vec![house, ("b", unit_place, "14, NULL, NULL")],
            ..case(
                "unit with another number",
                Some("units with another address in its lot"),
            )
        },
        Case {
            houses: vec![("a", unit_place, "12, 16, NULL")],
            ..case(
                "range of numbers",
                Some("units with another address in its lot"),
            )
        },
        Case {
            change: format!(
                "DELETE FROM {} WHERE id_provinc = '{ID_PREFIX}a'",
                get_full_pr_addresses_table()
            ),
            ..case(
                "unit without address",
                Some("units with another address in its lot"),
            )
        },
        Case {
            change: format!(
                "UPDATE {} SET odonyme_recompose_normal = 'Rue B' WHERE identifiant_unique_adresse = '{ID_PREFIX}rqa'",
                get_full_rqa_table()
            ),
            ..case("another street", Some("units with another address in its lot"))
        },
        Case {
            change: format!(
                "UPDATE {units} SET geog_changed_entrance_aligned = true WHERE id_provinc = '{ID_PREFIX}a'"
            ),
            ..case("aligned unit", Some("units already aligned, separated, postponed or ignored"))
        },
        Case {
            change: format!(
                "INSERT INTO {} (id_provinc) VALUES ('{ID_PREFIX}a')",
                get_full_combined_separated_units_table()
            ),
            ..case("separated unit", Some("units already aligned, separated, postponed or ignored"))
        },
        Case {
            osm: vec![("way", FIRST_LOT), ("node", FAR_LOT)],
            ..case(
                "address on a building, and on a node farther than 100 m",
                Some("no OSM node with its address"),
            )
        },
        Case {
            osm: vec![("node", FIRST_LOT), ("node", unit_place)],
            ..case("two nodes", Some("several OSM nodes with its address"))
        },
    ];
    for case in cases {
        let description = case.description;
        add_rqa_address(&pool, "rqa", FAR_LOT, "municipality_code = 65005").await;
        place_without_unit("rqa", case.point).await;
        for (id, place, number) in case.houses {
            add_house(&pool, id, place, number).await;
        }
        for (index, (element_type, place)) in case.osm.into_iter().enumerate() {
            add_osm_address(&pool, &format!("osm{index}"), element_type, place, "12").await;
        }
        if !case.change.is_empty() {
            execute(&pool, &case.change).await;
        }
        let before = moved_rqa_points(&pool).await;
        let report = place_new_units(true, false).await.unwrap();
        assert!(report.placed.is_empty(), "{description}");
        assert_eq!(
            Vec::from_iter(report.left.iter().map(|(_, reason)| *reason)),
            Vec::from_iter(case.reason),
            "{description}"
        );
        assert_eq!(
            report.waiting.len(),
            usize::from(case.reason.is_none()),
            "{description}"
        );
        assert_eq!(moved_rqa_points(&pool).await, before, "{description}");
        delete_units(&pool).await;
    }

    // Two RQA points in the lot of the same units
    add_rqa_address(&pool, "rqa", FAR_LOT, "municipality_code = 65005").await;
    add_rqa_address(&pool, "other", FAR_LOT, "numero_municipal = 14").await;
    place_without_unit("rqa", FIRST_LOT).await;
    place_without_unit("other", unit_place).await;
    add_house(&pool, "a", unit_place, "12, NULL, NULL").await;
    let report = place_new_units(true, false).await.unwrap();
    assert_eq!(
        Vec::from_iter(report.left.iter().map(|(_, reason)| *reason)),
        ["several RQA points without unit in its lot"; 2]
    );
    delete_cadastre(&pool).await;
    delete_units(&pool).await;
}

/// Units of the largest tower of the Montréal area on a single point, on 2026-12-28
const TOWER_UNITS: usize = 1172;

#[tokio::test]
async fn test_save_points_of_tower() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_unit(&pool, "1", FIRST_PLACE, "code_utilisation = 1000").await;
    let units = get_full_property_registry_table();
    execute(
        &pool,
        &format!(
            "INSERT INTO {units} (id_provinc, code_utilisation, geog) \
             SELECT '{ID_PREFIX}' || n, code_utilisation, geog FROM {units}, generate_series(2, {TOWER_UNITS}) AS n \
             WHERE id_provinc = '{ID_PREFIX}1'"
        ),
    )
    .await;
    let ids: Vec<String> = (1..=TOWER_UNITS).map(|n| n.to_string()).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    save_points(&[units_point(&ids, DOOR, Some(true))], &[], true)
        .await
        .unwrap();
    assert_eq!(
        count_units(&pool, DOOR, Some(true)).await,
        TOWER_UNITS as i64
    );
    delete_units(&pool).await;
}

/// Municipality of two former ones, side by side
const MERGED_CITY: i32 = 98701;
/// Municipality whose only borough covers its west half
const BOROUGH_CITY: i32 = 98702;
/// Municipality without borough or former municipality, a circle with enough vertices to be subdivided
const ROUND_CITY: i32 = 98703;
/// Center of `ROUND_CITY`
const ROUND_CENTER: Place = (5.0, 45.0);
/// Radius of `ROUND_CITY`, in thousandths of a degree
const ROUND_RADIUS: f64 = 4.0;

async fn delete_municipalities(pool: &Pool<Postgres>) {
    let codes = format!("{MERGED_CITY}, {BOROUGH_CITY}, {ROUND_CITY}");
    execute(
        pool,
        &format!(
            "DELETE FROM {} WHERE municipality_code IN ({codes}); \
             DELETE FROM {} WHERE municipality_code::int IN ({codes}); \
             DELETE FROM {} WHERE code_int IN ({codes}); \
             DELETE FROM {} WHERE municipality_code IN ({codes}); \
             DELETE FROM {} WHERE municipality_code IN ({codes})",
            get_full_districts_table(),
            get_full_boroughs_table(),
            get_full_municipalities_table(),
            get_full_combined_addresses_to_process_table(),
            get_full_combined_ignored_addresses_table()
        ),
    )
    .await;
}

async fn create_municipalities(pool: &Pool<Postgres>) {
    let (lon, lat) = lon_lat(ROUND_CENTER);
    let circle = format!(
        "ST_Multi(ST_Buffer(ST_Point({lon}, {lat}, 4326), {}, 50))",
        ROUND_RADIUS / 1000.0
    );
    let rectangle = |rectangle| format!("'{}'::geometry", multi_polygon(rectangle));
    for (code, name, shape) in [
        (
            MERGED_CITY,
            "Merged City",
            rectangle((0.0, 0.0, 20.0, 10.0)),
        ),
        (
            BOROUGH_CITY,
            "Borough City",
            rectangle((0.0, 20.0, 20.0, 10.0)),
        ),
        (ROUND_CITY, "Round City", circle),
    ] {
        execute(
            pool,
            &format!(
                "INSERT INTO {} (code, code_int, name, geog) VALUES ('{code}', {code}, '{name}', ({shape})::geography)",
                get_full_municipalities_table()
            ),
        )
        .await;
    }
    for (name, west) in [("West Town", 0.0), ("East Town", 10.0)] {
        execute(
            pool,
            &format!(
                "INSERT INTO {} (municipality_code, kind, name, source, geog) \
                 VALUES ({MERGED_CITY}, 'former_municipality', '{name}', 'test', ({})::geography)",
                get_full_districts_table(),
                rectangle((west, 0.0, 10.0, 10.0))
            ),
        )
        .await;
    }
    execute(
        pool,
        &format!(
            "INSERT INTO {} (code, name, municipality_code, geog) \
             VALUES ('test-align', 'West Borough', '{BOROUGH_CITY}', ({})::geography)",
            get_full_boroughs_table(),
            rectangle((0.0, 20.0, 10.0, 10.0))
        ),
    )
    .await;
}

async fn sector_at_place(place: Place) -> Option<Sector> {
    let (lon, lat) = lon_lat(place);
    sector_at(lon, lat).await.unwrap()
}

#[tokio::test]
async fn test_sector_at() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    /// Municipality, name and other names of a sector
    type ExpectedSector = (i32, &'static str, &'static [&'static str]);
    let cases: [(&str, Place, Option<ExpectedSector>); 5] = [
        (
            "former municipality",
            (5.0, 5.0),
            Some((MERGED_CITY, "West Town", &["East Town"])),
        ),
        (
            "borough",
            (5.0, 25.0),
            Some((BOROUGH_CITY, "West Borough", &[])),
        ),
        (
            "outside the borough of the municipality",
            (15.0, 25.0),
            Some((BOROUGH_CITY, "Borough City", &["West Borough"])),
        ),
        (
            "municipality without division",
            ROUND_CENTER,
            Some((ROUND_CITY, "Round City", &[])),
        ),
        ("outside Quebec", (50.0, 50.0), None),
    ];
    for (description, place, expected) in cases {
        let sector = sector_at_place(place).await.map(|sector| {
            (
                sector.municipality_code,
                sector.name.clone(),
                sector.others.clone(),
            )
        });
        assert_eq!(
            sector,
            expected.map(|(code, name, others)| (
                code,
                name.to_string(),
                others.iter().map(|other| other.to_string()).collect()
            )),
            "{description}"
        );
    }
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_sector_named() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    // (municipality, name, expected other names)
    let cases: [(i32, &str, Option<&[&str]>); 4] = [
        (MERGED_CITY, "East Town", Some(&["West Town"])),
        (BOROUGH_CITY, "Borough City", Some(&["West Borough"])),
        (ROUND_CITY, "East Town", None),
        (MERGED_CITY, "Unknown", None),
    ];
    for (code, name, expected) in cases {
        let sector = sector_named(code, name).await.unwrap();
        assert_eq!(
            sector.map(|sector| (sector.name.clone(), sector.others.clone())),
            expected.map(|others| (
                name.to_string(),
                others.iter().map(|other| other.to_string()).collect()
            )),
            "{code} {name}"
        );
    }
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_sector_units() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    let house = "code_utilisation = 1000";
    for (id, place, changes) in [
        ("north", (5.0, 9.0), house),
        ("south", (6.0, 1.0), "geog_changed_entrance_aligned = false"),
        ("middle-b", (5.0, 5.0), house),
        ("middle-a", (7.0, 5.0), house),
        ("on-limit", (5.0, 0.0), house),
        (
            "aligned",
            (5.0, 2.0),
            "geog_changed_entrance_aligned = true",
        ),
        ("vacant-land", (5.0, 3.0), "code_utilisation = 9100"),
        ("neighbour", (15.0, 5.0), house),
        ("center", ROUND_CENTER, house),
    ] {
        add_unit(&pool, id, place, changes).await;
    }
    let units = |sector: Option<Sector>| -> Vec<(String, f64, f64)> { sector.unwrap().units };
    let expected = |ids: &[(&str, Place)]| -> Vec<(String, f64, f64)> {
        ids.iter()
            .map(|(id, place)| {
                let (lon, lat) = lon_lat(*place);
                (format!("{ID_PREFIX}{id}"), lon, lat)
            })
            .collect()
    };
    let west_town = expected(&[
        ("on-limit", (5.0, 0.0)),
        ("south", (6.0, 1.0)),
        ("middle-a", (7.0, 5.0)),
        ("middle-b", (5.0, 5.0)),
        ("north", (5.0, 9.0)),
    ]);
    assert_eq!(units(sector_at_place((5.0, 5.0)).await), west_town);
    assert_eq!(
        units(sector_named(MERGED_CITY, "West Town").await.unwrap()),
        west_town
    );
    // On the limit of the parts of the circle: once
    assert_eq!(
        units(sector_at_place(ROUND_CENTER).await),
        expected(&[("center", ROUND_CENTER)])
    );
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_sector_area() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    let (west_town, north_limit) = ((5.0, 5.0), (5.0, 10.0));
    let outside_boroughs = (15.0, 25.0);
    // (description, place of the sector, place and meters to its north, whether the sector is still the active one there)
    let cases: [(&str, Place, Place, f64, bool); 5] = [
        ("in the sector", west_town, north_limit, -100.0, true),
        ("near the sector", west_town, north_limit, 150.0, true),
        ("far from the sector", west_town, north_limit, 400.0, false),
        (
            "outside the boroughs",
            outside_boroughs,
            outside_boroughs,
            0.0,
            true,
        ),
        (
            "back in a borough",
            outside_boroughs,
            (5.0, 25.0),
            0.0,
            false,
        ),
    ];
    for (description, sector_place, place, meters, expected) in cases {
        let area = sector_at_place(sector_place).await.unwrap().area;
        let (lon, lat) = lon_lat(place);
        let is_in_area: bool = sqlx::query_scalar(
            "SELECT ST_Intersects(ST_SetSRID(ST_GeomFromGeoJSON( \
             json_build_object('type', 'MultiPolygon', 'coordinates', $1::json)::text), 4326), \
             ST_Project(ST_Point($2, $3, 4326)::geography, $4, 0)::geometry)",
        )
        .bind(area.to_string())
        .bind(lon)
        .bind(lat)
        .bind(meters)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(is_in_area, expected, "{description}");
    }
    delete_municipalities(&pool).await;
}

/// Lots of the warnings: the first one, its neighbour, one more than 100 m north of them, and one on each side of the
/// limit of the West and East Towns
const WARNING_LOTS: [(&str, Rectangle); 5] = [
    ("1 000 001", (1.0, 1.0, 0.4, 0.4)),
    ("1 000 002", (1.4, 1.0, 0.4, 0.4)),
    ("1 000 003", (1.0, 3.0, 0.4, 0.4)),
    ("1 000 004", (9.6, 1.0, 0.4, 0.4)),
    ("1 000 005", (10.0, 1.0, 0.4, 0.4)),
];
const FIRST_LOT: Place = (1.1, 1.2);
const NEIGHBOUR_LOT: Place = (1.7, 1.2);
const FAR_LOT: Place = (1.2, 3.2);

/// Add a house of the Rue A to the property registry
///
/// * `number` - SQL values of its first and last civic numbers and of its first civic letter
async fn add_house(pool: &Pool<Postgres>, id: &str, place: Place, number: &str) {
    execute(
        pool,
        &format!(
            "INSERT INTO {} (code, descriptio) VALUES ('{STREET_CODE}', 'Rue') ON CONFLICT DO NOTHING",
            generics_table()
        ),
    )
    .await;
    add_unit(pool, id, place, "code_utilisation = 1000").await;
    add_unit_address(
        pool,
        id,
        "civic_number_start, civic_number_end, civic_letter_start, street_name",
        &format!("{number}, 'A'"),
    )
    .await;
    execute(
        pool,
        &format!(
            "UPDATE {} SET code_generique_adresse = '{STREET_CODE}' WHERE id_provinc = '{ID_PREFIX}{id}'",
            get_full_pr_addresses_table()
        ),
    )
    .await;
}

/// Add an address of the Rue A to OSM
///
/// * `element_type` - ex: `node`
async fn add_osm_address(
    pool: &Pool<Postgres>,
    id: &str,
    element_type: &str,
    place: Place,
    housenumber: &str,
) {
    let (lon, lat) = lon_lat(place);
    execute(
        pool,
        &format!(
            "INSERT INTO {} (osm_id, element_type, element_id, housenumber, street, geog) \
             VALUES ('{ID_PREFIX}{id}', '{element_type}', -1, '{housenumber}', 'Rue A', \
                 ST_Point({lon}, {lat}, 4326)::geography)",
            get_full_osm_table()
        ),
    )
    .await;
}

/// Warnings of the West Town
async fn west_town_warnings() -> Vec<Warning> {
    sector_warnings(MERGED_CITY, "West Town")
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn test_sector_addresses_to_process() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    execute(
        &pool,
        &format!(
            "INSERT INTO {} (municipality_code, normalized, corrected, rqa_name, is_complete) \
             VALUES ({MERGED_CITY}, 'rue a', 'Rue A', 'Rue A', true)",
            get_full_combined_streets_table()
        ),
    )
    .await;
    // In the property registry and in the RQA, not in OSM
    for (id, place, civic) in [
        ("north", (5.0, 9.0), 12),
        ("south", (6.0, 1.0), 14),
        ("postponed", (5.0, 5.0), 16),
        ("other-sector", (15.0, 5.0), 18),
    ] {
        add_house(&pool, id, place, &format!("{civic}, NULL, NULL")).await;
        let changes = format!("municipality_code = {MERGED_CITY}, numero_municipal = {civic}");
        add_rqa_address(&pool, id, place, &changes).await;
        for table in [
            get_full_property_registry_table(),
            get_full_pr_addresses_table(),
        ] {
            execute(
                &pool,
                &format!("UPDATE {table} SET code_int = {MERGED_CITY} WHERE id_provinc = '{ID_PREFIX}{id}'"),
            )
            .await;
        }
    }
    let refresh_names = format!(
        "REFRESH MATERIALIZED VIEW {}",
        get_full_pr_street_names_view()
    );
    execute(&pool, &refresh_names).await;
    decide(
        &door(&["postponed"], &[]),
        DoorDecision::Postpone,
        None,
        true,
    )
    .await
    .unwrap();
    let saved = || async { (saved_addresses_to_process(MERGED_CITY, "West Town").await).unwrap() };
    assert_eq!(saved().await, None);
    let addresses = (sector_addresses_to_process(MERGED_CITY, "West Town").await)
        .unwrap()
        .unwrap();
    let as_sent = serde_json::to_value(&addresses).unwrap();
    assert_eq!(saved().await, Some(as_sent));
    let found = Vec::from_iter(
        (addresses.into_iter()).map(|address| (address.unit_id.unwrap(), address.problem)),
    );
    let expected = ids_of(&["south", "north"]).into_iter();
    assert_eq!(
        found,
        Vec::from_iter(expected.map(|id| (id, AddressProblem::NotInOsm)))
    );
    assert_eq!(
        sector_addresses_to_process(MERGED_CITY, "Unknown")
            .await
            .unwrap(),
        None
    );

    // Nothing is left to process: the list saved before is replaced
    delete_units(&pool).await;
    sector_addresses_to_process(MERGED_CITY, "West Town")
        .await
        .unwrap();
    assert_eq!(saved().await, Some(json!([])));
    delete_streets(&pool).await;
    execute(&pool, &refresh_names).await;
    delete_municipalities(&pool).await;
}

/// Add a unit of `MERGED_CITY` with the addresses 12 and 14 of the Rue A, and its RQA address 14 elsewhere
async fn add_unit_with_two_addresses(pool: &Pool<Postgres>, place: Place, rqa_place: Place) {
    add_house(pool, "golf", place, "12, NULL, NULL").await;
    add_unit_address(pool, "golf", "civic_number_start, street_name", "14, 'A'").await;
    for (id, place, civic) in [("rqa-12", place, 12), ("rqa-14", rqa_place, 14)] {
        let changes = format!("municipality_code = {MERGED_CITY}, numero_municipal = {civic}");
        add_rqa_address(pool, id, place, &changes).await;
    }
    execute(
        pool,
        &format!(
            "UPDATE {units} SET code_int = {MERGED_CITY} WHERE id_provinc = '{ID_PREFIX}golf'; \
             UPDATE {addresses} SET code_int = {MERGED_CITY}, code_generique_adresse = '{STREET_CODE}' \
             WHERE id_provinc = '{ID_PREFIX}golf'; \
             INSERT INTO {streets} (municipality_code, normalized, corrected, rqa_name, is_complete) \
             VALUES ({MERGED_CITY}, 'rue a', 'Rue A', 'Rue A', true); \
             REFRESH MATERIALIZED VIEW {names}",
            units = get_full_property_registry_table(),
            addresses = get_full_pr_addresses_table(),
            streets = get_full_combined_streets_table(),
            names = get_full_pr_street_names_view(),
        ),
    )
    .await;
}

/// The property registry has a single point for the addresses of a unit, whose OSM addresses can be far from each other
#[tokio::test]
async fn test_confirm_osm_place() {
    skip_if_no_integration_tests!();
    use DoorDecision::{ConfirmOsmPlace, Note};
    /// About 330 m from each other
    const UNIT: Place = (5.0, 2.0);
    const OTHER_DOOR: Place = (5.0, 5.0);
    /// About 20 m from the unit
    const NEAR_DOOR: Place = (5.0, 2.2);
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    add_unit_with_two_addresses(&pool, UNIT, OTHER_DOOR).await;
    add_osm_address(&pool, "osm-12", "node", NEAR_DOOR, "12").await;
    add_osm_address(&pool, "osm-14", "node", OTHER_DOOR, "14").await;
    execute(
        &pool,
        &format!(
            "UPDATE {} SET municipality_code = {MERGED_CITY} WHERE osm_id LIKE '{ID_PREFIX}%'",
            get_full_osm_table()
        ),
    )
    .await;
    let to_process = || async {
        let addresses = (sector_addresses_to_process(MERGED_CITY, "West Town").await)
            .unwrap()
            .unwrap();
        Vec::from_iter(
            (addresses.into_iter()).map(|address| (address.problem, (address.lon, address.lat))),
        )
    };
    let to_correct = (AddressProblem::ToCorrectInOsm, lon_lat(UNIT));
    // Their city is still to add, where they are
    let to_complete = |place| (AddressProblem::ToComplete, lon_lat(place));
    assert_eq!(to_process().await, [to_correct, to_correct]);

    // (description, door, whether it is confirmed or undone, expected)
    let unit = door(&["golf"], &[]);
    let rqa = door(&[], &["rqa-14"]);
    let cases = [
        (
            "its RQA address only",
            &rqa,
            true,
            [to_correct, to_complete(OTHER_DOOR)],
        ),
        ("undone", &rqa, false, [to_correct, to_correct]),
        (
            "all the addresses of the unit",
            &unit,
            true,
            [to_complete(NEAR_DOOR), to_complete(OTHER_DOOR)],
        ),
    ];
    for (description, door, is_confirmed, expected) in cases {
        if is_confirmed {
            decide(door, ConfirmOsmPlace, None, true).await.unwrap();
        } else {
            undo_decision(door, ConfirmOsmPlace, true).await.unwrap();
        }
        assert_eq!(to_process().await, expected, "{description}");
    }

    // Kept apart from the other decisions
    decide(&unit, Note, Some("A text"), true).await.unwrap();
    undo_decision(&unit, Note, true).await.unwrap();
    assert_eq!(
        to_process().await,
        [to_complete(NEAR_DOOR), to_complete(OTHER_DOOR)],
        "once its note is removed"
    );
    undo_decision(&unit, ConfirmOsmPlace, true).await.unwrap();
    assert_eq!(remarks().await, [], "nothing is saved any more");

    delete_units(&pool).await;
    delete_streets(&pool).await;
    execute(
        &pool,
        &format!(
            "REFRESH MATERIALIZED VIEW {}",
            get_full_pr_street_names_view()
        ),
    )
    .await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_postponed_addresses_still_in_osm() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    let place = (5.0, 5.0);
    let (near, far, other_sector) = ((5.5, 5.0), (8.0, 5.0), (15.0, 5.0));
    /// Source of the postponed address
    #[derive(Clone, Copy)]
    enum Source {
        Unit,
        Rqa,
    }
    // (description, source, its place, whether it is postponed, place and number in OSM, whether it is to remove)
    let cases = [
        ("unit", Source::Unit, place, true, near, "12", true),
        ("RQA address", Source::Rqa, place, true, near, "12", true),
        (
            "not postponed",
            Source::Rqa,
            place,
            false,
            near,
            "12",
            false,
        ),
        ("other number", Source::Unit, place, true, near, "14", false),
        (
            "other suffix",
            Source::Unit,
            place,
            true,
            near,
            "12A",
            false,
        ),
        (
            "farther than 150 m",
            Source::Unit,
            place,
            true,
            far,
            "12",
            false,
        ),
        (
            "other sector",
            Source::Rqa,
            other_sector,
            true,
            other_sector,
            "12",
            false,
        ),
    ];
    for (description, source, place, is_postponed, osm_place, osm_number, expected) in cases {
        let door = match source {
            Source::Unit => {
                add_house(&pool, "postponed", place, "12, NULL, NULL").await;
                for table in [
                    get_full_property_registry_table(),
                    get_full_pr_addresses_table(),
                ] {
                    let set_city = format!(
                        "UPDATE {table} SET code_int = {MERGED_CITY} WHERE id_provinc = '{ID_PREFIX}postponed'"
                    );
                    execute(&pool, &set_city).await;
                }
                door(&["postponed"], &[])
            }
            Source::Rqa => {
                let city = format!("municipality_code = {MERGED_CITY}");
                add_rqa_address(&pool, "postponed", place, &city).await;
                door(&[], &["postponed"])
            }
        };
        add_osm_address(&pool, "address", "node", osm_place, osm_number).await;
        if is_postponed {
            decide(&door, DoorDecision::Postpone, None, true)
                .await
                .unwrap();
        }
        let addresses = (sector_addresses_to_process(MERGED_CITY, "West Town").await)
            .unwrap()
            .unwrap();
        let to_remove = Vec::from_iter(
            (addresses.into_iter())
                .filter(|address| address.problem == AddressProblem::ToRemove)
                .map(|address| (address.unit_id, address.rqa_id)),
        );
        let id = Some(format!("{ID_PREFIX}postponed"));
        let ids = match source {
            Source::Unit => (id, None),
            Source::Rqa => (None, id),
        };
        let expected = if expected { vec![ids] } else { vec![] };
        assert_eq!(to_remove, expected, "{description}");
        delete_units(&pool).await;
    }
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_sector_warnings() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    create_cadastre(&pool, &WARNING_LOTS, None).await;
    enum Point {
        /// Place, and changes of the 12, Rue A
        Rqa(Place, &'static str),
        /// Place in the RQA and moved place of the 14, Rue A
        MovedRqa(Place, Place),
        /// Type of its element, place and civic number
        Osm(&'static str, Place, &'static str),
    }
    let number_14 = "numero_municipal = 14";
    let first = ("first", (1.2, 1.2), "12, NULL, NULL");
    let neighbour = ("neighbour", (1.6, 1.2), "14, NULL, NULL");
    /// Id, place and civic numbers of a house
    type House = (&'static str, Place, &'static str);
    // (description, point, houses, expected house)
    let cases: [(&str, Point, Vec<House>, Option<&str>); 15] = [
        (
            "RQA address in the lot of its neighbour",
            Point::Rqa(FIRST_LOT, number_14),
            vec![first, neighbour],
            Some("neighbour"),
        ),
        (
            "OSM address in the lot of its neighbour",
            Point::Osm("node", FIRST_LOT, "14"),
            vec![first, neighbour],
            Some("neighbour"),
        ),
        (
            "lot without house",
            Point::Rqa(FIRST_LOT, number_14),
            vec![neighbour],
            Some("neighbour"),
        ),
        (
            "nearest of the houses with its number",
            Point::Rqa(FIRST_LOT, number_14),
            vec![("farther", NEIGHBOUR_LOT, "14, NULL, NULL"), neighbour],
            Some("neighbour"),
        ),
        (
            "with a suffix",
            Point::Osm("node", FIRST_LOT, "14 a"),
            vec![neighbour, ("suffix", NEIGHBOUR_LOT, "14, NULL, 'A'")],
            Some("suffix"),
        ),
        (
            "range of the other parity in its lot",
            Point::Rqa(FIRST_LOT, number_14),
            vec![("range", (1.2, 1.2), "11, 17, NULL"), neighbour],
            Some("neighbour"),
        ),
        (
            "range with its number in its lot",
            Point::Rqa(FIRST_LOT, number_14),
            vec![("range", (1.2, 1.2), "12, 16, NULL"), neighbour],
            None,
        ),
        (
            "in its lot",
            Point::Rqa(NEIGHBOUR_LOT, number_14),
            vec![first, neighbour],
            None,
        ),
        (
            "same number on another street",
            Point::Rqa(
                FIRST_LOT,
                "numero_municipal = 14, odonyme_recompose_normal = 'Rue B'",
            ),
            vec![first, neighbour],
            None,
        ),
        (
            "farther than 100 m",
            Point::Rqa(FAR_LOT, number_14),
            vec![first, neighbour],
            None,
        ),
        (
            "ended RQA address",
            Point::Rqa(FIRST_LOT, "numero_municipal = 14, date_fin = '2026-01-01'"),
            vec![first, neighbour],
            None,
        ),
        (
            "RQA address moved to its lot",
            Point::MovedRqa(FIRST_LOT, NEIGHBOUR_LOT),
            vec![first, neighbour],
            None,
        ),
        (
            "RQA address moved to the lot of its neighbour",
            Point::MovedRqa(NEIGHBOUR_LOT, FIRST_LOT),
            vec![first, neighbour],
            Some("neighbour"),
        ),
        (
            "OSM building",
            Point::Osm("way", FIRST_LOT, "14"),
            vec![first, neighbour],
            None,
        ),
        (
            "outside any lot",
            Point::Rqa((0.9, 1.2), number_14),
            vec![first, neighbour],
            None,
        ),
    ];
    for (description, point, houses, expected) in cases {
        for (id, place, number) in houses {
            add_house(&pool, id, place, number).await;
        }
        match point {
            Point::Rqa(place, changes) => add_rqa_address(&pool, "point", place, changes).await,
            Point::MovedRqa(place, moved) => {
                add_rqa_address(&pool, "point", place, number_14).await;
                move_rqa_address(&pool, "point", moved).await;
            }
            Point::Osm(element_type, place, housenumber) => {
                add_osm_address(&pool, "point", element_type, place, housenumber).await
            }
        }
        let units: Vec<String> = west_town_warnings()
            .await
            .into_iter()
            .map(|warning| warning.unit_id.replace(ID_PREFIX, ""))
            .collect();
        assert_eq!(units, Vec::from_iter(expected), "{description}");
        delete_units(&pool).await;
    }
    delete_cadastre(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_sector_warnings_of_same_owners() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    let first = ("first", (1.2, 1.2), "12, NULL, NULL");
    let neighbour = ("neighbour", (1.6, 1.2), "14, NULL, NULL");
    let without_number = ("no-number", (1.2, 1.2), "NULL, NULL, NULL");
    let [first_lot, neighbour_lot] = [WARNING_LOTS[0].1, WARNING_LOTS[1].1];
    // Same lots, with a street of about 8 m between them
    let across_street = [
        (WARNING_LOTS[0].0, (1.0, 1.0, 0.3, 0.4)),
        (WARNING_LOTS[1].0, neighbour_lot),
    ];
    let same_numbers = |owners: &'static str, neighbour_owners: &'static str| {
        vec![
            (WARNING_LOTS[0].0, Some(first_lot), owners),
            (WARNING_LOTS[1].0, Some(neighbour_lot), neighbour_owners),
        ]
    };
    type FormerLots = Vec<(&'static str, Option<Rectangle>, &'static str)>;
    struct Case {
        description: &'static str,
        /// Lot of the address, then the one of the 14, Rue A
        lots: Vec<(&'static str, Rectangle)>,
        former_lots: FormerLots,
        /// Id, place and civic numbers of the houses
        houses: Vec<(&'static str, Place, &'static str)>,
        has_warning: bool,
    }
    let lots = WARNING_LOTS[..2].to_vec();
    let cases = [
        Case {
            description: "same owner",
            lots: lots.clone(),
            former_lots: same_numbers("Proprio A", "Proprio A"),
            houses: vec![neighbour],
            has_warning: false,
        },
        Case {
            description: "same owners in another order",
            lots: lots.clone(),
            former_lots: same_numbers("Proprio A|Proprio B", "Proprio B | Proprio A"),
            houses: vec![neighbour],
            has_warning: false,
        },
        Case {
            description: "divided lot",
            lots: lots.clone(),
            former_lots: vec![("1 000 009", Some((1.0, 1.0, 0.8, 0.4)), "Proprio A")],
            houses: vec![neighbour],
            has_warning: false,
        },
        Case {
            description: "unit without civic number in the lot of the address",
            lots: lots.clone(),
            former_lots: same_numbers("Proprio A", "Proprio A"),
            houses: vec![without_number, neighbour],
            has_warning: false,
        },
        Case {
            description: "house with another number in the lot of the address",
            lots: lots.clone(),
            former_lots: same_numbers("Proprio A", "Proprio A"),
            houses: vec![first, neighbour],
            has_warning: true,
        },
        Case {
            description: "one of the owners only",
            lots: lots.clone(),
            former_lots: same_numbers("Proprio A|Proprio B", "Proprio A"),
            houses: vec![neighbour],
            has_warning: true,
        },
        Case {
            description: "no known owner",
            lots: lots.clone(),
            former_lots: same_numbers("", " | "),
            houses: vec![neighbour],
            has_warning: true,
        },
        Case {
            description: "same owner across a street",
            lots: across_street.to_vec(),
            former_lots: same_numbers("Proprio A", "Proprio A"),
            houses: vec![neighbour],
            has_warning: true,
        },
    ];
    for case in cases {
        create_cadastre(&pool, &case.lots, Some(&case.former_lots)).await;
        for (id, place, number) in case.houses {
            add_house(&pool, id, place, number).await;
        }
        add_rqa_address(&pool, "point", FIRST_LOT, "numero_municipal = 14").await;
        assert_eq!(
            west_town_warnings().await.len(),
            usize::from(case.has_warning),
            "{}",
            case.description
        );
        delete_units(&pool).await;
    }
    delete_cadastre(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_sector_warnings_of_limit() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    create_municipalities(&pool).await;
    create_cadastre(&pool, &WARNING_LOTS, None).await;
    // The address is in the East Town, its house in the West Town
    add_house(&pool, "neighbour", (9.9, 1.2), "14, NULL, NULL").await;
    add_rqa_address(&pool, "point", (10.1, 1.2), "numero_municipal = 14").await;
    for (name, expected) in [("East Town", 1), ("West Town", 0)] {
        let warnings = sector_warnings(MERGED_CITY, name).await.unwrap().unwrap();
        assert_eq!(warnings.len(), expected, "{name}");
    }
    delete_cadastre(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// Three apartments of the RQA and an OSM node in the lot of their neighbour, from south to north
async fn add_misplaced_addresses(pool: &Pool<Postgres>) {
    create_municipalities(pool).await;
    create_cadastre(pool, &WARNING_LOTS, None).await;
    add_house(pool, "neighbour", (1.6, 1.2), "14, NULL, NULL").await;
    for id in ["c", "a", "b"] {
        add_rqa_address(pool, id, FIRST_LOT, "numero_municipal = 14").await;
    }
    add_osm_address(pool, "node", "node", (1.1, 1.1), "14").await;
}

#[tokio::test]
async fn test_sector_warnings_content() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_misplaced_addresses(&pool).await;
    let warning = |source, ids: &[&str], place| {
        let (lon, lat) = lon_lat(place);
        Warning {
            kind: WarningKind::OtherLot,
            source,
            ids: ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect(),
            lon,
            lat,
            text: "14 Rue A".to_string(),
            unit_id: format!("{ID_PREFIX}neighbour"),
        }
    };
    let expected = [
        warning(WarningSource::Osm, &["node"], (1.1, 1.1)),
        warning(WarningSource::Rqa, &["a", "b", "c"], FIRST_LOT),
    ];
    assert_eq!(west_town_warnings().await, expected);
    assert_eq!(
        serde_json::to_value(&expected[0]).unwrap(),
        serde_json::json!({
            "kind": "other_lot", "source": "osm", "ids": ["test-align-node"], "lon": -49.9989, "lat": 47.0011,
            "text": "14 Rue A", "unitId": "test-align-neighbour"
        })
    );
    assert_eq!(
        sector_warnings(MERGED_CITY, "East Town").await.unwrap(),
        Some(vec![])
    );
    assert_eq!(sector_warnings(MERGED_CITY, "Unknown").await.unwrap(), None);
    delete_cadastre(&pool).await;
    assert_eq!(west_town_warnings().await, [], "without cadastre");
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// Mark the warnings of test addresses as checked, or to check again
async fn check_other_lot(source: WarningSource, ids: &[&str], checked: bool) -> anyhow::Result<()> {
    let ids: Vec<String> = ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect();
    check_warning(WarningKind::OtherLot, source, &ids, checked, true).await
}

#[tokio::test]
async fn test_check_warning() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_misplaced_addresses(&pool).await;
    let sources = || async {
        let warnings = west_town_warnings().await;
        Vec::from_iter(warnings.into_iter().map(|warning| warning.source))
    };
    use WarningSource::{Osm, Rqa};
    let apartments = ["a", "b", "c"];

    check_other_lot(Rqa, &apartments, true).await.unwrap();
    assert_eq!(sources().await, [Osm], "RQA checked");
    check_other_lot(Osm, &["node"], true).await.unwrap();
    check_other_lot(Osm, &["node"], true).await.unwrap();
    assert_eq!(sources().await, [], "both checked, one twice");
    check_other_lot(Osm, &["node"], false).await.unwrap();
    assert_eq!(sources().await, [Osm], "OSM to check again");
    check_other_lot(Osm, &["node"], true).await.unwrap();

    execute(
        &pool,
        &format!(
            "UPDATE {} SET date_modification = '2026-12-01' WHERE identifiant_unique_adresse = '{ID_PREFIX}b'; \
             UPDATE {} SET postcode = 'H0H 0H0' WHERE osm_id = '{ID_PREFIX}node'",
            get_full_rqa_table(),
            get_full_osm_table()
        ),
    )
    .await;
    assert_eq!(sources().await, [Osm, Rqa], "changed since");
    check_other_lot(Rqa, &apartments, true).await.unwrap();
    add_rqa_address(&pool, "d", FIRST_LOT, "numero_municipal = 14").await;
    assert_eq!(sources().await, [Osm, Rqa], "new apartment");

    delete_cadastre(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_check_warning_refused() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_misplaced_addresses(&pool).await;
    use WarningSource::{Osm, Rqa};
    // (description, source, ids, reference, text of the error)
    let cases: [(&str, WarningSource, &[&str], bool, &str); 4] = [
        (
            "unknown RQA address",
            Rqa,
            &["a", "unknown"],
            true,
            "not found",
        ),
        ("unknown OSM node", Osm, &["unknown"], true, "not found"),
        ("without address", Rqa, &[], true, "without address"),
        (
            "copy of the property registry",
            Rqa,
            &["a", "b", "c"],
            false,
            "DB_PROPERTY_REGISTRY_IS_REFERENCE",
        ),
    ];
    for (description, source, ids, reference, expected) in cases {
        let ids: Vec<String> = ids.iter().map(|id| format!("{ID_PREFIX}{id}")).collect();
        let error = check_warning(WarningKind::OtherLot, source, &ids, true, reference)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "{description}: {error}"
        );
    }
    let checked: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {} WHERE source_id LIKE '{ID_PREFIX}%'",
        get_full_combined_checked_warnings_table()
    ))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(checked, 0);
    delete_cadastre(&pool).await;
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// Add units of `MERGED_CITY` not aligned, on the same street, without any other unit: a house, a range of civic numbers,
/// and one without number
async fn add_decidable_units(pool: &Pool<Postgres>) {
    delete_units(pool).await;
    delete_municipalities(pool).await;
    create_municipalities(pool).await;
    let code = format!("code_int = {MERGED_CITY}");
    for (id, place, numbers) in [
        ("house", (1.0, 1.0), "12, NULL"),
        ("range", (2.0, 1.0), "14, 18"),
        ("no-number", (3.0, 1.0), "NULL, NULL"),
    ] {
        add_unit(pool, id, place, &code).await;
        add_unit_address(
            pool,
            id,
            "civic_number_start, civic_number_end, street_name",
            &format!("{numbers}, 'Rue NEUVE'"),
        )
        .await;
    }
}

/// Units and RQA addresses of a door, by their id after `ID_PREFIX`
fn door(unit_ids: &[&str], rqa_ids: &[&str]) -> DoorAddresses {
    DoorAddresses {
        unit_ids: ids_of(unit_ids),
        rqa_ids: ids_of(rqa_ids),
    }
}

/// Id of the units postponed, with their reason and whether they are to validate again
async fn postponed_units() -> Vec<(String, Option<String>, bool)> {
    let units = registry_tile(BOUNDS).await.unwrap().units;
    let postponed = units.into_iter().filter_map(|unit| {
        let Postponed { reason, revalidate } = unit.postponed?;
        Some((unit.id.replace(ID_PREFIX, ""), reason, revalidate))
    });
    postponed.collect()
}

/// Reports and notes of the units and of the RQA points of the tile, with their first id
async fn remarks() -> Vec<(String, Vec<Remark>)> {
    let tile = registry_tile(BOUNDS).await.unwrap();
    let of_units = tile.units.into_iter().map(|unit| (unit.id, unit.remarks));
    let of_points =
        (tile.rqa_points.into_iter()).map(|point| (point.ids[0].clone(), point.remarks));
    (of_units.chain(of_points))
        .filter(|(_, remarks)| !remarks.is_empty())
        .map(|(id, remarks)| (id.replace(ID_PREFIX, ""), remarks))
        .collect()
}

fn remark(kind: DoorDecision, text: Option<&str>) -> Remark {
    Remark {
        kind,
        text: text.map(str::to_string),
    }
}

/// Ids of the units to align of the sector `West Town`
async fn west_town_units() -> Vec<String> {
    let sector = sector_named(MERGED_CITY, "West Town").await.unwrap();
    let ids = (sector.unwrap().units.into_iter()).map(|(id, _, _)| id.replace(ID_PREFIX, ""));
    ids.collect()
}

#[tokio::test]
async fn test_postpone_units() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_decidable_units(&pool).await;
    let demolished = || Some("Probably demolished".to_string());
    let postponed = |id: &str, reason, revalidate| (id.to_string(), reason, revalidate);
    let postpone = async |ids: &[&str], reason: Option<&str>| {
        decide(&door(ids, &[]), DoorDecision::Postpone, reason, true)
            .await
            .unwrap()
    };

    postpone(&["house", "range"], None).await;
    let saved = postpone(&["house"], demolished().as_deref()).await;
    let house = &saved.units[&format!("{ID_PREFIX}house")];
    assert_eq!(house.postponed.as_ref().unwrap().reason, demolished());
    assert_eq!(
        postponed_units().await,
        [
            postponed("house", demolished(), false),
            postponed("range", None, false)
        ]
    );
    assert_eq!(west_town_units().await, ["no-number"], "not to align");
    // As the address validation finds them: by the first number and the name of the street
    let decisions = get_pr_address_decisions(MERGED_CITY).await.unwrap();
    for (id, civic) in [("house", 12), ("range", 14)] {
        let key = (format!("{ID_PREFIX}{id}"), civic, "Rue NEUVE".to_string());
        assert_eq!(
            decisions[&key].action,
            Some(AddressAction::Postpone),
            "{id}"
        );
    }

    execute(
        &pool,
        &format!(
            "UPDATE {} SET code_utilisation = 4600 WHERE id_provinc = '{ID_PREFIX}house'",
            get_full_property_registry_table()
        ),
    )
    .await;
    assert_eq!(
        postponed_units().await,
        [
            postponed("house", demolished(), true),
            postponed("range", None, false)
        ],
        "changed since"
    );
    assert_eq!(west_town_units().await, ["house", "no-number"]);

    postpone(&["house"], None).await;
    let saved = undo_decision(&door(&["range"], &[]), DoorDecision::Postpone, true)
        .await
        .unwrap();
    assert!(saved.units.is_empty());
    assert_eq!(
        postponed_units().await,
        [postponed("house", demolished(), false)],
        "again, and undone"
    );
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// RQA addresses without unit are postponed on their own
#[tokio::test]
async fn test_postpone_rqa_address() {
    skip_if_no_integration_tests!();
    use DoorDecision::{Note, Postpone};
    let pool = test_pool().await;
    add_ignorable_addresses(&pool).await;
    let point = async || {
        let points = registry_tile(BOUNDS).await.unwrap().rqa_points;
        points.into_iter().next().unwrap().postponed
    };
    let postponed = |revalidate| {
        Some(Postponed {
            reason: Some("Building site".to_string()),
            revalidate,
        })
    };
    let alone = door(&[], &["12-1"]);
    let saved = decide(&alone, Postpone, Some("Building site"), true)
        .await
        .unwrap();
    assert_eq!(
        saved.rqa_postponed.into_values().next(),
        postponed(false),
        "answer"
    );
    assert_eq!(point().await, postponed(false));
    assert_eq!(postponed_units().await, [], "not the unit");

    execute(
        &pool,
        &format!(
            "UPDATE {} SET date_modification = '2026-12-01' WHERE identifiant_unique_adresse = '{ID_PREFIX}12-1'",
            get_full_rqa_table()
        ),
    )
    .await;
    assert_eq!(point().await, postponed(true), "changed since");
    decide(&alone, Note, Some("A text"), true).await.unwrap();
    assert_eq!(point().await, postponed(true), "with a note");

    undo_decision(&alone, Postpone, true).await.unwrap();
    assert_eq!(point().await, None, "undone");
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// A postponed address is to validate again after a year, whatever was added to it since, until it is postponed again
#[tokio::test]
async fn test_postponed_for_a_year() {
    skip_if_no_integration_tests!();
    use DoorDecision::{Note, Postpone};
    let pool = test_pool().await;
    // (description, age of the decision, whether it is to validate again)
    let cases = [
        (
            "less than a year",
            "interval '1 year' - interval '1 day'",
            false,
        ),
        ("a year", "interval '1 year'", true),
    ];
    for (description, age, expected) in cases {
        add_ignorable_addresses(&pool).await;
        let (unit, rqa) = (door(&["house"], &[]), door(&[], &["12-1"]));
        let revalidated = async || {
            let tile = registry_tile(BOUNDS).await.unwrap();
            let of_units = tile.units.into_iter().filter_map(|unit| unit.postponed);
            let of_points = (tile.rqa_points.into_iter()).filter_map(|point| point.postponed);
            Vec::from_iter((of_units.chain(of_points)).map(|postponed| postponed.revalidate))
        };
        for door in [&unit, &rqa] {
            decide(door, Postpone, None, true).await.unwrap();
        }
        execute(
            &pool,
            &format!(
                "UPDATE {} SET postponed_at = now() - ({age}) WHERE source_id LIKE '{ID_PREFIX}%'",
                get_full_combined_address_decisions_table()
            ),
        )
        .await;
        for door in [&unit, &rqa] {
            decide(door, Note, Some("A text"), true).await.unwrap();
        }
        assert_eq!(revalidated().await, [expected; 2], "{description}");
        assert_eq!(
            west_town_units().await.contains(&"house".to_string()),
            expected,
            "{description}: to align"
        );
        for door in [&unit, &rqa] {
            decide(door, Postpone, None, true).await.unwrap();
        }
        assert_eq!(revalidated().await, [false; 2], "{description}: again");
    }
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_decide_reports_and_notes() {
    skip_if_no_integration_tests!();
    use DoorDecision::{NoPostalCode, Note, Report, ReportMamh};
    let pool = test_pool().await;
    let text = Some("A text");

    struct Case {
        description: &'static str,
        kind: DoorDecision,
        units: &'static [&'static str],
        rqa: &'static [&'static str],
        /// Ids having it
        expected: &'static [&'static str],
        /// Whether its RQA report is the one of an address missing in the RQA
        is_kept: bool,
    }
    let cases = [
        Case {
            description: "RQA report of its addresses",
            kind: Report,
            units: &["house"],
            rqa: &["12-1", "12-2"],
            expected: &["12-1", "12-2"],
            is_kept: false,
        },
        Case {
            description: "RQA report of the address it does not have",
            kind: Report,
            units: &["house"],
            rqa: &[],
            expected: &["house"],
            is_kept: true,
        },
        Case {
            description: "MAMH report of the units",
            kind: ReportMamh,
            units: &["house", "range"],
            rqa: &["12-1"],
            expected: &["house", "range"],
            is_kept: false,
        },
        Case {
            description: "MAMH report of the address without unit",
            kind: ReportMamh,
            units: &[],
            rqa: &["12-1"],
            expected: &["12-1"],
            is_kept: false,
        },
        Case {
            description: "RQA addresses without postal code",
            kind: NoPostalCode,
            units: &["house"],
            rqa: &["12-1", "12-2"],
            expected: &["12-1", "12-2"],
            is_kept: false,
        },
        Case {
            description: "note of the units",
            kind: Note,
            units: &["house"],
            rqa: &["12-1"],
            expected: &["house"],
            is_kept: false,
        },
        Case {
            description: "note of a unit without civic number",
            kind: Note,
            units: &["no-number"],
            rqa: &["12-1"],
            expected: &["12-1"],
            is_kept: false,
        },
        Case {
            description: "note of the RQA addresses",
            kind: Note,
            units: &[],
            rqa: &["12-1"],
            expected: &["12-1"],
            is_kept: false,
        },
    ];
    for Case {
        description,
        kind,
        units,
        rqa,
        expected,
        is_kept,
    } in cases
    {
        add_decidable_units(&pool).await;
        for (id, x) in [("12-1", 5.0), ("12-2", 6.0)] {
            let code = format!("municipality_code = {MERGED_CITY}");
            add_rqa_address(&pool, id, (x, 1.0), &code).await;
        }
        let door = door(units, rqa);
        let saved = decide(&door, kind, text, true).await.unwrap();
        let expected_remarks =
            Vec::from_iter((expected.iter()).map(|id| (id.to_string(), vec![remark(kind, text)])));
        assert_eq!(remarks().await, expected_remarks, "{description}");
        let mut answered = Vec::from_iter(
            (saved.units.into_iter().map(|(id, unit)| (id, unit.remarks)))
                .chain(saved.rqa)
                .map(|(id, remarks)| (id.replace(ID_PREFIX, ""), remarks)),
        );
        answered.sort_by(|(a, _), (b, _)| a.cmp(b));
        assert_eq!(answered, expected_remarks, "{description}: answer");

        let reports = get_reports_geojson(MERGED_CITY).await.unwrap();
        let reports = Vec::from_iter((reports["features"].as_array().unwrap().iter()).map(
            |feature| {
                let properties = &feature["properties"];
                let reason = if is_kept {
                    "raison_decision"
                } else {
                    "raison_signalement"
                };
                (properties["correction"].clone(), properties[reason].clone())
            },
        ));
        let correction = if is_kept {
            "adresse_manquante"
        } else {
            "adresse_signalee"
        };
        let expected_reports = if kind == Report {
            vec![(json!(correction), json!(text)); expected.len()]
        } else {
            vec![]
        };
        assert_eq!(reports, expected_reports, "{description}: RQA reports");

        // Saved again without text: the former one is kept
        if kind != Note {
            decide(&door, kind, None, true).await.unwrap();
            assert_eq!(remarks().await, expected_remarks, "{description}: again");
        }
        let saved = undo_decision(&door, kind, true).await.unwrap();
        assert!(
            saved.units.is_empty() && saved.rqa.is_empty(),
            "{description}: undone"
        );
        assert_eq!(remarks().await, [], "{description}: undone");
    }
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// The decisions of an address do not undo each other, except the one keeping an address the RQA does not have, which
/// is no longer postponed
#[tokio::test]
async fn test_undo_decision_keeps_the_others() {
    skip_if_no_integration_tests!();
    use DoorDecision::{Note, Postpone, Report, ReportMamh};
    let pool = test_pool().await;
    // (decisions, undone one, whether it is still postponed, reports and note left)
    let cases: [(&[DoorDecision], DoorDecision, bool, &[DoorDecision]); 9] = [
        (&[Note, Postpone], Postpone, false, &[Note]),
        (&[Note, Postpone], Note, true, &[]),
        (&[Note, Report], Report, false, &[Note]),
        (&[Note, ReportMamh], ReportMamh, false, &[Note]),
        (&[Note, ReportMamh], Note, false, &[ReportMamh]),
        (&[Report, Note], Note, false, &[Report]),
        (&[Report, Postpone], Report, true, &[]),
        (&[Postpone, Report], Postpone, false, &[Report]),
        (&[Note], Report, false, &[Note]),
    ];
    for (decisions, undone, is_postponed, kinds) in cases {
        let description = format!("{decisions:?}, {undone:?} undone");
        add_decidable_units(&pool).await;
        let house = door(&["house"], &[]);
        for decision in decisions {
            decide(&house, *decision, Some("A text"), true)
                .await
                .unwrap();
        }
        undo_decision(&house, undone, true).await.unwrap();
        assert_eq!(
            !postponed_units().await.is_empty(),
            is_postponed,
            "{description}"
        );
        let left = Vec::from_iter((remarks().await.into_iter()).flat_map(|(_, remarks)| remarks));
        let left = Vec::from_iter(left.into_iter().map(|remark| remark.kind));
        assert_eq!(left, kinds, "{description}");
    }
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// A note is kept when a decision taken in the address validation is undone
#[tokio::test]
async fn test_note_kept_without_the_decisions_of_the_address_validation() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    for (action, osm_id) in [
        (AddressAction::Ignore, None),
        (AddressAction::Keep, None),
        (AddressAction::Report, None),
        (AddressAction::AcceptOsmButUpdatePr, Some("osm")),
        (AddressAction::ForceOsm, Some("osm")),
    ] {
        add_decidable_units(&pool).await;
        add_osm_address(&pool, "osm", "node", (1.0, 1.0), "12").await;
        let house = door(&["house"], &[]);
        decide(&house, DoorDecision::Note, Some("A text"), true)
            .await
            .unwrap();
        let address = DecidedAddress::Pr(PrAddressKey {
            id_provinc: house.unit_ids[0].clone(),
            numero: 12,
            odonyme: "Rue NEUVE".to_string(),
        });
        let osm_id = osm_id.map(|id| format!("{ID_PREFIX}{id}"));
        decide_address(&address, action, None, osm_id.as_deref(), None)
            .await
            .unwrap();
        match action {
            AddressAction::Report => undo_address_report(&address, action).await,
            AddressAction::AcceptOsmButUpdatePr => unaccept_osm_address(&address).await,
            AddressAction::ForceOsm => unforce_osm_address(&address).await,
            _ => undo_address_action(&address).await,
        }
        .unwrap();
        let note = remark(DoorDecision::Note, Some("A text"));
        assert_eq!(
            remarks().await,
            [("house".to_string(), vec![note])],
            "{action:?}"
        );
    }
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// Units of `add_decidable_units`, all at the number 12 but `range`, which the property registry has in `MERGED_CITY`,
/// and the RQA address `12-1`
async fn add_ignorable_addresses(pool: &Pool<Postgres>) {
    add_decidable_units(pool).await;
    execute(
        pool,
        &format!(
            "UPDATE {} SET code_int = {MERGED_CITY} WHERE id_provinc LIKE '{ID_PREFIX}%'",
            get_full_pr_addresses_table()
        ),
    )
    .await;
    let changes =
        format!("municipality_code = {MERGED_CITY}, odonyme_recompose_normal = 'Rue Neuve'");
    add_rqa_address(pool, "12-1", (5.0, 1.0), &changes).await;
}

#[tokio::test]
async fn test_ignore_addresses() {
    skip_if_no_integration_tests!();
    use DoorDecision::{Ignore, Postpone};
    let pool = test_pool().await;
    // (description, units, RQA addresses, those then ignored, units left to align): the same number on the same street is
    // ignored in every source
    type Case = (
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let cases: [Case; 3] = [
        (
            "unit and its RQA address",
            &["house"],
            &["12-1"],
            &["house", "12-1"],
            &["no-number", "range"],
        ),
        (
            "RQA address alone",
            &[],
            &["12-1"],
            &["house", "12-1"],
            &["no-number", "range"],
        ),
        (
            "range, by its first number",
            &["range"],
            &[],
            &["range"],
            &["house", "no-number"],
        ),
    ];
    for (description, units, rqa, expected, left) in cases {
        add_ignorable_addresses(&pool).await;
        let door = door(units, rqa);
        if !units.is_empty() {
            decide(&door, Postpone, None, true).await.unwrap();
        }
        let saved = decide(&door, Ignore, Some("Gone"), true).await.unwrap();
        assert_eq!(saved.units.len(), units.len(), "{description}: answer");
        assert_eq!(saved.rqa.len(), rqa.len(), "{description}: answer");
        let ignored = remark(Ignore, Some("Gone"));
        let expected =
            Vec::from_iter((expected.iter()).map(|id| (id.to_string(), vec![ignored.clone()])));
        assert_eq!(remarks().await, expected, "{description}");
        assert_eq!(
            postponed_units().await,
            [],
            "{description}: no longer postponed"
        );
        let mut units_left = west_town_units().await;
        units_left.sort();
        assert_eq!(units_left, left, "{description}: to align");

        // Without text, the former one is kept
        decide(&door, Ignore, None, true).await.unwrap();
        assert_eq!(remarks().await, expected, "{description}: again");
        let saved = undo_decision(&door, Ignore, true).await.unwrap();
        assert!(
            saved.units.is_empty() && saved.rqa.is_empty(),
            "{description}: undone"
        );
        assert_eq!(remarks().await, [], "{description}: undone");
        assert_eq!(west_town_units().await.len(), 3, "{description}: undone");
    }
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// A unit with a number which is not ignored is still to align
#[tokio::test]
async fn test_ignored_number_of_a_unit_with_others() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_ignorable_addresses(&pool).await;
    add_unit_address(
        &pool,
        "house",
        "civic_number_start, street_name",
        "20, 'Rue NEUVE'",
    )
    .await;
    decide(&door(&[], &["12-1"]), DoorDecision::Ignore, None, true)
        .await
        .unwrap();
    let ignored = remark(DoorDecision::Ignore, None);
    assert_eq!(remarks().await, [("12-1".to_string(), vec![ignored])]);
    assert_eq!(west_town_units().await.len(), 3);
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

/// The map editor removes the address from OSM: its fingerprint there is not saved, unlike in the address validation
#[tokio::test]
async fn test_ignored_address_without_osm_fingerprint() {
    skip_if_no_integration_tests!();
    let pool = test_pool().await;
    add_ignorable_addresses(&pool).await;
    add_osm_address(&pool, "osm", "node", (1.0, 1.0), "12").await;
    execute(
        &pool,
        &format!(
            "UPDATE {} SET street = 'Rue Neuve', municipality_code = {MERGED_CITY} WHERE osm_id = '{ID_PREFIX}osm'",
            get_full_osm_table()
        ),
    )
    .await;
    let sources = async || {
        let sources: Vec<String> = sqlx::query_scalar(&format!(
            "SELECT jsonb_object_keys(source_versions) AS source FROM {} WHERE municipality_code = {MERGED_CITY} \
             ORDER BY source",
            get_full_combined_ignored_addresses_table()
        ))
        .fetch_all(&pool)
        .await
        .unwrap();
        sources
    };
    let rqa = DecidedAddress::Rqa {
        identifiant_unique_adresse: format!("{ID_PREFIX}12-1"),
    };
    decide_address(&rqa, AddressAction::Ignore, None, None, None)
        .await
        .unwrap();
    let in_address_validation = sources().await;
    assert!(in_address_validation.contains(&"osm".to_string()));
    decide(&door(&[], &["12-1"]), DoorDecision::Ignore, None, true)
        .await
        .unwrap();
    let mut without_osm = in_address_validation;
    without_osm.retain(|source| source != "osm");
    assert_eq!(sources().await, without_osm);
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}

#[tokio::test]
async fn test_decisions_refused() {
    skip_if_no_integration_tests!();
    use DoorDecision::{Note, Postpone, Report};
    let pool = test_pool().await;
    add_decidable_units(&pool).await;
    let copy = "DB_PROPERTY_REGISTRY_IS_REFERENCE";
    // (description, units, decision, text, reference, text of the error)
    type Case = (
        &'static str,
        &'static [&'static str],
        DoorDecision,
        Option<&'static str>,
        bool,
        &'static str,
    );
    let cases: [Case; 8] = [
        (
            "copy of the property registry",
            &["house"],
            Postpone,
            None,
            false,
            copy,
        ),
        (
            "without address",
            &[],
            Postpone,
            None,
            true,
            "Address not found",
        ),
        (
            "unknown unit",
            &["unknown"],
            Report,
            None,
            true,
            "Address not found",
        ),
        (
            "without civic number",
            &["no-number"],
            Postpone,
            None,
            true,
            "Address not found",
        ),
        (
            "without civic number",
            &["no-number"],
            Note,
            Some("A text"),
            true,
            "Address not found",
        ),
        (
            "postal code of an address the RQA does not have",
            &["house"],
            DoorDecision::NoPostalCode,
            None,
            true,
            "Address not found",
        ),
        (
            "note without text",
            &["house"],
            Note,
            None,
            true,
            "without text",
        ),
        (
            "empty note",
            &["house"],
            Note,
            Some(" "),
            true,
            "without text",
        ),
    ];
    for (description, units, decision, text, reference, expected) in cases {
        let error = decide(&door(units, &[]), decision, text, reference)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "{description}: {error}"
        );
    }
    assert_eq!(postponed_units().await, []);
    assert_eq!(remarks().await, []);

    let house = door(&["house"], &[]);
    decide(&house, Postpone, None, true).await.unwrap();
    let error = undo_decision(&house, Postpone, false).await.unwrap_err();
    assert!(error.to_string().contains(copy), "undone: {error}");
    assert_eq!(postponed_units().await.len(), 1);
    delete_units(&pool).await;
    delete_municipalities(&pool).await;
}
