//! Reading of the history of the RQA addresses, filled by `address_versions`: the addresses removed from the RQA, and
//! what changed in the addresses of a municipality in each version.

use anyhow::{Context, Result};
use chrono::NaiveDate;
use serde_json::Value;
use sqlx::{PgExecutor, Row};
use std::collections::BTreeMap;

use crate::db::end_dates::is_ended_sql;
use crate::db::rqa::connection::{
    get_full_address_changes_table, get_full_address_history_table,
    get_full_address_versions_table, get_full_addresses_table,
};
use crate::db::rqa::corrected_units::{civic_with_suffix_sql, unit_sql};

/// Kind of the addresses never seen in the previous versions, with those of the changes table
pub const ADDED_KIND: &str = "added";

/// SQL condition true when the address of the history table alias `h` is removed from the RQA: missing from its latest
/// version, or with a past end date
pub(crate) fn is_removed_sql(h: &str) -> String {
    format!(
        "({h}.last_version IS NOT NULL OR {})",
        is_ended_sql(&format!("{h}.date_fin"))
    )
}

/// SQL of the last version of the history without the address of its table alias `h` before its first one, null for an
/// address of the first version of the history. The history can miss versions between both.
pub(crate) fn previous_version_sql(h: &str) -> String {
    format!(
        "(SELECT max(version) FROM {} WHERE version < {h}.first_version)",
        get_full_address_versions_table()
    )
}

/// SQL of the first version of the history without the address of its table alias `h` after its last one, null for an
/// address of the latest version. The history can miss versions between both.
pub(crate) fn next_version_sql(h: &str) -> String {
    format!(
        "(SELECT min(version) FROM {} WHERE version > {h}.last_version)",
        get_full_address_versions_table()
    )
}

/// SQL of the address of the history table alias `h`, in its last known state: `[unit]-[civic][suffix] [street]`
fn address_sql(h: &str) -> String {
    format!(
        "CONCAT({} || '-', {}, ' ', {h}.odonyme_recompose_normal)",
        unit_sql(h),
        civic_with_suffix_sql(h)
    )
}

/// Addresses removed from the RQA in the municipality (see `is_removed_sql`), at their last known point, as a GeoJSON
/// FeatureCollection with their address, their first version, null for the first one of the history, the last version
/// with them and the next one, null when the latest one still has them, and their end date. `remplacee`: a current
/// address has the same civic number on the same street (e.g. an address created again under another id, or the other
/// units of a building).
pub async fn get_removed_addresses_geojson(
    municipality_code: i32,
    executor: impl PgExecutor<'_>,
) -> Result<Value> {
    let geojson: String = sqlx::query_scalar(&format!(
        r#"
        WITH current AS MATERIALIZED (
            SELECT DISTINCT a.odonyme_recompose_normal, a.numero_municipal FROM {rqa} a
            WHERE a.municipality_code = $1 AND NOT {ended}
        )
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'adresse', {address},
                'etiquette', CONCAT({unit} || '-', {civic}),
                'code_postal', h.code_postal,
                'premiere_version', NULLIF(h.first_version, (SELECT min(version) FROM {versions})),
                'derniere_version', h.last_version,
                'version_suivante', {next_version},
                'date_fin', h.date_fin,
                'remplacee', current.numero_municipal IS NOT NULL,
                'identifiant_unique_adresse', h.identifiant_unique_adresse
            ),
            'geometry', ST_AsGeoJSON(h.geog::geometry, 7)::json
        ) ORDER BY h.odonyme_recompose_normal, h.numero_municipal, h.identifiant_unique_adresse), '[]'))::text
        FROM {history} h LEFT JOIN current USING (odonyme_recompose_normal, numero_municipal)
        WHERE h.municipality_code = $1 AND {removed} AND h.geog IS NOT NULL
        "#,
        address = address_sql("h"),
        unit = unit_sql("h"),
        civic = civic_with_suffix_sql("h"),
        versions = get_full_address_versions_table(),
        next_version = next_version_sql("h"),
        rqa = get_full_addresses_table(),
        ended = is_ended_sql("a.date_fin"),
        history = get_full_address_history_table(),
        removed = is_removed_sql("h"),
    ))
    .bind(municipality_code)
    .fetch_one(executor)
    .await?;
    serde_json::from_str(&geojson).context("Invalid GeoJSON of the addresses removed from the RQA")
}

/// Number of changes of the addresses of a municipality in a version, by kind (`kind` of the changes table and
/// `ADDED_KIND`), without the kinds with none
#[derive(Debug, PartialEq)]
pub struct VersionChangeCounts {
    pub version: NaiveDate,
    pub counts: BTreeMap<String, i64>,
}

/// Changes of the addresses of the municipality in each version of the history but its first one, which is what the
/// next ones are compared with. Empty with less than two versions.
pub async fn get_version_change_counts(
    municipality_code: i32,
    executor: impl PgExecutor<'_>,
) -> Result<Vec<VersionChangeCounts>> {
    let rows = sqlx::query(&format!(
        "WITH counts AS ( \
             SELECT c.version, c.kind, count(*) AS count FROM {history} h \
             JOIN {changes} c USING (identifiant_unique_adresse) WHERE h.municipality_code = $1 \
             GROUP BY c.version, c.kind \
             UNION ALL \
             SELECT first_version, '{ADDED_KIND}', count(*) FROM {history} WHERE municipality_code = $1 \
             GROUP BY first_version) \
         SELECT v.version, counts.kind, counts.count FROM {versions} v LEFT JOIN counts USING (version) \
         WHERE v.version > (SELECT min(version) FROM {versions}) ORDER BY v.version, counts.kind",
        history = get_full_address_history_table(),
        changes = get_full_address_changes_table(),
        versions = get_full_address_versions_table(),
    ))
    .bind(municipality_code)
    .fetch_all(executor)
    .await?;
    let mut versions: Vec<VersionChangeCounts> = Vec::new();
    for row in rows {
        let version = row.get("version");
        if versions.last().is_none_or(|last| last.version != version) {
            versions.push(VersionChangeCounts {
                version,
                counts: BTreeMap::new(),
            });
        }
        // A version without change in the municipality has one row, without kind
        if let (Some(kind), Some(last)) = (row.get("kind"), versions.last_mut()) {
            last.counts.insert(kind, row.get("count"));
        }
    }
    Ok(versions)
}

/// Change of an address in a version
#[derive(Debug, PartialEq)]
pub struct AddressChange {
    pub version: NaiveDate,
    /// Address in its last known state
    pub address: String,
    /// `kind` of the changes table, or `ADDED_KIND`
    pub kind: String,
    pub old_value: Option<String>,
    /// For a moved point, `new_value` is the distance in metres, and `old_value` is `None`
    pub new_value: Option<String>,
}

/// Changes of the addresses of the municipality, those added after the first version of the history included, by
/// version then by address
pub async fn get_address_changes(
    municipality_code: i32,
    executor: impl PgExecutor<'_>,
) -> Result<Vec<AddressChange>> {
    let rows = sqlx::query(&format!(
        "SELECT version, address, kind, old_value, new_value FROM ( \
             SELECT c.version, h.odonyme_recompose_normal, h.numero_municipal, {address} AS address, c.kind, \
                 CASE WHEN c.kind <> 'point' THEN c.old_value END AS old_value, \
                 CASE WHEN c.kind = 'point' \
                     THEN round(ST_Distance(ST_GeogFromText(c.old_value), ST_GeogFromText(c.new_value)))::text \
                     ELSE c.new_value END AS new_value \
             FROM {history} h JOIN {changes} c USING (identifiant_unique_adresse) WHERE h.municipality_code = $1 \
             UNION ALL \
             SELECT h.first_version, h.odonyme_recompose_normal, h.numero_municipal, {address}, \
                 '{ADDED_KIND}', NULL, NULL \
             FROM {history} h WHERE h.municipality_code = $1 \
             AND h.first_version > (SELECT min(version) FROM {versions}) \
         ) changes ORDER BY version, odonyme_recompose_normal, numero_municipal, address, kind",
        address = address_sql("h"),
        history = get_full_address_history_table(),
        changes = get_full_address_changes_table(),
        versions = get_full_address_versions_table(),
    ))
    .bind(municipality_code)
    .fetch_all(executor)
    .await?;
    Ok(rows
        .iter()
        .map(|row| AddressChange {
            version: row.get("version"),
            address: row.get("address"),
            kind: row.get("kind"),
            old_value: row.get("old_value"),
            new_value: row.get("new_value"),
        })
        .collect())
}
