//! Attributes of each source of a matched address (see `matched_addresses`), shown in the address validation.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::types::parsed_street::ParsedStreet;
use sqlx::Row;

use crate::db::combined::connection::{
    get_full_combined_streets_table, get_full_dgeq_addresses_view,
};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use crate::db::rqa::connection::get_full_table_name as get_full_rqa_table;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::utils::street_names::parse_street;

/// Matched address, from the properties of its map point
#[derive(Debug, Deserialize)]
pub struct MatchedAddress {
    pub id_provinc: String,
    pub numero: i32,
    /// RQA street name, with its discriminator
    pub odonyme: String,
}

/// Database row of a source of a matched address
#[derive(Debug, Serialize)]
pub struct SourceRow {
    /// `combined` (street), `pr`, `pr_address`, `rqa` or `dgeq`
    pub source: &'static str,
    /// `[column, value]` pairs in the table column order, without the geometries
    pub attributes: Value,
    /// `[longitude, latitude]` of the property registry unit and of the RQA address
    pub coordinates: Option<[f64; 2]>,
}

/// Street name of a source of a matched address, parsed into its components
#[derive(Debug, Serialize)]
pub struct SourceStreet {
    /// `combined` (corrected, i.e. homogenized, name), `rqa` or `dgeq`
    pub source: &'static str,
    pub street: ParsedStreet,
}

/// Street names and rows of the sources of a matched address
#[derive(Debug, Serialize)]
pub struct MatchedAddressSources {
    pub streets: Vec<SourceStreet>,
    pub rows: Vec<SourceRow>,
}

/// Columns of the point of the rows with a `geog`
const POINT_COLUMNS: &str = ", ST_X(t.geog::geometry) AS lon, ST_Y(t.geog::geometry) AS lat";
/// Columns of the point of the rows without geometry
const NO_POINT_COLUMNS: &str = ", NULL::float8 AS lon, NULL::float8 AS lat";

/// Query of the attributes (see `SourceRow`) of the distinct rows `t` of `from`, followed by `columns`
/// (`lon` and `lat` at least)
fn rows_sql(from: &str, columns: &str) -> String {
    format!(
        "SELECT DISTINCT (SELECT json_agg(json_build_array(key, value) ORDER BY position) \
         FROM json_each(row_to_json(t)) WITH ORDINALITY AS attribute(key, value, position) \
         WHERE key NOT IN ('geog', 'geom'))::text AS attributes{columns} FROM {from}"
    )
}

/// Combined street of the RQA street name (corrected, i.e. homogenized, and normalized names), rows of the
/// property registry unit, of its addresses with the civic number, and of the RQA and DGEQ
/// addresses with the civic number on the street (the DGEQ on the name without discriminator), with the
/// parsed street names of the combined street, the RQA and the DGEQ
pub async fn get_matched_address_attributes(
    address: &MatchedAddress,
) -> Result<MatchedAddressSources> {
    let pool = get_shared_pool(None).await;
    let code: i32 = sqlx::query_scalar(&format!(
        "SELECT code_int FROM {} WHERE id_provinc = $1",
        get_full_property_registry_table()
    ))
    .bind(&address.id_provinc)
    .fetch_one(&pool)
    .await?;
    let queries = [
        (
            "combined",
            rows_sql(
                &format!(
                    "(SELECT id, corrected, normalized, rqrr_name FROM {} \
                     WHERE municipality_code = $3 AND rqa_name = $4) t",
                    get_full_combined_streets_table()
                ),
                NO_POINT_COLUMNS,
            ),
        ),
        (
            "pr",
            rows_sql(
                &format!(
                    "{} t WHERE id_provinc = $1",
                    get_full_property_registry_table()
                ),
                POINT_COLUMNS,
            ),
        ),
        (
            "pr_address",
            rows_sql(
                &format!(
                    "{} t WHERE id_provinc = $1 AND address_civic_number_start = $2",
                    get_full_pr_addresses_table()
                ),
                NO_POINT_COLUMNS,
            ),
        ),
        (
            "rqa",
            rows_sql(
                &format!(
                    "{} t WHERE municipality_code = $3 AND numero_municipal = $2 \
                     AND odonyme_recompose_normal = $4 AND date_fin IS NULL",
                    get_full_rqa_table()
                ),
                POINT_COLUMNS,
            ),
        ),
        (
            "dgeq",
            rows_sql(
                &format!(
                    "{} t WHERE municipality_code = $3 AND civic_number = $2",
                    get_full_dgeq_addresses_view()
                ),
                &format!("{NO_POINT_COLUMNS}, t.dgeq_odonym_street_name AS street_name"),
            ),
        ),
    ];
    let base = address
        .odonyme
        .split(" (")
        .next()
        .unwrap_or(&address.odonyme);
    let key = street_key(base, code);
    let mut rows = Vec::new();
    let mut names: Vec<(&'static str, String)> = Vec::new();
    for (source, query) in queries {
        for row in sqlx::query(&query)
            .bind(&address.id_provinc)
            .bind(address.numero)
            .bind(code)
            .bind(&address.odonyme)
            .fetch_all(&pool)
            .await?
        {
            if source == "dgeq" {
                let name: Option<String> = row.get("street_name");
                match name {
                    Some(name) if street_key(&name, code) == key => names.push((source, name)),
                    _ => continue,
                }
            }
            let attributes: Option<String> = row.get("attributes");
            let (lon, lat): (Option<f64>, Option<f64>) = (row.get("lon"), row.get("lat"));
            rows.push(SourceRow {
                source,
                attributes: serde_json::from_str(attributes.as_deref().unwrap_or("[]"))?,
                coordinates: lon.zip(lat).map(|(lon, lat)| [lon, lat]),
            });
        }
    }
    let corrected: Option<String> = sqlx::query_scalar(&format!(
        "SELECT corrected FROM {} WHERE municipality_code = $1 AND rqa_name = $2 LIMIT 1",
        get_full_combined_streets_table()
    ))
    .bind(code)
    .bind(&address.odonyme)
    .fetch_optional(&pool)
    .await?
    .flatten();
    names.dedup();
    let streets = corrected
        .map(|name| ("combined", name))
        .into_iter()
        .chain([("rqa", address.odonyme.clone())])
        .chain(names)
        .filter_map(|(source, name)| {
            let street = parse_street(&name, code).ok()?;
            Some(SourceStreet { source, street })
        })
        .collect();
    Ok(MatchedAddressSources { streets, rows })
}
