use crate::utils::interactive::confirm;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Deserialize;
use sqlx::{Pool, Postgres};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use tempfile::TempDir;

use crate::db::get_shared_pool;
use crate::db::rqa::connection::{get_addresses_table, get_full_street_names_view, get_schema};
use shared::config;

/// Official RQA GPKG attribute columns, in destination-table order.
const RQA_SOURCE_COLUMNS: &[&str] = &[
    "identifiant_unique_adresse",
    "date_diffusion_version",
    "date_creation",
    "date_modification",
    "date_fin",
    "numero_municipal",
    "numero_municipal_suffixe",
    "numero_unite",
    "type_unite",
    "code_postal",
    "seqodo",
    "generique_odonyme",
    "particule_odonyme",
    "specifique_odonyme",
    "point_cardinal_odonyme",
    "odonyme_recompose_normal",
    "odonyme_recompose_court",
    "odonyme_recompose_long",
    "odonyme_recompose_tri",
    "odonyme_specifique_tri",
    "discriminant_odonyme",
    "odonyme_officiel_ctop",
    "renvoi_seqodo",
    "renvoi_specifique_odonyme",
    "adresse_formatee",
    "qualite_positionnement_geometrique",
    "etat",
    "code_utilisation",
    "categorie",
    "nombre_unite",
    "numero_lot",
    "matricule_unite_evaluation",
    "nosqnocivq",
    "caracteristique_adresse",
    "code_region_administrative",
    "nom_region_administrative",
    "code_mrc",
    "nom_mrc",
    "code_municipalite",
    "nom_municipalite",
    "nom_municipalite_complet",
    "code_arrondissement",
    "nom_arrondissement",
    "code_communaute_metropolitaine",
    "nom_communaute_metropolitaine",
    "identifiant_reseau_routier",
    "cote_route",
    "longitude",
    "latitude",
];

/// `matricule_unite_evaluation` of the RQA addresses whose assessment unit is unknown, imported as NULL
const UNKNOWN_ASSESSMENT_UNIT: &str = "Inconnu";

const DEFAULT_LAYER: &str = "RQA";
const STAGING_SUFFIX: &str = "_ogr_import";

pub struct ImportRqaOptions {
    pub file: String,
    pub layer: String,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
    pub yes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpkgLayerInfo {
    pub name: String,
    pub feature_count: Option<i64>,
}

#[derive(Deserialize)]
struct OgrInfoRoot {
    layers: Vec<OgrInfoLayer>,
}

#[derive(Deserialize)]
struct OgrInfoLayer {
    name: String,
    #[serde(rename = "featureCount")]
    feature_count: Option<i64>,
}

/// Import an RQA GPKG (or a zip containing one) into PostGIS via ogr2ogr.
pub async fn import_rqa(options: ImportRqaOptions) -> Result<()> {
    let schema = get_schema().to_string();
    let table_name = get_addresses_table().to_string();
    let layer = if options.layer.is_empty() {
        DEFAULT_LAYER.to_string()
    } else {
        options.layer.clone()
    };

    println!("Using table: {}.{}", schema, table_name);

    let input_path = Path::new(&options.file);
    if !input_path.exists() {
        let err = format!("File not found: {}", options.file);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    let (gpkg_path, _temp_dir) = resolve_gpkg_path(input_path)?;
    let layer_info = inspect_gpkg(&gpkg_path, &layer)?;
    println!(
        "GPKG layer `{}`: {} features",
        layer_info.name,
        layer_info
            .feature_count
            .map(|n| n.to_string())
            .unwrap_or_else(|| "unknown".to_string())
    );

    if options.skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
        return Ok(());
    }

    println!("Establishing database connection...");
    let pool = get_shared_pool(None).await;
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .context("Database connection test failed")?;
    println!("Database connection test successful");

    ensure_table_exists(&pool, &schema, &table_name).await?;

    if options.dry_run {
        println!("{}", "DRY RUN: no data written".yellow());
        return Ok(());
    }

    if options.truncate {
        confirm_truncate(&schema, &table_name, options.yes)?;
        // CASCADE: combined_addresses.rqa_id (and any later FKs) reference this table
        let truncate_sql = format!("TRUNCATE TABLE \"{}\".\"{}\" CASCADE", schema, table_name);
        sqlx::query(&truncate_sql)
            .execute(&pool)
            .await
            .with_context(|| {
                format!("Failed to truncate {schema}.{table_name} (TRUNCATE ... CASCADE)")
            })?;
        println!("Truncated {}.{}", schema, table_name);
    }

    let staging_table = staging_table_name(&table_name);
    run_ogr2ogr(&gpkg_path, &layer, &schema, &staging_table)?;
    copy_staging_into_addresses(
        &pool,
        &schema,
        &table_name,
        &staging_table,
        options.truncate,
    )
    .await?;
    drop_staging_table(&pool, &schema, &staging_table).await?;

    let view = get_full_street_names_view();
    println!("Refreshing {}...", view);
    let refresh_sql = format!("REFRESH MATERIALIZED VIEW {}", view);
    sqlx::query(&refresh_sql)
        .execute(&pool)
        .await
        .context("Failed to refresh RQA street names view")?;

    let count: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM \"{}\".\"{}\"",
        schema, table_name
    ))
    .fetch_one(&pool)
    .await
    .context("Failed to count imported addresses")?;
    println!("{}", format!("Imported {} RQA addresses", count).green());

    Ok(())
}

/// Accept a `.gpkg` or a `.zip` that contains one `.gpkg`.
pub fn resolve_gpkg_path(input: &Path) -> Result<(PathBuf, Option<TempDir>)> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "gpkg" {
        return Ok((input.to_path_buf(), None));
    }

    if ext != "zip" {
        return Err(anyhow::anyhow!(
            "Expected a .gpkg or .zip file, got {}",
            input.display()
        ));
    }

    let temp_dir = TempDir::new().context("Failed to create temp dir for zip extraction")?;
    let status = Command::new("unzip")
        .arg("-o")
        .arg(input)
        .arg("-d")
        .arg(temp_dir.path())
        .status()
        .context("Failed to run unzip (is it installed?)")?;
    if !status.success() {
        return Err(anyhow::anyhow!("unzip failed for {}", input.display()));
    }

    let gpkg = find_gpkg_in_dir(temp_dir.path())?;
    Ok((gpkg, Some(temp_dir)))
}

fn find_gpkg_in_dir(dir: &Path) -> Result<PathBuf> {
    let mut matches = Vec::new();
    visit_gpkg_files(dir, &mut matches)?;
    match matches.len() {
        0 => Err(anyhow::anyhow!(
            "No .gpkg file found inside {}",
            dir.display()
        )),
        1 => Ok(matches.remove(0)),
        n => Err(anyhow::anyhow!(
            "Found {} .gpkg files in the zip; expected exactly one",
            n
        )),
    }
}

fn visit_gpkg_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            visit_gpkg_files(&path, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("gpkg"))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Read layer name and feature count with `ogrinfo -json`.
pub fn inspect_gpkg(gpkg_path: &Path, expected_layer: &str) -> Result<GpkgLayerInfo> {
    let output = Command::new("ogrinfo")
        .args(["-so", "-json"])
        .arg(gpkg_path)
        .output()
        .context("Failed to run ogrinfo (is GDAL/ogrinfo installed?)")?;
    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "ogrinfo failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let parsed: OgrInfoRoot =
        serde_json::from_slice(&output.stdout).context("Failed to parse ogrinfo JSON")?;
    let layer = parsed
        .layers
        .into_iter()
        .find(|l| l.name == expected_layer)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Layer `{}` not found in {}",
                expected_layer,
                gpkg_path.display()
            )
        })?;

    Ok(GpkgLayerInfo {
        name: layer.name,
        feature_count: layer.feature_count,
    })
}

pub fn staging_table_name(table_name: &str) -> String {
    format!("{}{}", table_name, STAGING_SUFFIX)
}

pub fn build_pg_connection_string(
    host: &str,
    port: &str,
    user: &str,
    dbname: &str,
    schema: &str,
    password: &str,
) -> String {
    let mut parts = vec![
        format!("host={}", host),
        format!("port={}", port),
        format!("user={}", user),
        format!("dbname={}", dbname),
        format!("schemas={}", schema),
    ];
    if !password.is_empty() {
        parts.push(format!("password={}", password));
    }
    format!("PG:{}", parts.join(" "))
}

fn run_ogr2ogr(gpkg_path: &Path, layer: &str, schema: &str, staging_table: &str) -> Result<()> {
    let host = config::get_env_value("DB_HOST", "localhost");
    let port = config::get_env_value("DB_PORT", "5432");
    let user = config::get_env_value("DB_USER", "postgres");
    let password = config::get_env_value("DB_PASSWORD", "");
    let dbname = config::get_env_value("DB_NAME", "postgres");
    let pg = build_pg_connection_string(&host, &port, &user, &dbname, schema, &password);

    println!(
        "Running ogr2ogr → {}.{} (EPSG:4326, 2D points)...",
        schema, staging_table
    );
    let started = Instant::now();
    let mut command = Command::new("ogr2ogr");
    command
        .arg("-f")
        .arg("PostgreSQL")
        .arg(&pg)
        .arg(gpkg_path)
        .arg(layer)
        .args(["-t_srs", "EPSG:4326"])
        .args(["-nln", staging_table])
        .args(["-nlt", "POINT"])
        .args(["-dim", "2"])
        .arg("-overwrite")
        .arg("-progress")
        .args(["-lco", "GEOMETRY_NAME=wkb_geometry"])
        .args(["-lco", "FID=fid"])
        .args(["-lco", "PRECISION=NO"])
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if !password.is_empty() {
        command.env("PGPASSWORD", &password);
    }

    let status = command.status().context("Failed to run ogr2ogr")?;
    if !status.success() {
        return Err(anyhow::anyhow!("ogr2ogr failed while loading the RQA GPKG"));
    }
    println!(
        "ogr2ogr finished in {:.1}s",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

async fn copy_staging_into_addresses(
    pool: &Pool<Postgres>,
    schema: &str,
    table_name: &str,
    staging_table: &str,
    truncated: bool,
) -> Result<()> {
    let sql = build_copy_sql(schema, table_name, staging_table, truncated);
    println!("Copying staging rows into {}.{}...", schema, table_name);
    let started = Instant::now();
    sqlx::query(&sql)
        .execute(pool)
        .await
        .context("Failed to copy ogr2ogr staging table into RQA addresses")?;
    println!("Copy finished in {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}

pub fn build_copy_sql(
    schema: &str,
    table_name: &str,
    staging_table: &str,
    truncated: bool,
) -> String {
    let dest_cols = format!("{}, municipality_code, geog", RQA_SOURCE_COLUMNS.join(", "));
    let source_cols: Vec<String> = RQA_SOURCE_COLUMNS
        .iter()
        .map(|col| match *col {
            "matricule_unite_evaluation" => format!("NULLIF({col}, '{UNKNOWN_ASSESSMENT_UNIT}')"),
            _ => col.to_string(),
        })
        .collect();
    let select_cols = format!(
        "{}, CASE WHEN code_municipalite ~ '^[0-9]+$' THEN code_municipalite::integer ELSE NULL END, ST_Force2D(wkb_geometry)::geography",
        source_cols.join(", ")
    );

    let mut sql = format!(
        "INSERT INTO \"{}\".\"{}\" ({}) SELECT {} FROM \"{}\".\"{}\"",
        schema, table_name, dest_cols, select_cols, schema, staging_table
    );

    if !truncated {
        let updates: Vec<String> = RQA_SOURCE_COLUMNS
            .iter()
            .filter(|col| **col != "identifiant_unique_adresse")
            .map(|col| format!("{} = EXCLUDED.{}", col, col))
            .collect();
        sql.push_str(&format!(
            " ON CONFLICT (identifiant_unique_adresse) DO UPDATE SET {}, municipality_code = EXCLUDED.municipality_code, geog = EXCLUDED.geog",
            updates.join(", ")
        ));
    }

    sql
}

async fn drop_staging_table(
    pool: &Pool<Postgres>,
    schema: &str,
    staging_table: &str,
) -> Result<()> {
    let sql = format!("DROP TABLE IF EXISTS \"{}\".\"{}\"", schema, staging_table);
    sqlx::query(&sql)
        .execute(pool)
        .await
        .context("Failed to drop ogr2ogr staging table")?;
    Ok(())
}

async fn ensure_table_exists(pool: &Pool<Postgres>, schema: &str, table_name: &str) -> Result<()> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = $1 AND table_name = $2",
    )
    .bind(schema)
    .bind(table_name)
    .fetch_one(pool)
    .await
    .context("Failed to check whether the RQA table exists")?;

    if count == 0 {
        return Err(anyhow::anyhow!(
            "Table {}.{} does not exist. Run `yarn migrate:rqa` first.",
            schema,
            table_name
        ));
    }
    Ok(())
}

fn confirm_truncate(schema: &str, table_name: &str, yes: bool) -> Result<()> {
    if !confirm(
        &format!("Truncate {}.{} before import?", schema, table_name),
        yes,
    )? {
        return Err(anyhow::anyhow!("Import cancelled"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_staging_table_name() {
        assert_eq!(staging_table_name("addresses"), "addresses_ogr_import");
    }

    #[test]
    fn test_build_pg_connection_string_omits_empty_password() {
        let pg = build_pg_connection_string("localhost", "5438", "postgres", "db", "rqa_2026", "");
        assert!(pg.starts_with("PG:"));
        assert!(pg.contains("host=localhost"));
        assert!(pg.contains("schemas=rqa_2026"));
        assert!(!pg.contains("password="));
    }

    #[test]
    fn test_build_pg_connection_string_includes_password() {
        let pg = build_pg_connection_string("localhost", "5432", "u", "db", "rqa", "s3cret");
        assert!(pg.contains("password=s3cret"));
    }

    #[test]
    fn test_copy_sql_truncate_has_no_conflict_clause() {
        let sql = build_copy_sql("rqa_2026", "addresses", "addresses_ogr_import", true);
        assert!(sql.starts_with("INSERT INTO \"rqa_2026\".\"addresses\""));
        assert!(sql.contains("municipality_code"));
        assert!(sql.contains("ST_Force2D(wkb_geometry)::geography"));
        assert!(sql.contains("NULLIF(matricule_unite_evaluation, 'Inconnu')"));
        assert!(!sql.contains("ON CONFLICT"));
    }

    #[test]
    fn test_copy_sql_upsert_on_identifiant() {
        let sql = build_copy_sql("rqa_2026", "addresses", "addresses_ogr_import", false);
        assert!(sql.contains("ON CONFLICT (identifiant_unique_adresse) DO UPDATE SET"));
        assert!(sql.contains("odonyme_recompose_normal = EXCLUDED.odonyme_recompose_normal"));
        assert!(sql.contains("geog = EXCLUDED.geog"));
    }

    #[test]
    fn test_resolve_gpkg_path_rejects_other_extensions() {
        let err = resolve_gpkg_path(Path::new("/tmp/rqa.csv")).unwrap_err();
        assert!(err.to_string().contains("Expected a .gpkg or .zip"));
    }
}
