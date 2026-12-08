//! Property registry units on a street in sections that could not be linked automatically to a section
//! (see `source_links`), with their addresses, their candidate sections and the addresses with the same
//! civic number on the same street in the other sources, for the address validation.

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;

use crate::db::combined::connection::{
    get_full_combined_streets_table, get_full_dgeq_addresses_view,
};
use crate::db::combined::source_links::{get_doubtful_links, LinkSource};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use crate::db::rqa::corrected_units::{shown_suffix_sql, unit_sql};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Address elements of a source address
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AddressElements {
    /// `pr`, `rqa`, `dgeq` or `osm`
    pub source: &'static str,
    pub civic_number: Option<String>,
    pub civic_suffix: Option<String>,
    pub unit: Option<String>,
    pub postal_code: Option<String>,
    pub street_name: Option<String>,
    /// Distance to the property registry unit, in meters, when the source has a geometry
    pub distance_m: Option<f64>,
}

/// Section (combined street) a doubtful unit could be linked to
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateSection {
    pub id: i32,
    pub corrected: Option<String>,
    pub normalized: String,
    pub distance_m: f64,
}

/// Property registry unit that could not be linked automatically to a section
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubtfulAddress {
    pub id_provinc: String,
    pub street_name: String,
    /// Addresses of the unit in the property registry
    pub addresses: Vec<AddressElements>,
    /// Nearest first
    pub sections: Vec<CandidateSection>,
}

fn address_row(source: &'static str, row: &sqlx::postgres::PgRow) -> AddressElements {
    AddressElements {
        source,
        civic_number: row.get("civic_number"),
        civic_suffix: row.get("civic_suffix"),
        unit: row.get("unit"),
        postal_code: row.get("postal_code"),
        street_name: row.get("street_name"),
        distance_m: row.get("distance_m"),
    }
}

/// Doubtful property registry units of the municipality, with their addresses and candidate sections
pub async fn get_doubtful_addresses(municipality_code: i32) -> Result<Vec<DoubtfulAddress>> {
    let pool = get_shared_pool().await;
    let links = get_doubtful_links(municipality_code, LinkSource::Pr).await?;
    let mut doubtful = Vec::with_capacity(links.len());
    for link in links {
        let addresses = sqlx::query(&format!(
            "SELECT address_civic_number_start::text AS civic_number, \
             address_civic_letter_start AS civic_suffix, address_app_number AS unit, postal_code, \
             address_street_name AS street_name, NULL::float8 AS distance_m \
             FROM {} WHERE id_provinc = $1 \
             ORDER BY address_civic_number_start, address_app_number",
            get_full_pr_addresses_table()
        ))
        .bind(&link.source_id)
        .fetch_all(&pool)
        .await?
        .iter()
        .map(|row| address_row("pr", row))
        .collect();
        let ids: Vec<i32> = link.distances.iter().map(|(id, _)| *id).collect();
        let names: Vec<(i32, Option<String>, String)> = sqlx::query_as(&format!(
            "SELECT id, corrected, normalized FROM {} WHERE id = ANY($1)",
            get_full_combined_streets_table()
        ))
        .bind(&ids)
        .fetch_all(&pool)
        .await?;
        let sections = link
            .distances
            .iter()
            .filter_map(|&(id, distance_m)| {
                let (_, corrected, normalized) = names.iter().find(|(n, ..)| *n == id)?;
                Some(CandidateSection {
                    id,
                    corrected: corrected.clone(),
                    normalized: normalized.clone(),
                    distance_m,
                })
            })
            .collect();
        doubtful.push(DoubtfulAddress {
            id_provinc: link.source_id,
            street_name: link.source_street_name,
            addresses,
            sections,
        });
    }
    Ok(doubtful)
}

/// RQA, DGEQ and OSM addresses of the municipality with a civic number of the property registry unit
/// `id_provinc`, on a street with the same key as `street_name` (the discriminator of the source is ignored)
pub async fn get_related_addresses(
    municipality_code: i32,
    id_provinc: &str,
    street_name: &str,
) -> Result<Vec<AddressElements>> {
    let pool = get_shared_pool().await;
    // Distance in Québec Lambert (EPSG:32198), in meters, to the unit `$2`
    let distance = |geog: &str| {
        format!(
            "(SELECT ST_Distance(ST_Transform({geog}::geometry, 32198), \
             ST_Transform(p.geog::geometry, 32198)) FROM {} p WHERE p.id_provinc = $2)",
            get_full_property_registry_table()
        )
    };
    let civic_numbers = format!(
        "(SELECT address_civic_number_start FROM {} WHERE id_provinc = $2)",
        get_full_pr_addresses_table()
    );
    let queries = [
        (
            "rqa",
            format!(
                "SELECT DISTINCT numero_municipal::text AS civic_number, \
                 {suffix} AS civic_suffix, \
                 NULLIF(CONCAT_WS(' ', type_unite, {unit}), '') AS unit, code_postal AS postal_code, \
                 odonyme_recompose_normal AS street_name, {distance} AS distance_m \
                 FROM {table} a WHERE municipality_code = $1 AND NOT {ended} \
                 AND numero_municipal IN {civic_numbers}",
                ended = is_ended_sql("date_fin"),
                suffix = shown_suffix_sql("a"),
                unit = unit_sql("a"),
                distance = distance("a.geog"),
                table = get_full_rqa_table()
            ),
        ),
        (
            "dgeq",
            format!(
                "SELECT DISTINCT civic_number::text, civic_number_suffix AS civic_suffix, \
                 CONCAT(unit_number, unit_number_suffix) AS unit, postal_code, \
                 dgeq_odonym_street_name AS street_name, NULL::float8 AS distance_m \
                 FROM {} WHERE municipality_code = $1 AND civic_number IN {civic_numbers}",
                get_full_dgeq_addresses_view()
            ),
        ),
        (
            "osm",
            format!(
                "SELECT DISTINCT housenumber AS civic_number, NULL::text AS civic_suffix, unit, \
                 postcode AS postal_code, street AS street_name, {} AS distance_m \
                 FROM {} a WHERE municipality_code = $1 \
                 AND substring(housenumber, '^[0-9]+')::int IN {civic_numbers}",
                distance("a.geog"),
                get_full_osm_addresses_table()
            ),
        ),
    ];
    let key = street_key(street_name, municipality_code);
    let mut related = Vec::new();
    for (source, query) in queries {
        for row in sqlx::query(&query)
            .bind(municipality_code)
            .bind(id_provinc)
            .fetch_all(&pool)
            .await?
        {
            let address = address_row(source, &row);
            let base = address
                .street_name
                .as_deref()
                .and_then(|name| name.split(" (").next())
                .unwrap_or_default();
            if street_key(base, municipality_code) == key {
                related.push(address);
            }
        }
    }
    Ok(related)
}
