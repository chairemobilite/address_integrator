//! Versions of the RQA added to the history of its addresses, from the oldest one to the latest one. A version is
//! first loaded in a snapshot of the columns kept in the history (`load_snapshot`), checked (`check_snapshot`), then
//! compared with the history (`add_version`), all on the same transaction: the snapshot is dropped at its end.

use anyhow::{ensure, Context, Result};
use chrono::NaiveDate;
use sqlx::PgConnection;

use crate::cli::import_rqa::RQA_TIME_ZONE;
use crate::db::rqa::connection::{
    get_full_address_changes_table, get_full_address_history_table, get_full_address_versions_table,
};

/// Temporary table of the addresses of the version to add
const SNAPSHOT_TABLE: &str = "pg_temp.rqa_version_snapshot";

/// Columns of the RQA files read by `load_snapshot`, in all their versions
pub const SNAPSHOT_SOURCE_COLUMNS: &[&str] = &[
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

/// Columns of the state of an address, of the snapshot and of the history
const STATE_COLUMNS: [&str; 10] = [
    "date_creation",
    "date_fin",
    "numero_municipal",
    "numero_municipal_suffixe",
    "numero_unite",
    "odonyme_recompose_normal",
    "code_postal",
    "municipality_code",
    "numero_lot",
    "geog",
];

/// Number of decimals of the coordinates kept in the history, about 1 cm: the 14th decimal of the RQA coordinates
/// changes without any move (e.g. for 62% of the addresses in the version of April 2026)
const COORDINATE_DECIMALS: i32 = 7;

/// Smallest move of a point, in metres, kept in the changes. Chosen by us: smaller moves are mostly adjustments of the
/// point on its building (the median move between two versions is 5 m), too many to be useful.
const MIN_MOVE_M: f64 = 10.0;

/// Smallest number of addresses of a version, compared with the former addresses. Chosen by us: each version of October
/// 2025 to January 2027 has more addresses than the previous one, and loses 0.03% of its addresses at most.
const MIN_ADDRESS_RATIO: f64 = 0.99;

/// Smallest number of addresses of a municipality all missing from a version for it to seem incomplete. Chosen by us:
/// the only address of an unorganized territory can be removed (e.g. in the version of November 2025), and about 20 of
/// the 1222 municipalities have fewer addresses.
const MIN_MUNICIPALITY_ADDRESSES: i32 = 10;

/// Version added to the history
#[derive(Debug)]
pub struct AddedVersion {
    /// Number of addresses never seen in the previous versions
    pub added: u64,
    /// Number of changes of each kind (`kind` of the changes table) in the version, without the kinds with none
    pub changes: Vec<(String, i64)>,
}

/// SQL of the day of the text or timestamp column `column`, in the time zone of the transaction: the versions write it
/// `YYYYMMDD`, `YYYYMMDDHHMMSS` or in ISO 8601
fn day_sql(column: &str) -> String {
    format!(
        "CASE WHEN {column}::text ~ '^[0-9]{{8,14}}$' THEN to_date(left({column}::text, 8), 'YYYYMMDD') \
         ELSE left(NULLIF({column}::text, ''), 10)::date END"
    )
}

/// SQL of the coordinate of the text or number column `column`, rounded to `COORDINATE_DECIMALS`
fn coordinate_sql(column: &str) -> String {
    format!("round(NULLIF({column}::text, '')::numeric, {COORDINATE_DECIMALS})::float8")
}

/// Load the columns kept in the history from the file of a version, replacing the snapshot of the previous one
/// Returns the date of the version. Fails when the file has no address, or not exactly one version.
///
/// * `conn` - Transaction, whose time zone becomes the one of the RQA dates
/// * `loaded_table` - Table with the columns of the file, typed or as text (see `update_rqa`)
pub async fn load_snapshot(conn: &mut PgConnection, loaded_table: &str) -> Result<NaiveDate> {
    sqlx::query(&format!("SET LOCAL TIME ZONE '{RQA_TIME_ZONE}'"))
        .execute(&mut *conn)
        .await?;
    let versions: Vec<Option<NaiveDate>> = sqlx::query_scalar(&format!(
        "SELECT {} FROM (SELECT DISTINCT date_diffusion_version FROM {loaded_table}) v",
        day_sql("date_diffusion_version")
    ))
    .fetch_all(&mut *conn)
    .await
    .context("Failed to read the version of the RQA file")?;
    ensure!(!versions.is_empty(), "The RQA file has no address");
    ensure!(versions.len() == 1, "The RQA file has several versions");
    let version = versions[0].context("The RQA file has no version date")?;

    sqlx::query(&format!("DROP TABLE IF EXISTS {SNAPSHOT_TABLE}"))
        .execute(&mut *conn)
        .await?;
    sqlx::query(&format!(
        "CREATE TEMP TABLE {} ON COMMIT DROP AS SELECT identifiant_unique_adresse::text, \
         {} AS date_creation, {} AS date_fin, \
         NULLIF(numero_municipal::text, '')::integer AS numero_municipal, \
         NULLIF(numero_municipal_suffixe, '')::text AS numero_municipal_suffixe, \
         NULLIF(numero_unite, '')::text AS numero_unite, \
         NULLIF(odonyme_recompose_normal, '')::text AS odonyme_recompose_normal, \
         NULLIF(code_postal, '')::text AS code_postal, \
         NULLIF(code_municipalite, '')::integer AS municipality_code, \
         NULLIF(numero_lot, '')::text AS numero_lot, \
         ST_SetSRID(ST_MakePoint({}, {}), 4326)::geography AS geog \
         FROM {loaded_table}",
        SNAPSHOT_TABLE.trim_start_matches("pg_temp."),
        day_sql("date_creation"),
        day_sql("date_fin"),
        coordinate_sql("longitude"),
        coordinate_sql("latitude"),
    ))
    .execute(&mut *conn)
    .await
    .context("Failed to read the addresses of the RQA file")?;
    sqlx::query(&format!(
        "ALTER TABLE {SNAPSHOT_TABLE} ADD PRIMARY KEY (identifiant_unique_adresse)"
    ))
    .execute(&mut *conn)
    .await
    .context("The RQA file has addresses without identifier or several times the same one")?;
    sqlx::query(&format!("ANALYZE {SNAPSHOT_TABLE}"))
        .execute(&mut *conn)
        .await?;
    Ok(version)
}

/// Latest version of the history, `None` when it is empty
pub async fn get_latest_version(conn: &mut PgConnection) -> Result<Option<NaiveDate>> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT max(version) FROM {}",
        get_full_address_versions_table()
    ))
    .fetch_one(conn)
    .await?)
}

/// Whether the version is in the history
pub async fn has_version(conn: &mut PgConnection, version: NaiveDate) -> Result<bool> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM {} WHERE version = $1)",
        get_full_address_versions_table()
    ))
    .bind(version)
    .fetch_one(conn)
    .await?)
}

/// Whether the file was added to the history
///
/// * `file_name` - Name of the file with its directory (see `add_version`)
pub async fn has_file(conn: &mut PgConnection, file_name: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM {} WHERE file_name = $1)",
        get_full_address_versions_table()
    ))
    .bind(file_name)
    .fetch_one(conn)
    .await?)
}

/// Record the file of a version of the history, for `has_file` to find it: another file can have the same version
pub async fn set_version_file(
    conn: &mut PgConnection,
    version: NaiveDate,
    file_name: &str,
) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {} SET file_name = $2 WHERE version = $1",
        get_full_address_versions_table()
    ))
    .bind(version)
    .bind(file_name)
    .execute(conn)
    .await?;
    Ok(())
}

/// SQL of the addresses of the latest version of the history, to compare with a new one (see `check_snapshot`)
pub fn latest_addresses_sql() -> String {
    format!(
        "(SELECT * FROM {} WHERE last_version IS NULL)",
        get_full_address_history_table()
    )
}

/// Reasons to doubt that the file of the snapshot is complete, compared with former addresses: far fewer addresses, or
/// all the addresses of a municipality missing (see `MIN_MUNICIPALITY_ADDRESSES`). Those of a municipality merged with
/// another one are not: they keep their identifier. None without former addresses.
///
/// * `former_addresses` - Table or subquery of the former addresses: `latest_addresses_sql`, or the addresses table
pub async fn check_snapshot(
    conn: &mut PgConnection,
    former_addresses: &str,
) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let (count, former_count): (i64, i64) = sqlx::query_as(&format!(
        "SELECT (SELECT count(*) FROM {SNAPSHOT_TABLE}), (SELECT count(*) FROM {former_addresses} f)"
    ))
    .fetch_one(&mut *conn)
    .await?;
    if (count as f64) < former_count as f64 * MIN_ADDRESS_RATIO {
        problems.push(format!(
            "The file has {count} addresses instead of {former_count}"
        ));
    }
    let missing_codes: Vec<i32> = sqlx::query_scalar(&format!(
        "SELECT f.municipality_code FROM {former_addresses} f \
         LEFT JOIN {SNAPSHOT_TABLE} s USING (identifiant_unique_adresse) \
         WHERE f.municipality_code IS NOT NULL GROUP BY f.municipality_code \
         HAVING count(*) >= {MIN_MUNICIPALITY_ADDRESSES} AND count(s.identifiant_unique_adresse) = 0 \
         ORDER BY f.municipality_code"
    ))
    .fetch_all(&mut *conn)
    .await?;
    if !missing_codes.is_empty() {
        problems.push(format!(
            "All the addresses of the municipalities {} are missing",
            missing_codes
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(problems)
}

/// Add the version of the snapshot to the history: its new addresses, the ones it no longer has or has again, and what
/// changed in the others since the previous version. The addresses of the first version of the history are all new.
/// Fails when the version is not later than the latest one of the history.
///
/// * `version` - Date of the version, returned by `load_snapshot`
/// * `file_name` - Name of its file with its directory
pub async fn add_version(
    conn: &mut PgConnection,
    version: NaiveDate,
    file_name: &str,
) -> Result<AddedVersion> {
    let history = get_full_address_history_table();
    let changes = get_full_address_changes_table();
    let previous = get_latest_version(conn).await?;
    if let Some(previous) = previous {
        ensure!(
            version > previous,
            "The version {version} cannot be added to the history, which has the version {previous}: \
             the versions are added from the oldest one to the latest one"
        );
    }
    sqlx::query(&format!(
        "INSERT INTO {} (version, file_name, address_count) \
         SELECT $1, $2, count(*) FROM {SNAPSHOT_TABLE}",
        get_full_address_versions_table()
    ))
    .bind(version)
    .bind(file_name)
    .execute(&mut *conn)
    .await?;

    // Changes, compared with the history before its update
    let state = |alias: &str| {
        STATE_COLUMNS
            .map(|column| format!("{alias}.{column}"))
            .join(", ")
    };
    sqlx::query(&format!(
        "INSERT INTO {changes} (identifiant_unique_adresse, version, kind) \
         SELECT identifiant_unique_adresse, $1, 'absent' FROM {history} h WHERE last_version IS NULL \
         AND NOT EXISTS (SELECT 1 FROM {SNAPSHOT_TABLE} s \
             WHERE s.identifiant_unique_adresse = h.identifiant_unique_adresse) \
         UNION ALL \
         SELECT identifiant_unique_adresse, $1, 'returned' \
         FROM {history} JOIN {SNAPSHOT_TABLE} USING (identifiant_unique_adresse) WHERE last_version IS NOT NULL"
    ))
    .bind(version)
    .execute(&mut *conn)
    .await?;
    sqlx::query(&format!(
        "INSERT INTO {changes} (identifiant_unique_adresse, version, kind, old_value, new_value) \
         SELECT h.identifiant_unique_adresse, $1, field.kind, field.old_value, field.new_value \
         FROM {history} h JOIN {SNAPSHOT_TABLE} s USING (identifiant_unique_adresse) \
         CROSS JOIN LATERAL (SELECT ST_Distance(h.geog, s.geog) > {MIN_MOVE_M} AS is_moved) move \
         CROSS JOIN LATERAL (VALUES \
             ('end_date', h.date_fin::text, s.date_fin::text), \
             ('civic_number', concat_ws(' ', h.numero_municipal, h.numero_municipal_suffixe), \
                 concat_ws(' ', s.numero_municipal, s.numero_municipal_suffixe)), \
             ('unit', h.numero_unite, s.numero_unite), \
             ('street', h.odonyme_recompose_normal, s.odonyme_recompose_normal), \
             ('postal_code', h.code_postal, s.code_postal), \
             ('municipality', h.municipality_code::text, s.municipality_code::text), \
             ('lot', h.numero_lot, s.numero_lot), \
             ('point', CASE WHEN is_moved THEN ST_AsText(h.geog) END, \
                 CASE WHEN is_moved THEN ST_AsText(s.geog) END) \
         ) field (kind, old_value, new_value) \
         WHERE ({}) IS DISTINCT FROM ({}) AND field.old_value IS DISTINCT FROM field.new_value",
        state("h"),
        state("s")
    ))
    .bind(version)
    .execute(&mut *conn)
    .await?;

    // First and last versions, and last known state
    sqlx::query(&format!(
        "UPDATE {history} h SET last_version = $1 WHERE last_version IS NULL \
         AND NOT EXISTS (SELECT 1 FROM {SNAPSHOT_TABLE} s \
             WHERE s.identifiant_unique_adresse = h.identifiant_unique_adresse)"
    ))
    .bind(previous)
    .execute(&mut *conn)
    .await?;
    sqlx::query(&format!(
        "UPDATE {history} h SET last_version = NULL, ({}) = ({}) FROM {SNAPSHOT_TABLE} s \
         WHERE s.identifiant_unique_adresse = h.identifiant_unique_adresse \
         AND (h.last_version IS NOT NULL OR ({}) IS DISTINCT FROM ({}))",
        STATE_COLUMNS.join(", "),
        state("s"),
        state("h"),
        state("s")
    ))
    .execute(&mut *conn)
    .await?;
    let added = sqlx::query(&format!(
        "INSERT INTO {history} (identifiant_unique_adresse, first_version, {}) \
         SELECT identifiant_unique_adresse, $1, {} FROM {SNAPSHOT_TABLE} s \
         WHERE NOT EXISTS (SELECT 1 FROM {history} h \
             WHERE h.identifiant_unique_adresse = s.identifiant_unique_adresse)",
        STATE_COLUMNS.join(", "),
        state("s")
    ))
    .bind(version)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    // An address can already have an end date in its first version. In the first version of the history, it is not a
    // change of this version.
    if previous.is_some() {
        sqlx::query(&format!(
            "INSERT INTO {changes} (identifiant_unique_adresse, version, kind, new_value) \
             SELECT identifiant_unique_adresse, $1, 'end_date', date_fin::text FROM {history} \
             WHERE first_version = $1 AND date_fin IS NOT NULL"
        ))
        .bind(version)
        .execute(&mut *conn)
        .await?;
    }

    let changes = sqlx::query_as(&format!(
        "SELECT kind, count(*) FROM {changes} WHERE version = $1 GROUP BY kind ORDER BY kind"
    ))
    .bind(version)
    .fetch_all(conn)
    .await?;
    Ok(AddedVersion { added, changes })
}
