mod common;

// Runs syncFromBoundaries.sql (the SQL of the municipality boundaries import, importBoundaries.sh) in a
// transaction rolled back at the end, on copies of the municipality tables in a test schema: the
// script deletes the territories absent from the GPKG layers, so it never runs on the shared tables.
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test quebec_municipalities_integration_tests

use std::collections::HashMap;

use backend::db::quebec_municipalities::connection::get_schema;
use sqlx::Row;

/// Schema of the copies of the municipality tables and of the combined streets
const TARGET_SCHEMA: &str = "test_sync_boundaries";
/// Schema of the GPKG layers, as loaded by ogr2ogr in importBoundaries.sh
const STAGING_SCHEMA: &str = "test_sync_boundaries_gpkg_import";

/// Municipality after the sync: code, code_int, name, administrative_region, MRC code, area in km²
type MunicipalityRow = (
    String,
    Option<i32>,
    String,
    Option<String>,
    Option<String>,
    i64,
);

/// Square polygon of `size` degrees from the (lon, lat) corner, as EWKT
fn square(lon: f64, lat: f64, size: f64) -> String {
    format!(
        "SRID=4326;MULTIPOLYGON((({lon} {lat},{} {lat},{} {},{lon} {},{lon} {lat})))",
        lon + size,
        lon + size,
        lat + size,
        lat + size
    )
}

/// The sync script with its psql variables (`:"name"`) replaced by the quoted identifiers
fn sync_script() -> String {
    let script =
        std::fs::read_to_string("../../backend/src/db/quebecMunicipalities/syncFromBoundaries.sql")
            .expect("Failed to read syncFromBoundaries.sql");
    let variables = [
        ("schema", TARGET_SCHEMA),
        ("staging", STAGING_SCHEMA),
        ("combined_schema", TARGET_SCHEMA),
        ("combined_streets", "combined_streets"),
        ("mrcs", "mrcs"),
        ("municipalities", "municipalites"),
        ("boroughs", "arrondissements"),
        ("regions", "regions"),
        ("metropolitan_communities", "communautes_metropolitaines"),
    ];
    let script = variables.iter().fold(script, |script, (name, value)| {
        script.replace(&format!(":\"{name}\""), &format!("\"{value}\""))
    });
    assert!(!script.contains(":\""), "psql variable left in the script");
    script
}

#[tokio::test]
async fn test_sync_from_boundaries() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let mut tx = pool.begin().await.unwrap();
    let source = get_schema();

    // Copies of the municipality tables, with a few rows before the import
    let mut setup = format!(
        "CREATE SCHEMA {TARGET_SCHEMA}; CREATE SCHEMA {STAGING_SCHEMA}; \
         CREATE TABLE {TARGET_SCHEMA}.combined_streets (municipality_code integer, borough_code varchar);"
    );
    for table in [
        "mrcs",
        "municipalites",
        "arrondissements",
        "regions",
        "communautes_metropolitaines",
    ] {
        setup += &format!(
            "CREATE TABLE {TARGET_SCHEMA}.{table} (LIKE \"{source}\".{table} INCLUDING ALL);"
        );
    }
    setup += &format!(
        "INSERT INTO {TARGET_SCHEMA}.mrcs (code, name) VALUES ('AR999', 'Former MRC'), ('CM462', 'Metropolitan community from the CSV');
         INSERT INTO {TARGET_SCHEMA}.municipalites (code, code_int, name, administrative_region) VALUES
            ('37067', 37067, 'Old name', 'Region from the CSV'),
            ('99998', 99998, 'Merged without streets', NULL),
            ('99999', 99999, 'Merged with streets', NULL);
         INSERT INTO {TARGET_SCHEMA}.combined_streets VALUES (99999, NULL);
         INSERT INTO {TARGET_SCHEMA}.regions (code, name) VALUES ('99', 'Former region');"
    );

    // GPKG layers: MRC 14 in two parts, municipality 14005 in two parts, municipality 37067 with one
    // arrondissement
    let (west, east) = (square(-73.0, 46.0, 0.1), square(-72.9, 46.0, 0.1));
    let south = square(-72.0, 46.0, 0.2);
    let borough = square(-71.95, 46.05, 0.05);
    setup += &format!(
        "SET search_path = {STAGING_SCHEMA}, public;
         CREATE TABLE mrc_s (mrs_co_mrc varchar, mrs_nm_mrc varchar, mrs_nm_reg varchar, mrs_co_reg varchar, geom geometry(MultiPolygon, 4326));
         CREATE TABLE munic_s (mus_co_geo varchar, mus_nm_mun varchar, mus_co_mrc varchar, mus_nm_reg varchar, mus_co_reg varchar, mus_nm_com varchar, geom geometry(MultiPolygon, 4326));
         CREATE TABLE arron_s (ars_co_arr varchar, ars_nm_arr varchar, geom geometry(MultiPolygon, 4326));
         CREATE TABLE regio_s (res_co_reg varchar, res_nm_reg varchar, geom geometry(MultiPolygon, 4326));
         CREATE TABLE comet_s (cms_co_com varchar, cms_nm_com varchar, geom geometry(MultiPolygon, 4326));
         INSERT INTO mrc_s VALUES ('14', 'Lac-Saint-Pierre', 'Mauricie', '04', '{west}'), ('14', 'Lac-Saint-Pierre', 'Mauricie', '04', '{east}'),
            ('372', 'Les Moulins', 'Lanaudière', '14', '{south}');
         INSERT INTO munic_s VALUES ('14005', 'Saint-Test', '14', 'Mauricie', '04', NULL, '{west}'), ('14005', 'Saint-Test', '14', 'Mauricie', '04', NULL, '{east}'),
            ('37067', 'New name', '372', 'Lanaudière', '14', 'Montréal', '{south}');
         INSERT INTO arron_s VALUES ('REA05', 'Arrondissement Test', '{borough}');
         INSERT INTO regio_s VALUES ('04', 'Mauricie', '{west}'), ('04', 'Mauricie', '{east}');
         INSERT INTO comet_s VALUES ('462', 'Montréal', '{south}');
         RESET search_path;"
    );
    sqlx::raw_sql(&setup).execute(&mut *tx).await.unwrap();
    sqlx::raw_sql(&sync_script())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql("RESET search_path")
        .execute(&mut *tx)
        .await
        .unwrap();

    let mrcs: HashMap<String, (Option<i32>, String, Option<String>)> = sqlx::query(&format!(
        "SELECT code, geographic_code, name, region FROM {TARGET_SCHEMA}.mrcs"
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap()
    .iter()
    .map(|row| (row.get(0), (row.get(1), row.get(2), row.get(3))))
    .collect();
    let municipalities: Vec<MunicipalityRow> =
        sqlx::query_as(&format!(
            "SELECT m.code, m.code_int, m.name, m.administrative_region, r.code, \
             COALESCE(round(ST_Area(m.geog) / 1e6), 0)::bigint \
             FROM {TARGET_SCHEMA}.municipalites m LEFT JOIN {TARGET_SCHEMA}.mrcs r ON r.id = m.mrc_id ORDER BY m.code"
        ))
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    let boroughs: Vec<(String, Option<String>, bool)> = sqlx::query_as(&format!(
        "SELECT b.code, b.municipality_code, b.municipality_id = m.id \
         FROM {TARGET_SCHEMA}.arrondissements b JOIN {TARGET_SCHEMA}.municipalites m ON m.code = b.municipality_code"
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    let regions: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT code, name FROM {TARGET_SCHEMA}.regions ORDER BY code"
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    let communities: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT code, name FROM {TARGET_SCHEMA}.communautes_metropolitaines"
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    tx.rollback().await.unwrap();
    pool.close().await;

    // MRCs: code of the Répertoire des municipalités, region with its code; the former AR MRC is
    // deleted, the other CSV rows are kept
    assert_eq!(
        mrcs["AR140"],
        (
            Some(14),
            "Lac-Saint-Pierre".to_string(),
            Some("Mauricie (04)".to_string())
        )
    );
    assert_eq!(mrcs["AR372"].0, Some(372));
    assert!(!mrcs.contains_key("AR999"));
    assert!(mrcs.contains_key("CM462"));
    assert_eq!(mrcs.len(), 3);

    // Municipalities: the parts are merged (two squares of 0.1° ≈ 2 × 86 km² at 46° N), a new
    // municipality gets its region, an existing one keeps its region from the CSV, and a
    // municipality absent from the GPKG is kept only when combined streets reference it
    let codes: Vec<&str> = municipalities.iter().map(|m| m.0.as_str()).collect();
    assert_eq!(codes, vec!["14005", "37067", "99999"]);
    let (_, code_int, name, region, mrc, area_km2) = &municipalities[0];
    assert_eq!((*code_int, name.as_str()), (Some(14005), "Saint-Test"));
    assert_eq!(region.as_deref(), Some("Mauricie (04)"));
    assert_eq!(mrc.as_deref(), Some("AR140"));
    assert!((160..180).contains(area_km2), "area {area_km2} km²");
    let (_, _, name, region, mrc, _) = &municipalities[1];
    assert_eq!(name, "New name");
    assert_eq!(region.as_deref(), Some("Region from the CSV"));
    assert_eq!(mrc.as_deref(), Some("AR372"));

    // The arrondissement belongs to the municipality containing it
    assert_eq!(
        boroughs,
        vec![("REA05".to_string(), Some("37067".to_string()), true)]
    );

    assert_eq!(regions, vec![("04".to_string(), "Mauricie".to_string())]);
    assert_eq!(
        communities,
        vec![("462".to_string(), "Montréal".to_string())]
    );
}
