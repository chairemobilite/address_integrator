//! Number of addresses of the combined street of a selected RQRR road segment or OSM street in each
//! source, using the source names saved in the combined street.

use anyhow::Result;
use serde::Serialize;
use sqlx::{PgPool, Row};

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::dgeq::connection::get_full_dgeq_street_names_view;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_pr_street_names_view;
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
    let pool = get_shared_pool(None).await;
    let combined_query = format!(
        "SELECT pr_name, rqa_name, oda_name, dgeq_odonym_no_sequence FROM {} \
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
        });
    }
    Ok(counts)
}
