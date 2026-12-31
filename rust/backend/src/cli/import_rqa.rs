//! Loading of a RQA file in the addresses table through a staging table, for `update-rqa` (see `update_rqa`)

use anyhow::{Context, Result};
use sqlx::{PgExecutor, Pool, Postgres};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use tempfile::TempDir;

use crate::db::rqa::connection::get_full_street_names_view;
use shared::config;

/// Official RQA GPKG attribute columns, in destination-table order.
pub(crate) const RQA_SOURCE_COLUMNS: &[&str] = &[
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

/// Extension of the official GPKG file
pub(crate) const GPKG_EXTENSION: &str = "gpkg";
/// Time zone of the dates of the RQA files, which do not have it
pub(crate) const RQA_TIME_ZONE: &str = "America/Toronto";
const STAGING_SUFFIX: &str = "_ogr_import";

/// Whether the file has one of the extensions, in any case
pub(crate) fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extensions.iter().any(|e| e.eq_ignore_ascii_case(extension)))
}

/// Accept a file with one of the extensions, or a `.zip` that contains one. The file of a zip is extracted in the
/// returned temporary directory, deleted when it is dropped.
///
/// * `input` - Path of the file
/// * `extensions` - Accepted extensions, without dot, e.g. `gpkg`
pub fn resolve_source_path(
    input: &Path,
    extensions: &[&str],
) -> Result<(PathBuf, Option<TempDir>)> {
    if has_extension(input, extensions) {
        return Ok((input.to_path_buf(), None));
    }

    if !has_extension(input, &["zip"]) {
        return Err(anyhow::anyhow!(
            "Expected a .{} or .zip file, got {}",
            extensions.join(", ."),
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

    let file = find_file_in_dir(temp_dir.path(), extensions)?;
    Ok((file, Some(temp_dir)))
}

fn find_file_in_dir(dir: &Path, extensions: &[&str]) -> Result<PathBuf> {
    let mut matches = Vec::new();
    visit_files(dir, extensions, &mut matches)?;
    match matches.len() {
        0 => Err(anyhow::anyhow!(
            "No .{} file found inside {}",
            extensions.join(", ."),
            dir.display()
        )),
        1 => Ok(matches.remove(0)),
        n => Err(anyhow::anyhow!(
            "Found {} .{} files in the zip; expected exactly one",
            n,
            extensions.join(", .")
        )),
    }
}

fn visit_files(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            visit_files(&path, extensions, out)?;
        } else if has_extension(&path, extensions) {
            out.push(path);
        }
    }
    Ok(())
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

/// Load a RQA file in a staging table, replaced when it exists: the typed columns and points of a GPKG, its dates in
/// `RQA_TIME_ZONE`, or the columns of a CSV file as text, without points
///
/// * `source_path` - `.gpkg` or `.csv` file
/// * `schema` - Schema of the staging table
/// * `staging_table` - Name of the staging table
pub(crate) fn run_ogr2ogr(source_path: &Path, schema: &str, staging_table: &str) -> Result<()> {
    let host = config::get_env_value("DB_HOST", "localhost");
    let port = config::get_env_value("DB_PORT", "5432");
    let user = config::get_env_value("DB_USER", "postgres");
    let password = config::get_env_value("DB_PASSWORD", "");
    let dbname = config::get_env_value("DB_NAME", "postgres");
    let pg = build_pg_connection_string(&host, &port, &user, &dbname, schema, &password);

    println!("Running ogr2ogr → {}.{}...", schema, staging_table);
    let started = Instant::now();
    let mut command = Command::new("ogr2ogr");
    command
        .env("PGTZ", RQA_TIME_ZONE)
        .arg("-f")
        .arg("PostgreSQL")
        .arg(&pg)
        .arg(source_path)
        .args(["-nln", staging_table])
        .arg("-overwrite")
        .arg("-progress");
    if has_extension(source_path, &[GPKG_EXTENSION]) {
        command
            .args(["-t_srs", "EPSG:4326"])
            .args(["-nlt", "POINT"])
            .args(["-dim", "2"])
            .args(["-lco", "GEOMETRY_NAME=wkb_geometry"]);
    } else {
        command.args(["-nlt", "NONE"]);
    }
    // Not in the write-ahead log: the table is dropped after its copy, and its first reading is much faster
    command
        .args(["-lco", "UNLOGGED=ON"])
        .args(["-lco", "FID=fid"])
        .args(["-lco", "PRECISION=NO"])
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if !password.is_empty() {
        command.env("PGPASSWORD", &password);
    }

    let status = command.status().context("Failed to run ogr2ogr")?;
    if !status.success() {
        return Err(anyhow::anyhow!("ogr2ogr failed while loading the RQA file"));
    }
    println!(
        "ogr2ogr finished in {:.1}s",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

/// Copy the rows of the staging table of a GPKG in the addresses table, emptied before
///
/// * `executor` - Pool, or transaction of the import
pub(crate) async fn copy_staging_into_addresses(
    executor: impl PgExecutor<'_>,
    schema: &str,
    table_name: &str,
    staging_table: &str,
) -> Result<()> {
    let sql = build_copy_sql(schema, table_name, staging_table);
    println!("Copying staging rows into {}.{}...", schema, table_name);
    let started = Instant::now();
    sqlx::query(&sql)
        .execute(executor)
        .await
        .context("Failed to copy ogr2ogr staging table into RQA addresses")?;
    println!("Copy finished in {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}

pub fn build_copy_sql(schema: &str, table_name: &str, staging_table: &str) -> String {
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

    format!(
        "INSERT INTO \"{}\".\"{}\" ({}) SELECT {} FROM \"{}\".\"{}\"",
        schema, table_name, dest_cols, select_cols, schema, staging_table
    )
}

pub(crate) async fn drop_staging_table(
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

/// Refresh the view of the street names, read by the street validation, from the addresses table
///
/// * `executor` - Pool, or transaction of the import
pub(crate) async fn refresh_street_names(executor: impl PgExecutor<'_>) -> Result<()> {
    let view = get_full_street_names_view();
    println!("Refreshing {}...", view);
    let refresh_sql = format!("REFRESH MATERIALIZED VIEW {}", view);
    sqlx::query(&refresh_sql)
        .execute(executor)
        .await
        .context("Failed to refresh RQA street names view")?;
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
    fn test_copy_sql() {
        let sql = build_copy_sql("rqa_2026", "addresses", "addresses_ogr_import");
        assert!(sql.starts_with("INSERT INTO \"rqa_2026\".\"addresses\""));
        assert!(sql.contains("municipality_code"));
        assert!(sql.contains("ST_Force2D(wkb_geometry)::geography"));
        assert!(sql.contains("NULLIF(matricule_unite_evaluation, 'Inconnu')"));
    }

    #[test]
    fn test_resolve_source_path_by_extension() {
        // (path, accepted extensions, whether it is accepted)
        let cases: [(&str, &[&str], bool); 4] = [
            ("/tmp/rqa.csv", &["gpkg"], false),
            ("/tmp/rqa.csv", &["gpkg", "csv"], true),
            ("/tmp/RQA.GPKG", &["gpkg"], true),
            ("/tmp/rqa", &["gpkg"], false),
        ];
        for (path, extensions, accepted) in cases {
            match resolve_source_path(Path::new(path), extensions) {
                Ok((resolved, _)) => {
                    assert!(accepted, "{path}");
                    assert_eq!(resolved, Path::new(path));
                }
                Err(error) => {
                    assert!(!accepted, "{path}");
                    assert!(error.to_string().contains("Expected a .gpkg or .zip"));
                }
            }
        }
    }
}
