//! Counts of the addresses and units of the RQA in a municipality.

use anyhow::Result;
use sqlx::PgExecutor;

use crate::db::combined::split_streets::{rqa_section_join_sql, rqa_section_name_sql};
use crate::db::end_dates::is_ended_sql;
use crate::db::rqa::connection::get_full_addresses_table;
use crate::db::rqa::corrected_units::{civic_suffix_sql, unit_sql};

/// Counts of the current RQA addresses of a municipality, see `get_unit_counts`
#[derive(Debug, Default, PartialEq, sqlx::FromRow)]
pub struct RqaUnitCounts {
    /// Addresses: distinct civic numbers, with their civic suffix, on a street
    pub addresses: i64,
    /// Addresses with at least one unit
    pub with_units: i64,
    /// Distinct units of these addresses
    pub units: i64,
    /// Addresses with units which the RQA also has without unit
    pub also_without_unit: i64,
}

/// Counts of the current RQA addresses of a municipality and of their units, combined or not. The street names are
/// those of the address validation (see `rqa_section_name_sql`), and a civic suffix which is a unit counts as one (see
/// `unit_sql`).
///
/// * `municipality_code` - Municipality of the addresses
pub async fn get_unit_counts(
    municipality_code: i32,
    executor: impl PgExecutor<'_>,
) -> Result<RqaUnitCounts> {
    let counts = sqlx::query_as(&format!(
        "WITH addresses AS ( \
             SELECT count(DISTINCT {unit}) AS units, bool_or({unit} IS NULL) AS without_unit \
             FROM {table} a {section} \
             WHERE a.municipality_code = $1 AND NOT {ended} AND a.numero_municipal IS NOT NULL \
             AND a.odonyme_recompose_normal IS NOT NULL \
             GROUP BY {name}, a.numero_municipal, upper({suffix}) \
         ) \
         SELECT count(*) AS addresses, count(*) FILTER (WHERE units > 0) AS with_units, \
         COALESCE(sum(units), 0)::bigint AS units, \
         count(*) FILTER (WHERE units > 0 AND without_unit) AS also_without_unit FROM addresses",
        unit = unit_sql("a"),
        table = get_full_addresses_table(),
        section = rqa_section_join_sql("a", "$1"),
        ended = is_ended_sql("a.date_fin"),
        name = rqa_section_name_sql("a"),
        suffix = civic_suffix_sql("a"),
    ))
    .bind(municipality_code)
    .fetch_one(executor)
    .await?;
    Ok(counts)
}
