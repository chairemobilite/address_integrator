mod common;

// Replacement of the OSM data of a municipality, all of it or within bounds. Each test has its own
// municipality, deleted with its OSM data before and after. Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test osm_replace_integration_tests

use backend::db::openstreetmap::addresses_replace::store_addresses;
use backend::db::openstreetmap::buildings_import::{store_buildings, OsmBuilding};
use backend::db::openstreetmap::connection::{
    get_full_address_interpolations_table, get_full_addresses_table, get_full_buildings_table,
    get_full_streets_table,
};
use backend::db::openstreetmap::interpolations_import::{store_interpolations, OsmInterpolation};
use backend::db::openstreetmap::queries::get_osm_interpolations_in_bounds_geojson;
use backend::db::openstreetmap::streets_import::replace_osm_streets_in_bounds;
use backend::db::quebec_municipalities::connection::get_full_municipalities_table;
use serde_json::{json, Value};
use sqlx::{Pool, Postgres};

/// Municipality of the addresses test
const ADDRESSES_MUNICIPALITY: i32 = 98754;
/// Boundary of the test municipalities: a square of 0.1 degree
const BOUNDARY: &str =
    "MULTIPOLYGON(((-73.6 45.5, -73.5 45.5, -73.5 45.6, -73.6 45.6, -73.6 45.5)))";
/// West half of the municipality
const WEST_HALF: [f64; 4] = [-73.6, 45.5, -73.55, 45.6];
/// Points in the west half, in the east half and outside the municipality
const WEST: (f64, f64) = (-73.58, 45.55);
const EAST: (f64, f64) = (-73.52, 45.55);
const OUTSIDE: (f64, f64) = (-73.4, 45.55);
/// Municipality of the buildings test
const BUILDINGS_MUNICIPALITY: i32 = 98755;
/// OSM ids of the addresses test
const OSM_IDS: [&str; 3] = ["node/990000000001", "node/990000000002", "way/990000000003"];

/// Delete the test municipality, then insert it again unless `insert` is false
async fn reset_municipality(pool: &Pool<Postgres>, code: i32, insert: bool) {
    let table = get_full_municipalities_table();
    sqlx::query(&format!("DELETE FROM {table} WHERE code_int = $1"))
        .bind(code)
        .execute(pool)
        .await
        .unwrap();
    if insert {
        sqlx::query(&format!(
            "INSERT INTO {table} (code, code_int, name, geog) VALUES ($1, $2, 'Test', ST_GeogFromText($3))"
        ))
        .bind(code.to_string())
        .bind(code)
        .bind(BOUNDARY)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Delete the test addresses
async fn delete_addresses(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1 OR osm_id = ANY($2)",
        get_full_addresses_table()
    ))
    .bind(ADDRESSES_MUNICIPALITY)
    .bind(OSM_IDS)
    .execute(pool)
    .await
    .unwrap();
}

/// Overpass `out center` element with a housenumber at a point
fn element(osm_id: &str, housenumber: &str, (lon, lat): (f64, f64)) -> Value {
    let (element_type, id) = osm_id.split_once('/').unwrap();
    let id: i64 = id.parse().unwrap();
    let tags = json!({"addr:housenumber": housenumber, "addr:street": "Rue A"});
    if element_type == "node" {
        json!({"type": "node", "id": id, "lat": lat, "lon": lon, "tags": tags})
    } else {
        json!({"type": element_type, "id": id, "center": {"lat": lat, "lon": lon}, "tags": tags})
    }
}

/// Stored `(osm_id, housenumber)` of the test municipality
async fn stored(pool: &Pool<Postgres>) -> Vec<(String, String)> {
    sqlx::query_as(&format!(
        "SELECT osm_id, housenumber FROM {} WHERE municipality_code = $1 ORDER BY osm_id",
        get_full_addresses_table()
    ))
    .bind(ADDRESSES_MUNICIPALITY)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn test_store_addresses() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_addresses(&pool).await;
    reset_municipality(&pool, ADDRESSES_MUNICIPALITY, true).await;

    let row = |osm_id: &str, housenumber: &str| (osm_id.to_string(), housenumber.to_string());
    // (elements, bounds, records stored, expected addresses of the municipality), in sequence
    let cases = [
        // The whole municipality: the address outside the boundary is skipped
        (
            vec![
                element(OSM_IDS[0], "1", WEST),
                element(OSM_IDS[1], "2", EAST),
                element(OSM_IDS[2], "3", OUTSIDE),
            ],
            None,
            2,
            vec![row(OSM_IDS[0], "1"), row(OSM_IDS[1], "2")],
        ),
        // The west half: the address of the east half is kept, the moved way is added
        (
            vec![
                element(OSM_IDS[0], "10", WEST),
                element(OSM_IDS[2], "30", WEST),
            ],
            Some(WEST_HALF),
            2,
            vec![
                row(OSM_IDS[0], "10"),
                row(OSM_IDS[1], "2"),
                row(OSM_IDS[2], "30"),
            ],
        ),
        // The west half without addresses: those of the west half are deleted
        (Vec::new(), Some(WEST_HALF), 0, vec![row(OSM_IDS[1], "2")]),
        // The whole municipality without addresses
        (Vec::new(), None, 0, Vec::new()),
    ];
    for (index, (elements, bounds, count, expected)) in cases.into_iter().enumerate() {
        let mut transaction = pool.begin().await.unwrap();
        let stored_count = store_addresses(
            &mut transaction,
            ADDRESSES_MUNICIPALITY,
            &json!({ "elements": elements }),
            bounds,
        )
        .await
        .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(stored_count, count, "count of case {index}");
        assert_eq!(stored(&pool).await, expected, "case {index}");
    }

    delete_addresses(&pool).await;
    reset_municipality(&pool, ADDRESSES_MUNICIPALITY, false).await;
}

/// Square building of 0.002 degree centered on a point, with its number of entrances
fn building(element_id: i64, (lon, lat): (f64, f64), entrance_count: i32) -> OsmBuilding {
    let (west, south, east, north) = (lon - 0.001, lat - 0.001, lon + 0.001, lat + 0.001);
    OsmBuilding {
        element_id,
        building: "house".to_string(),
        entrance_count,
        wkt: format!(
            "POLYGON(({west} {south}, {east} {south}, {east} {north}, {west} {north}, {west} {south}))"
        ),
        center: (lon, lat),
    }
}

/// Building crossing the west half of the municipality from west to east, without a node in it
fn wide_building(element_id: i64) -> OsmBuilding {
    OsmBuilding {
        element_id,
        building: "industrial".to_string(),
        entrance_count: 0,
        wkt: "POLYGON((-73.61 45.54, -73.54 45.54, -73.54 45.56, -73.61 45.56, -73.61 45.54))"
            .to_string(),
        center: WEST,
    }
}

/// Stored `(osm_id, entrance_count)` of the buildings test municipality
async fn stored_buildings(pool: &Pool<Postgres>) -> Vec<(String, i32)> {
    sqlx::query_as(&format!(
        "SELECT osm_id, entrance_count FROM {} WHERE municipality_code = $1 ORDER BY osm_id",
        get_full_buildings_table()
    ))
    .bind(BUILDINGS_MUNICIPALITY)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Delete the test buildings
async fn delete_buildings(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1 OR element_id IN (990000000011, 990000000012, 990000000013, 990000000014)",
        get_full_buildings_table()
    ))
    .bind(BUILDINGS_MUNICIPALITY)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_store_buildings() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_buildings(&pool).await;
    reset_municipality(&pool, BUILDINGS_MUNICIPALITY, true).await;

    let (first, second, third, wide) = (990000000011, 990000000012, 990000000013, 990000000014);
    let row = |id: i64, entrances: i32| (format!("way/{id}"), entrances);
    // (buildings, bounds, buildings stored, expected buildings of the municipality), in sequence
    let cases = [
        // The whole municipality: the building outside the boundary is skipped
        (
            vec![
                building(first, WEST, 0),
                building(second, EAST, 1),
                building(third, OUTSIDE, 0),
                wide_building(wide),
            ],
            None,
            3,
            vec![row(first, 0), row(second, 1), row(wide, 0)],
        ),
        // The west half: the building of the east half and the one without a node in the west half, which
        // the OSM API does not return, are kept
        (
            vec![building(first, WEST, 2)],
            Some(WEST_HALF),
            1,
            vec![row(first, 2), row(second, 1), row(wide, 0)],
        ),
        // The west half without buildings: the one of the west half is deleted
        (
            Vec::new(),
            Some(WEST_HALF),
            0,
            vec![row(second, 1), row(wide, 0)],
        ),
        // The whole municipality without buildings
        (Vec::new(), None, 0, Vec::new()),
    ];
    for (index, (buildings, bounds, count, expected)) in cases.into_iter().enumerate() {
        let mut transaction = pool.begin().await.unwrap();
        let stored_count =
            store_buildings(&mut transaction, BUILDINGS_MUNICIPALITY, &buildings, bounds)
                .await
                .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(stored_count, count, "count of case {index}");
        assert_eq!(stored_buildings(&pool).await, expected, "case {index}");
    }

    delete_buildings(&pool).await;
    reset_municipality(&pool, BUILDINGS_MUNICIPALITY, false).await;
}

/// Municipality of the address interpolation lines test
const INTERPOLATIONS_MUNICIPALITY: i32 = 98760;

/// Address interpolation line of 0.002 degree around a point, from west to east
fn interpolation(element_id: i64, (lon, lat): (f64, f64), interpolation: &str) -> OsmInterpolation {
    let (west, east) = (lon - 0.001, lon + 0.001);
    OsmInterpolation {
        element_id,
        interpolation: interpolation.to_string(),
        node_ids: vec![element_id * 10, element_id * 10 + 1],
        housenumbers: vec![Some("1".to_string()), None],
        street: Some("Rue A".to_string()),
        wkt: format!("LINESTRING({west} {lat}, {east} {lat})"),
        center: (lon, lat),
    }
}

#[tokio::test]
async fn test_store_interpolations() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let table = get_full_address_interpolations_table();
    let (first, second, third, wide) = (990000000021, 990000000022, 990000000023, 990000000024);
    let delete = async || {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE municipality_code = $1 OR element_id = ANY($2)"
        ))
        .bind(INTERPOLATIONS_MUNICIPALITY)
        .bind([first, second, third, wide])
        .execute(&pool)
        .await
        .unwrap();
    };
    delete().await;
    reset_municipality(&pool, INTERPOLATIONS_MUNICIPALITY, true).await;

    // A line centered in the west half, with both of its nodes outside it
    let wide_line = OsmInterpolation {
        wkt: "LINESTRING(-73.61 45.55, -73.54 45.55)".to_string(),
        ..interpolation(wide, WEST, "all")
    };
    let row = |id: i64, interpolation: &str, node_ids: [i64; 2]| {
        (
            format!("way/{id}"),
            interpolation.to_string(),
            node_ids.to_vec(),
        )
    };
    let wide_row = row(wide, "all", [wide * 10, wide * 10 + 1]);
    let second_row = row(second, "even", [second * 10, second * 10 + 1]);
    // (lines, bounds, lines stored, expected lines of the municipality), in sequence
    let cases = [
        // The whole municipality: the line outside the boundary is skipped
        (
            vec![
                interpolation(first, WEST, "odd"),
                interpolation(second, EAST, "even"),
                interpolation(third, OUTSIDE, "odd"),
                wide_line,
            ],
            None,
            3,
            vec![
                row(first, "odd", [first * 10, first * 10 + 1]),
                second_row.clone(),
                wide_row.clone(),
            ],
        ),
        // The west half: the line of the east half and the one without a node in the west half, which the OSM
        // API does not return, are kept
        (
            vec![OsmInterpolation {
                node_ids: vec![1, 2],
                ..interpolation(first, WEST, "all")
            }],
            Some(WEST_HALF),
            1,
            vec![
                row(first, "all", [1, 2]),
                second_row.clone(),
                wide_row.clone(),
            ],
        ),
        // The west half without lines: the one of the west half is deleted
        (Vec::new(), Some(WEST_HALF), 0, vec![second_row, wide_row]),
        // The whole municipality without lines
        (Vec::new(), None, 0, Vec::new()),
    ];
    for (index, (lines, bounds, count, expected)) in cases.into_iter().enumerate() {
        let mut transaction = pool.begin().await.unwrap();
        let stored_count = store_interpolations(
            &mut transaction,
            INTERPOLATIONS_MUNICIPALITY,
            &lines,
            bounds,
        )
        .await
        .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(stored_count, count, "count of case {index}");
        let stored: Vec<(String, String, Vec<i64>)> = sqlx::query_as(&format!(
            "SELECT osm_id, interpolation, node_ids FROM {table} WHERE municipality_code = $1 ORDER BY osm_id"
        ))
        .bind(INTERPOLATIONS_MUNICIPALITY)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(stored, expected, "case {index}");
    }

    // On the map: the lines crossing the bounds
    let mut transaction = pool.begin().await.unwrap();
    store_interpolations(
        &mut transaction,
        INTERPOLATIONS_MUNICIPALITY,
        &[
            interpolation(first, WEST, "odd"),
            interpolation(second, EAST, "even"),
        ],
        None,
    )
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    let on_map = get_osm_interpolations_in_bounds_geojson(WEST_HALF)
        .await
        .unwrap();
    let lines: Vec<(&Value, &Value, &Value)> = on_map["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            (
                &line["properties"]["osm_id"],
                &line["properties"]["interpolation"],
                &line["geometry"]["type"],
            )
        })
        .collect();
    assert_eq!(
        lines,
        [(
            &json!(format!("way/{first}")),
            &json!("odd"),
            &json!("LineString")
        )]
    );

    delete().await;
    reset_municipality(&pool, INTERPOLATIONS_MUNICIPALITY, false).await;
}

/// Municipality of the test of the addresses on an address interpolation line
const LINE_NODES_MUNICIPALITY: i32 = 98790;

#[tokio::test]
async fn test_store_addresses_without_the_nodes_of_interpolation_lines() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let (line, on_line, apart) = (990000000031, 990000000032, 990000000033);
    let delete = async || {
        for (table, ids) in [
            (get_full_address_interpolations_table(), vec![line]),
            // The building has the id of the node of the line
            (get_full_addresses_table(), vec![on_line, apart]),
        ] {
            sqlx::query(&format!(
                "DELETE FROM {table} WHERE municipality_code = $1 OR element_id = ANY($2)"
            ))
            .bind(LINE_NODES_MUNICIPALITY)
            .bind(ids)
            .execute(&pool)
            .await
            .unwrap();
        }
    };
    delete().await;
    reset_municipality(&pool, LINE_NODES_MUNICIPALITY, true).await;

    let mut transaction = pool.begin().await.unwrap();
    store_interpolations(
        &mut transaction,
        LINE_NODES_MUNICIPALITY,
        &[OsmInterpolation {
            node_ids: vec![on_line, 990000000034],
            ..interpolation(line, WEST, "odd")
        }],
        None,
    )
    .await
    .unwrap();
    let stored_count = store_addresses(
        &mut transaction,
        LINE_NODES_MUNICIPALITY,
        &json!({ "elements": [
            element(&format!("node/{on_line}"), "1", WEST),
            element(&format!("node/{apart}"), "3", WEST),
            // A building with the id of the node of the line
            element(&format!("way/{on_line}"), "5", WEST),
        ] }),
        None,
    )
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(stored_count, 2);
    let stored: Vec<String> = sqlx::query_scalar(&format!(
        "SELECT osm_id FROM {} WHERE municipality_code = $1 ORDER BY osm_id",
        get_full_addresses_table()
    ))
    .bind(LINE_NODES_MUNICIPALITY)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        stored,
        vec![format!("node/{apart}"), format!("way/{on_line}")]
    );

    delete().await;
    reset_municipality(&pool, LINE_NODES_MUNICIPALITY, false).await;
}

/// Municipality of the test of the address of a building without a node in the bounds
const BUILDING_ADDRESS_MUNICIPALITY: i32 = 98785;

#[tokio::test]
async fn test_store_addresses_of_a_building_without_node_in_the_bounds() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let wide = 990000000015;
    let osm_id = format!("way/{wide}");
    let delete = async || {
        for table in [get_full_addresses_table(), get_full_buildings_table()] {
            sqlx::query(&format!(
                "DELETE FROM {table} WHERE municipality_code = $1 OR osm_id = $2"
            ))
            .bind(BUILDING_ADDRESS_MUNICIPALITY)
            .bind(&osm_id)
            .execute(&pool)
            .await
            .unwrap();
        }
    };
    delete().await;
    reset_municipality(&pool, BUILDING_ADDRESS_MUNICIPALITY, true).await;

    // (elements, bounds), in sequence: the whole municipality, then the west half, where the OSM API does not
    // return the building, none of its nodes being in it
    let downloads = [
        (vec![element(&osm_id, "5", WEST)], None),
        (Vec::new(), Some(WEST_HALF)),
    ];
    let mut transaction = pool.begin().await.unwrap();
    store_buildings(
        &mut transaction,
        BUILDING_ADDRESS_MUNICIPALITY,
        &[wide_building(wide)],
        None,
    )
    .await
    .unwrap();
    for (elements, bounds) in downloads {
        store_addresses(
            &mut transaction,
            BUILDING_ADDRESS_MUNICIPALITY,
            &json!({ "elements": elements }),
            bounds,
        )
        .await
        .unwrap();
    }
    transaction.commit().await.unwrap();
    let stored: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT osm_id, housenumber FROM {} WHERE municipality_code = $1",
        get_full_addresses_table()
    ))
    .bind(BUILDING_ADDRESS_MUNICIPALITY)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(stored, vec![(osm_id.clone(), "5".to_string())]);

    delete().await;
    reset_municipality(&pool, BUILDING_ADDRESS_MUNICIPALITY, false).await;
}

/// Municipality of the streets test
const STREETS_MUNICIPALITY: i32 = 98777;
/// Bounds of the download of the streets test: a strip of the municipality, from west to east
const STRIP: [f64; 4] = [-73.58, 45.54, -73.57, 45.56];
/// Longitudes west of the strip, in it and east of it
const WEST_OF_STRIP: f64 = -73.59;
const IN_STRIP: f64 = -73.575;
const EAST_OF_STRIP: f64 = -73.56;

/// Overpass `out geom` street way, from west to east at the latitude of the strip
fn street(id: i64, name: &str, longitudes: [f64; 2]) -> Value {
    json!({
        "type": "way",
        "id": id,
        "tags": { "highway": "residential", "name": name },
        "geometry": longitudes.map(|lon| json!({ "lat": 45.55, "lon": lon })),
    })
}

/// (OSM id, name) of the stored streets of the streets test, by OSM id
async fn stored_streets(pool: &Pool<Postgres>) -> Vec<(String, String)> {
    sqlx::query_as(&format!(
        "SELECT osm_id, name FROM {} WHERE municipality_code = $1 ORDER BY osm_id",
        get_full_streets_table()
    ))
    .bind(STREETS_MUNICIPALITY)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Delete the streets of the streets test
async fn delete_streets(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE municipality_code = $1",
        get_full_streets_table()
    ))
    .bind(STREETS_MUNICIPALITY)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_replace_osm_streets_in_bounds() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    delete_streets(&pool).await;
    reset_municipality(&pool, STREETS_MUNICIPALITY, true).await;

    let (crossing, ending, renamed, east) =
        (990000000021, 990000000022, 990000000023, 990000000024);
    let row = |id: i64, name: &str| (format!("way/{id}"), name.to_string());
    let replace = |streets: Vec<Value>, bounds: [f64; 4]| {
        let pool = pool.clone();
        async move {
            let mut transaction = pool.begin().await.unwrap();
            let count = replace_osm_streets_in_bounds(
                &mut transaction,
                STREETS_MUNICIPALITY,
                bounds,
                &json!({ "elements": streets }).to_string(),
            )
            .await
            .unwrap();
            transaction.commit().await.unwrap();
            count
        }
    };
    // The whole municipality: a street crossing the strip without node in it, two with a node in it, and one
    // east of it
    let stored = replace(
        vec![
            street(crossing, "Rue A", [WEST_OF_STRIP, EAST_OF_STRIP]),
            street(ending, "Rue B", [IN_STRIP, EAST_OF_STRIP]),
            street(renamed, "Rue C", [WEST_OF_STRIP, IN_STRIP]),
            street(east, "Rue D", [EAST_OF_STRIP, -73.55]),
        ],
        [-73.6, 45.5, -73.5, 45.6],
    )
    .await;
    assert_eq!(stored, 4, "streets of the municipality");

    // The strip, as the OSM API returns it: only the ways with a node in it, here one, renamed. The street
    // crossing the strip between its nodes is kept, the one with a node in the strip not downloaded is deleted.
    let stored = replace(
        vec![street(renamed, "Rue E", [WEST_OF_STRIP, IN_STRIP])],
        STRIP,
    )
    .await;
    assert_eq!(stored, 1, "streets of the strip");
    assert_eq!(
        stored_streets(&pool).await,
        vec![
            row(crossing, "Rue A"),
            row(renamed, "Rue E"),
            row(east, "Rue D")
        ]
    );

    delete_streets(&pool).await;
    reset_municipality(&pool, STREETS_MUNICIPALITY, false).await;
}
