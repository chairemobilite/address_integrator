mod common;

use backend::cli::import_rqa::{build_copy_sql, import_rqa, inspect_gpkg, ImportRqaOptions};
use backend::db::rqa::connection::{get_addresses_table, get_schema};
use sqlx::Row;
use std::fs;
use std::process::Command;

fn ogr2ogr_available() -> bool {
    Command::new("ogr2ogr")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Write a one-address RQA GPKG in a temporary folder of its own: the tests run in parallel, and
/// ogr2ogr fails when two of them write the same file.
/// Its dates and numbers all have a value: GDAL would make a text column from null values only, unlike the
/// published file.
fn write_tiny_gpkg(test_name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rqa_test_{}_{test_name}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp dir");
    let geojson_path = dir.join("RQA.geojson");
    let gpkg_path = dir.join("RQA.gpkg");

    let geojson = r#"{
      "type": "FeatureCollection",
      "features": [
        {
          "type": "Feature",
          "properties": {
            "identifiant_unique_adresse": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "date_diffusion_version": "2026-09-01T00:00:00",
            "date_creation": "2024-01-24T14:19:25",
            "date_modification": "2025-10-02T17:31:41",
            "date_fin": "2026-08-15T09:30:00",
            "numero_municipal": 472,
            "numero_municipal_suffixe": null,
            "numero_unite": null,
            "type_unite": null,
            "code_postal": "G0R3E0",
            "seqodo": 15880,
            "generique_odonyme": "Chemin",
            "particule_odonyme": "de la",
            "specifique_odonyme": "Grande-Grillade",
            "point_cardinal_odonyme": null,
            "odonyme_recompose_normal": "Chemin de la Grande-Grillade",
            "odonyme_recompose_court": "ch. de la Grande-Grillade",
            "odonyme_recompose_long": "chemin de la Grande-Grillade",
            "odonyme_recompose_tri": "Grande-Grillade, Chemin de la",
            "odonyme_specifique_tri": "GRANDEGRILLADE",
            "discriminant_odonyme": null,
            "odonyme_officiel_ctop": "O",
            "renvoi_seqodo": 15881,
            "renvoi_specifique_odonyme": null,
            "adresse_formatee": "472 Chemin de la Grande-Grillade, Saint-Henri G0R3E0",
            "qualite_positionnement_geometrique": "Bâtiment",
            "etat": "Certifiée",
            "code_utilisation": "8199",
            "categorie": "AGRI",
            "nombre_unite": 1,
            "numero_lot": "2359285",
            "matricule_unite_evaluation": "667056662000000000",
            "nosqnocivq": 6018944,
            "caracteristique_adresse": "",
            "code_region_administrative": "12",
            "nom_region_administrative": "Chaudière-Appalaches",
            "code_mrc": "19",
            "nom_mrc": "Bellechasse",
            "code_municipalite": "19068",
            "nom_municipalite": "Saint-Henri",
            "nom_municipalite_complet": "Municipalité de Saint-Henri",
            "code_arrondissement": null,
            "nom_arrondissement": null,
            "code_communaute_metropolitaine": null,
            "nom_communaute_metropolitaine": null,
            "identifiant_reseau_routier": "3514455d17324abaa1e79c52358adc0d",
            "cote_route": "G",
            "longitude": -71.0040796184552,
            "latitude": 46.6795448067156
          },
          "geometry": { "type": "Point", "coordinates": [-71.0040796184552, 46.6795448067156] }
        }
      ]
    }"#;
    fs::write(&geojson_path, geojson).expect("write geojson");

    let status = Command::new("ogr2ogr")
        .args(["-f", "GPKG"])
        .arg(&gpkg_path)
        .arg(&geojson_path)
        .args(["-nln", "RQA"])
        .status()
        .expect("run ogr2ogr");
    assert!(status.success(), "ogr2ogr should create the test GPKG");
    gpkg_path
}

#[tokio::test]
async fn test_inspect_tiny_gpkg() {
    if !ogr2ogr_available() {
        println!("Skipping: ogr2ogr is not installed");
        return;
    }
    let gpkg = write_tiny_gpkg("inspect");
    let info = inspect_gpkg(&gpkg, "RQA").expect("inspect");
    assert_eq!(info.name, "RQA");
    assert_eq!(info.feature_count, Some(1));
}

#[tokio::test]
async fn test_import_tiny_gpkg() {
    skip_if_no_integration_tests!();
    if !ogr2ogr_available() {
        println!("Skipping: ogr2ogr is not installed");
        return;
    }

    let gpkg = write_tiny_gpkg("import");
    import_rqa(ImportRqaOptions {
        file: gpkg.to_string_lossy().into_owned(),
        layer: "RQA".to_string(),
        dry_run: false,
        truncate: true,
        skip_db: false,
        yes: true,
    })
    .await
    .expect("import should succeed");

    let pool = common::create_test_pool().await;
    let schema = get_schema();
    let table = get_addresses_table();
    let row = sqlx::query(&format!(
        r#"SELECT identifiant_unique_adresse, municipality_code, odonyme_recompose_normal, renvoi_seqodo,
                  (date_fin AT TIME ZONE 'America/Toronto')::text AS date_fin,
                  ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat
           FROM "{}"."{}"
           WHERE identifiant_unique_adresse = $1"#,
        schema, table
    ))
    .bind("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    .fetch_one(&pool)
    .await
    .expect("imported row");

    assert_eq!(row.get::<i32, _>("municipality_code"), 19068);
    assert_eq!(
        row.get::<String, _>("odonyme_recompose_normal"),
        "Chemin de la Grande-Grillade"
    );
    assert_eq!(row.get::<String, _>("date_fin"), "2026-08-15 09:30:00");
    assert_eq!(row.get::<i32, _>("renvoi_seqodo"), 15881);
    let lon: f64 = row.get("lon");
    let lat: f64 = row.get("lat");
    assert!((lon + 71.0040796184552).abs() < 0.0001);
    assert!((lat - 46.6795448067156).abs() < 0.0001);

    pool.close().await;
}

/// The copy of the ogr2ogr staging table converts the unknown assessment unit to NULL (runs without
/// ogr2ogr, on a copy of the addresses table in a rolled-back transaction)
#[tokio::test]
async fn test_copy_unknown_assessment_unit_as_null() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let mut tx = pool.begin().await.unwrap();
    let schema = "test_rqa_copy";
    sqlx::raw_sql(&format!(
        "CREATE SCHEMA {schema};
         CREATE TABLE {schema}.addresses (LIKE \"{}\".\"{}\" INCLUDING ALL);
         CREATE TABLE {schema}.staging AS SELECT * FROM {schema}.addresses WITH NO DATA;
         ALTER TABLE {schema}.staging DROP COLUMN id, DROP COLUMN municipality_code, DROP COLUMN geog,
             ADD COLUMN wkb_geometry geometry(Point, 4326);
         INSERT INTO {schema}.staging (identifiant_unique_adresse, matricule_unite_evaluation, code_municipalite, wkb_geometry) VALUES
             ('known', '667056662000000000', '19068', 'SRID=4326;POINT(-71 46.7)'),
             ('unknown', 'Inconnu', '66023', 'SRID=4326;POINT(-73.6 45.5)');",
        get_schema(),
        get_addresses_table()
    ))
    .execute(&mut *tx)
    .await
    .unwrap();

    sqlx::raw_sql(&build_copy_sql(schema, "addresses", "staging", true))
        .execute(&mut *tx)
        .await
        .unwrap();
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT identifiant_unique_adresse, matricule_unite_evaluation FROM {schema}.addresses ORDER BY 1"
    ))
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    tx.rollback().await.unwrap();
    pool.close().await;

    assert_eq!(
        rows,
        vec![
            ("known".to_string(), Some("667056662000000000".to_string())),
            ("unknown".to_string(), None),
        ]
    );
}
