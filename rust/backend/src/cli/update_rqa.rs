//! Update of the RQA: adds its versions to the history of the addresses (see `db::rqa::address_versions`) and
//! replaces the addresses table by the latest one. The versions come from given files, or from the file published by
//! the MRNF, downloaded when it is a new one.

use anyhow::{bail, ensure, Context, Result};
use chrono::{DateTime, NaiveDate};
use colored::Colorize;
use reqwest::header::LAST_MODIFIED;
use sqlx::PgConnection;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::cli::import_common::{create_progress_bar, truncate_tables};
use crate::cli::import_rqa::{
    copy_staging_into_addresses, drop_staging_table, has_extension, refresh_street_names,
    resolve_source_path, run_ogr2ogr, staging_table_name, GPKG_EXTENSION, RQA_SOURCE_COLUMNS,
};
use crate::db::combined::validation_summaries::delete_validation_summaries;
use crate::db::env_names::qualified_table;
use crate::db::get_shared_pool;
use crate::db::rqa::address_versions::{
    add_version, check_snapshot, has_file, has_version, latest_addresses_sql, load_snapshot,
    set_version_file, AddedVersion, SNAPSHOT_SOURCE_COLUMNS,
};
use crate::db::rqa::connection::{
    get_addresses_table, get_full_addresses_table, get_full_street_names_view, get_schema,
};

/// GPKG published by the MRNF, replaced by each version (Données Québec, dataset
/// `referentiel-quebecois-des-adresses`)
pub const PUBLISHED_FILE_URL: &str =
    "https://diffusion.mern.gouv.qc.ca/diffusion/RGQ/Vectoriel/Theme/Local/RQA/GPKG/RQA_GPKG.zip";

const BYTES_PER_MB: u64 = 1_000_000;

pub struct UpdateRqaOptions {
    /// Files of the versions to add, from the oldest one to the latest one; the published file when empty
    pub files: Vec<PathBuf>,
    /// URL of the published file
    pub url: String,
    /// Directory of the downloaded files, each in a directory named by its date of publication
    pub directory: PathBuf,
    /// Add a version which seems incomplete (see `check_snapshot`)
    pub force: bool,
}

/// RQA file loaded in the staging table
pub struct LoadedFile {
    /// Name of the file with its directory, saved with its version
    pub name: String,
    /// Whether it is a GPKG, with all the columns of the addresses table: the CSV files of the first versions do not
    /// have them all
    pub is_gpkg: bool,
}

/// What a file changed in the database
#[derive(Debug)]
pub struct FileUpdate {
    pub version: NaiveDate,
    /// `None` when the version was already in the history
    pub added: Option<AddedVersion>,
    /// Whether the addresses table was replaced by the version
    pub is_current_replaced: bool,
    /// Codes of the municipalities whose street names are to validate again
    pub municipalities_to_validate: Vec<i32>,
}

/// Name of a file with its directory, e.g. `2026-12-28/RQA_GPKG.zip`: the files of the versions have the same name
fn name_with_directory(file: &Path) -> String {
    [file.parent().and_then(Path::file_name), file.file_name()]
        .into_iter()
        .flatten()
        .map(|name| name.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Path of the published file in `directory`: `<date of publication>/<file name>`
async fn published_file_path(
    client: &reqwest::Client,
    url: &str,
    directory: &Path,
) -> Result<PathBuf> {
    let response = client.head(url).send().await?.error_for_status()?;
    let published = response
        .headers()
        .get(LAST_MODIFIED)
        .and_then(|date| DateTime::parse_from_rfc2822(date.to_str().ok()?).ok())
        .context("The server does not give the date of the published RQA file")?;
    let file_name = url.rsplit('/').next().unwrap_or_default();
    ensure!(!file_name.is_empty(), "No file name in the URL {url}");
    Ok(directory
        .join(published.format("%Y-%m-%d").to_string())
        .join(file_name))
}

/// Path of the published file in `directory` (see `published_file_path`), `None` when it is already in the history
pub async fn new_published_file(
    client: &reqwest::Client,
    url: &str,
    directory: &Path,
) -> Result<Option<PathBuf>> {
    let file = published_file_path(client, url, directory).await?;
    let mut conn = get_shared_pool().await.acquire().await?;
    let is_known = has_file(&mut conn, &name_with_directory(&file)).await?;
    Ok((!is_known).then_some(file))
}

/// Log a message when the published file is not in the history, without downloading it. A failure is only logged.
pub async fn log_new_published_file() {
    let directory = Path::new("");
    match new_published_file(&reqwest::Client::new(), PUBLISHED_FILE_URL, directory).await {
        Ok(Some(file)) => tracing::warn!(
            "New version of the RQA published, {}: `yarn update:rqa` adds it",
            file.display()
        ),
        Ok(None) => {}
        Err(error) => tracing::warn!("Failed to look for a new version of the RQA: {error:#}"),
    }
}

/// Download the file, under another name until it is complete
async fn download(client: &reqwest::Client, url: &str, file: &Path) -> Result<()> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    if let Some(directory) = file.parent() {
        fs::create_dir_all(directory)?;
    }
    let partial_path = file.with_extension("part");
    let mut partial_file = File::create(&partial_path)
        .with_context(|| format!("Failed to create {}", partial_path.display()))?;
    let total = response.content_length().unwrap_or_default();
    let progress = create_progress_bar(total / BYTES_PER_MB, "Download (MB)");
    let mut downloaded = 0;
    while let Some(chunk) = response.chunk().await? {
        partial_file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;
        progress.set_position(downloaded / BYTES_PER_MB);
    }
    progress.finish();
    fs::rename(&partial_path, file)?;
    Ok(())
}

/// Load a RQA file in the staging table
///
/// * `file` - `.gpkg` or `.csv` file, or `.zip` with one of them
pub fn load_file(file: &Path) -> Result<LoadedFile> {
    ensure!(file.exists(), "File not found: {}", file.display());
    let (source_path, _temp_dir) = resolve_source_path(file, &[GPKG_EXTENSION, "csv"])?;
    run_ogr2ogr(
        &source_path,
        None,
        get_schema(),
        &staging_table_name(get_addresses_table()),
    )?;
    Ok(LoadedFile {
        name: name_with_directory(file),
        is_gpkg: has_extension(&source_path, &[GPKG_EXTENSION]),
    })
}

/// Check that the staging table has the columns to read in the file
async fn check_columns(conn: &mut PgConnection, staging_table: &str, is_gpkg: bool) -> Result<()> {
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns WHERE table_schema = $1 AND table_name = $2",
    )
    .bind(get_schema())
    .bind(staging_table)
    .fetch_all(conn)
    .await?;
    let expected = if is_gpkg {
        RQA_SOURCE_COLUMNS
    } else {
        SNAPSHOT_SOURCE_COLUMNS
    };
    let missing: Vec<&str> = expected
        .iter()
        .copied()
        .filter(|column| !columns.iter().any(|name| name == column))
        .collect();
    ensure!(
        missing.is_empty(),
        "The RQA file does not have the columns {}",
        missing.join(", ")
    );
    Ok(())
}

/// Replace the addresses table and its street names by the staging table
/// Returns the codes of the municipalities whose street names changed
async fn replace_current_addresses(
    conn: &mut PgConnection,
    staging_table: &str,
) -> Result<Vec<i32>> {
    let (schema, table) = (get_schema(), get_addresses_table());
    let street_names = get_full_street_names_view();
    sqlx::query(&format!(
        "CREATE TEMP TABLE rqa_former_street_names ON COMMIT DROP AS \
         SELECT municipality_code, street_name FROM {street_names}"
    ))
    .execute(&mut *conn)
    .await?;
    truncate_tables(&mut *conn, schema, &[table]).await?;
    copy_staging_into_addresses(&mut *conn, schema, table, staging_table, true).await?;
    refresh_street_names(&mut *conn).await?;
    let codes = sqlx::query_scalar(&format!(
        "WITH former AS (SELECT municipality_code, street_name FROM pg_temp.rqa_former_street_names), \
         current AS (SELECT municipality_code, street_name FROM {street_names}) \
         SELECT DISTINCT municipality_code FROM ( \
             (SELECT * FROM former EXCEPT SELECT * FROM current) \
             UNION ALL (SELECT * FROM current EXCEPT SELECT * FROM former) \
         ) changed ORDER BY municipality_code"
    ))
    .fetch_all(&mut *conn)
    .await?;
    sqlx::query("DROP TABLE pg_temp.rqa_former_street_names")
        .execute(conn)
        .await?;
    Ok(codes)
}

/// Add the version of the staging table to the history, unless it has it. A GPKG later than the addresses table
/// replaces it, and the street names of the municipalities where they changed are to validate again.
///
/// * `conn` - Transaction of the update
/// * `force` - Add a version which seems incomplete
pub async fn add_loaded_file(
    conn: &mut PgConnection,
    file: &LoadedFile,
    force: bool,
) -> Result<FileUpdate> {
    let staging_table = staging_table_name(get_addresses_table());
    check_columns(conn, &staging_table, file.is_gpkg).await?;
    let version = load_snapshot(conn, &qualified_table(get_schema(), &staging_table)).await?;
    let is_new = !has_version(conn, version).await?;
    let current: Option<NaiveDate> = sqlx::query_scalar(&format!(
        "SELECT max(date_diffusion_version)::date FROM {}",
        get_full_addresses_table()
    ))
    .fetch_one(&mut *conn)
    .await?;
    let is_current_replaced = file.is_gpkg && current.is_none_or(|current| version > current);

    // What the file adds to or replaces
    let mut former_addresses = Vec::new();
    if is_new {
        former_addresses.push(latest_addresses_sql());
    }
    if is_current_replaced {
        former_addresses.push(get_full_addresses_table());
    }
    let mut problems = Vec::new();
    for former in &former_addresses {
        problems.extend(check_snapshot(conn, former).await?);
    }
    problems.dedup();
    if !problems.is_empty() {
        let problems = problems.join("\n");
        if !force {
            bail!("The version {version} seems incomplete, --force adds it anyway:\n{problems}");
        }
        println!("{}", problems.yellow());
    }

    let added = if is_new {
        Some(add_version(conn, version, &file.name).await?)
    } else {
        set_version_file(conn, version, &file.name).await?;
        None
    };
    let municipalities_to_validate = if is_current_replaced {
        let codes = replace_current_addresses(conn, &staging_table).await?;
        delete_validation_summaries(&codes, &mut *conn).await?
    } else {
        Vec::new()
    };
    Ok(FileUpdate {
        version,
        added,
        is_current_replaced,
        municipalities_to_validate,
    })
}

/// Print what a file changed in the database
fn print_update(update: &FileUpdate) {
    let version = update.version;
    match &update.added {
        Some(AddedVersion { added, changes }) => {
            println!(
                "{}",
                format!("Version {version} added to the history").green()
            );
            println!("  new: {added}");
            for (kind, count) in changes {
                println!("  {kind}: {count}");
            }
        }
        None => println!("The version {version} is already in the history, not compared again"),
    }
    if update.is_current_replaced {
        println!(
            "{}",
            format!("The addresses table now has the version {version}").green()
        );
    }
    if !update.municipalities_to_validate.is_empty() {
        println!(
            "Street names to validate again, changed in the RQA, in the municipalities: {}",
            update
                .municipalities_to_validate
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

/// Add the versions of the files, or of the published file, each in its own transaction: after a failure, the versions
/// already added are kept, and the same command continues with the others
pub async fn update_rqa(options: UpdateRqaOptions) -> Result<()> {
    let pool = get_shared_pool().await;
    let mut files = options.files;
    if files.is_empty() {
        let client = reqwest::Client::new();
        let Some(file) = new_published_file(&client, &options.url, &options.directory).await?
        else {
            println!("The published file is already in the history");
            return Ok(());
        };
        if !file.exists() {
            println!("Downloading {} to {}", options.url, file.display());
            download(&client, &options.url, &file).await?;
        }
        files.push(file);
    }
    let staging_table = staging_table_name(get_addresses_table());
    for file in &files {
        println!("{}", file.display().to_string().bold());
        let loaded = load_file(file)?;
        let mut tx = pool.begin().await?;
        // The queries on all the addresses of Quebec take longer than the time limit of the pool of the test mode
        sqlx::query("SET LOCAL statement_timeout = 0")
            .execute(&mut *tx)
            .await?;
        let update = add_loaded_file(&mut tx, &loaded, options.force).await?;
        tx.commit().await?;
        drop_staging_table(&pool, get_schema(), &staging_table).await?;
        print_update(&update);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{http::header, routing::get, Router};

    #[test]
    fn test_name_with_directory() {
        for (file, expected) in [
            ("/data/2026-12-28/RQA_GPKG.zip", "2026-12-28/RQA_GPKG.zip"),
            ("RQA.gpkg", "RQA.gpkg"),
        ] {
            assert_eq!(name_with_directory(Path::new(file)), expected);
        }
    }

    /// URL of a local server publishing the files `RQA.zip`, with a date, and `undated.zip`
    async fn serve_files() -> String {
        let router = Router::new()
            .route(
                "/RQA.zip",
                get(async || {
                    (
                        [(header::LAST_MODIFIED, "Mon, 28 Dec 2026 00:36:47 GMT")],
                        "contents",
                    )
                }),
            )
            .route("/undated.zip", get(async || "contents"));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        url
    }

    #[tokio::test]
    async fn test_download_published_file() {
        let url = format!("{}/RQA.zip", serve_files().await);
        let directory = tempfile::tempdir().unwrap();
        let client = reqwest::Client::new();
        let file = published_file_path(&client, &url, directory.path())
            .await
            .unwrap();
        assert_eq!(file, directory.path().join("2026-12-28/RQA.zip"));
        download(&client, &url, &file).await.unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "contents");
        // The file under its temporary name is not left
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn test_published_file_path_errors() {
        let server = serve_files().await;
        let client = reqwest::Client::new();
        for (path, expected) in [
            ("undated.zip", "does not give the date"),
            ("missing.zip", "404"),
        ] {
            let error = published_file_path(&client, &format!("{server}/{path}"), Path::new("."))
                .await
                .unwrap_err();
            assert!(error.to_string().contains(expected), "{path}: {error}");
        }
    }
}
