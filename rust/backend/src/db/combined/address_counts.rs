//! Number of addresses of the combined street of a selected RQRR road segment or OSM street in each
//! source, using the source names saved in the combined street.

use anyhow::Result;
use serde::Serialize;
use sqlx::{PgPool, Row};
use std::collections::HashMap;

use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
};
use crate::db::dgeq::connection::get_full_dgeq_street_names_view;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
};
use crate::db::property_registry::matched_names::get_pr_names_by_key;
use crate::db::rqa::connection::get_full_street_names_view as get_full_rqa_street_names_view;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::{selected_street_names, StreetSource};
use crate::db::stat_can_oda::connection::get_full_oda_street_names_view;

/// Address counts of a street name of the selected street, `None` when the combined street has no name
/// in the source (not matched: unknown, not 0)
#[derive(Debug, Serialize)]
pub struct AddressCounts {
    pub name: String,
    /// Whether the name has a combined street
    pub combined: bool,
    pub dgeq: Option<i64>,
    /// Property registry units
    pub pr: Option<i64>,
    pub rqa: Option<i64>,
    pub oda: Option<i64>,
    /// Name of the combined street in Odonymie Québec and in OSM, sources without addresses to count: none
    /// when the combined street is not in the source
    pub qo_name: Option<String>,
    pub osm_name: Option<String>,
}

/// Number of addresses in a source street names view, 0 when the name is not in the view
async fn count(pool: &PgPool, query: &str, code: i32, name: Option<String>) -> Result<Option<i64>> {
    let Some(name) = name else {
        return Ok(None);
    };
    let row = sqlx::query(query)
        .bind(code)
        .bind(name)
        .fetch_optional(pool)
        .await?;
    Ok(Some(row.map_or(0, |row| row.get(0))))
}

/// Address counts of each street name of a RQRR road segment or an OSM street (see `AddressCounts`)
pub async fn get_address_counts(source: StreetSource, id: i32) -> Result<Vec<AddressCounts>> {
    let pool = get_shared_pool().await;
    let combined_query = format!(
        "SELECT pr_name, rqa_name, oda_name, dgeq_odonym_no_sequence, qo_name, osm_name FROM {} \
         WHERE municipality_code = $1 AND normalized = $2",
        get_full_combined_streets_table()
    );
    let pr_query = format!(
        "SELECT cardinality(id_provincs)::bigint FROM {} WHERE municipality_code = $1 AND street_name = $2",
        get_full_pr_street_names_view()
    );
    let rqa_query = format!(
        "SELECT address_count::bigint FROM {} WHERE municipality_code = $1 AND street_name = $2",
        get_full_rqa_street_names_view()
    );
    let oda_query = format!(
        "SELECT cardinality(address_ids)::bigint FROM {} WHERE municipality_code = $1 AND street_name = $2",
        get_full_oda_street_names_view()
    );
    let dgeq_query = format!(
        "SELECT address_count::bigint FROM {} WHERE dgeq_odonym_no_sequence = $1",
        get_full_dgeq_street_names_view()
    );

    let mut counts = Vec::new();
    for (name, code) in selected_street_names(source, id).await? {
        let combined = sqlx::query(&combined_query)
            .bind(code)
            .bind(street_key(&name, code))
            .fetch_optional(&pool)
            .await?;
        let Some(combined) = combined else {
            counts.push(AddressCounts {
                name,
                combined: false,
                dgeq: None,
                pr: None,
                rqa: None,
                oda: None,
                qo_name: None,
                osm_name: None,
            });
            continue;
        };
        let dgeq = match combined.get::<Option<i32>, _>("dgeq_odonym_no_sequence") {
            Some(sequence) => Some(
                sqlx::query(&dgeq_query)
                    .bind(sequence)
                    .fetch_optional(&pool)
                    .await?
                    .map_or(0, |row| row.get(0)),
            ),
            None => None,
        };
        counts.push(AddressCounts {
            name,
            combined: true,
            dgeq,
            pr: count(&pool, &pr_query, code, combined.get("pr_name")).await?,
            rqa: count(&pool, &rqa_query, code, combined.get("rqa_name")).await?,
            oda: count(&pool, &oda_query, code, combined.get("oda_name")).await?,
            qo_name: combined.get("qo_name"),
            osm_name: combined.get("osm_name"),
        });
    }
    Ok(counts)
}

/// Number of addresses of a street key in each source, OSM having no address yet (entrances only)
#[derive(Debug, Serialize)]
pub struct KeyAddressCounts {
    pub rqa: i64,
    /// Property registry units with a civic number
    pub pr_civic: i64,
    /// Property registry units without civic number, e.g. vacant lots
    pub pr_no_civic: i64,
    pub dgeq: i64,
    /// Whether `dgeq` counts all the sections of the street: DGEQ has neither discriminator nor
    /// geometry to link its addresses to one section
    pub dgeq_all_sections: bool,
}

/// Number of addresses of each street key (see `street_key`) of a source street names view
async fn count_by_key(pool: &PgPool, view: String, code: i32) -> Result<HashMap<String, i64>> {
    let rows = sqlx::query(&format!(
        "SELECT street_name, address_count::bigint FROM {view} WHERE municipality_code = $1"
    ))
    .bind(code)
    .fetch_all(pool)
    .await?;
    let mut counts = HashMap::new();
    for row in rows {
        *counts
            .entry(street_key(&row.get::<String, _>(0), code))
            .or_default() += row.get::<i64, _>(1);
    }
    Ok(counts)
}

/// Street names of a municipality in the sources with addresses, read once to count the addresses of
/// several of its streets (see `count`)
pub struct AddressCountSources {
    municipality_code: i32,
    /// Number of RQA addresses by street key
    rqa: HashMap<String, i64>,
    /// Number of DGEQ addresses by street key
    dgeq: HashMap<String, i64>,
    /// See `get_pr_names_by_key`
    pr_names_by_key: HashMap<String, Vec<String>>,
}

impl AddressCountSources {
    pub async fn load(municipality_code: i32) -> Result<Self> {
        let pool = get_shared_pool().await;
        Ok(Self {
            municipality_code,
            rqa: count_by_key(&pool, get_full_rqa_street_names_view(), municipality_code).await?,
            dgeq: count_by_key(&pool, get_full_dgeq_street_names_view(), municipality_code).await?,
            pr_names_by_key: get_pr_names_by_key(municipality_code).await?,
        })
    }

    /// Address counts of the street with the key (see `street_key`) in the municipality, e.g. to tell an
    /// old name of a street in DGEQ only (no address) from a street to investigate. The property registry
    /// names follow the street validation matches (see `get_pr_names_by_key`), and each unit counts once:
    /// for a street in sections, only the units linked to this section (see `source_links`), the doubtful
    /// units counting for none. DGEQ has no discriminator: a section counts all the addresses of its name
    /// (`dgeq_all_sections`). A street not in the property registry or DGEQ (`with_pr`, `with_dgeq`) has no
    /// address there, e.g. an Odonymie Québec name with a former discriminator, or without the
    /// discriminator of the RQRR sections having its addresses.
    pub async fn count(
        &self,
        key: &str,
        with_pr: bool,
        with_dgeq: bool,
    ) -> Result<KeyAddressCounts> {
        let municipality_code = self.municipality_code;
        let base = key.split_once(" (").map(|(base, _)| base);
        let pool = get_shared_pool().await;
        let count_of =
            |counts: &HashMap<String, i64>, key: &str| counts.get(key).copied().unwrap_or(0);
        let rqa = count_of(&self.rqa, key);
        let mut dgeq = 0;
        if with_dgeq {
            dgeq = count_of(&self.dgeq, key);
        }
        let dgeq_all_sections = dgeq == 0 && with_dgeq && base.is_some();
        if let (true, Some(base)) = (dgeq_all_sections, base) {
            dgeq = count_of(&self.dgeq, base);
        }

        let pr_names = self
            .pr_names_by_key
            .get(key)
            .or_else(|| self.pr_names_by_key.get(base?))
            .filter(|_| with_pr)
            .cloned()
            .unwrap_or_default();
        let in_sections: bool = sqlx::query_scalar(&format!(
            "SELECT count(*) > 1 FROM {} WHERE municipality_code = $1 \
             AND (normalized = $2 OR starts_with(normalized, $2 || ' ('))",
            get_full_combined_streets_table()
        ))
        .bind(municipality_code)
        .bind(base.unwrap_or(key))
        .fetch_one(&pool)
        .await?;
        let pr_query = format!(
            r#"
            SELECT
                count(DISTINCT u.id_provinc) FILTER (WHERE civic.id_provinc IS NOT NULL),
                count(DISTINCT u.id_provinc) FILTER (WHERE civic.id_provinc IS NULL)
            FROM {names} v
            CROSS JOIN LATERAL unnest(v.id_provincs) AS u(id_provinc)
            LEFT JOIN LATERAL (
                SELECT a.id_provinc FROM {addresses} a
                WHERE a.id_provinc = u.id_provinc AND a.address_civic_number_start > 0 LIMIT 1
            ) civic ON true
            WHERE v.municipality_code = $1 AND v.street_name = ANY($2) AND (NOT $3 OR EXISTS (
                SELECT 1 FROM {links} l JOIN {combined} c ON c.id = l.combined_street_id
                WHERE l.source = 'pr' AND l.source_id = u.id_provinc AND l.source_street_name = v.street_name
                    AND c.normalized = $4
            ))
            "#,
            names = get_full_pr_street_names_view(),
            addresses = get_full_pr_addresses_table(),
            links = get_full_combined_street_source_links_table(),
            combined = get_full_combined_streets_table(),
        );
        let pr = sqlx::query(&pr_query)
            .bind(municipality_code)
            .bind(&pr_names)
            .bind(in_sections)
            .bind(key)
            .fetch_one(&pool)
            .await?;
        Ok(KeyAddressCounts {
            rqa,
            pr_civic: pr.get(0),
            pr_no_civic: pr.get(1),
            dgeq,
            dgeq_all_sections,
        })
    }
}

/// Address counts of the street with the key in the municipality (see `AddressCountSources::count`)
pub async fn get_address_counts_by_key(
    municipality_code: i32,
    key: &str,
    with_pr: bool,
    with_dgeq: bool,
) -> Result<KeyAddressCounts> {
    AddressCountSources::load(municipality_code)
        .await?
        .count(key, with_pr, with_dgeq)
        .await
}
