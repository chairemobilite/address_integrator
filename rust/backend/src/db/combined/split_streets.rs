//! Combined streets of the sections of a RQRR street in several parts without discriminator: the
//! discriminator was entered by hand and is to propose to the RQRR. A section can also be the RQRR road
//! segments of a street with a wrong discriminator, attached to the OSM street of the right one (see
//! `ValidationData::attach`): its RQRR and RQA names then have the wrong discriminator.

use anyhow::Result;
use sqlx::{PgConnection, Row};
use std::collections::HashMap;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Mark the combined street as a section with a discriminator to propose to the RQRR, made of the RQRR
/// road segments `segment_ids` (`identifiant_unique_reseau_routier`). `proposed_qo`: the discriminator is
/// also to propose to Odonymie Québec, which has the name without it.
pub async fn set_proposed_section(
    combined_street_id: i32,
    segment_ids: &[String],
    proposed_qo: bool,
    conn: &mut PgConnection,
) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {} SET proposed_rqrr_discriminator = true, rqrr_segment_ids = $2, \
         proposed_qo_discriminator = $3 WHERE id = $1",
        get_full_combined_streets_table()
    ))
    .bind(combined_street_id)
    .bind(segment_ids)
    .bind(proposed_qo)
    .execute(conn)
    .await?;
    Ok(())
}

/// Normalized name of the split street of each section of the municipality, by combined street id
pub async fn get_split_streets(municipality_code: i32) -> Result<HashMap<i32, String>> {
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT v.combined_street_id, v.old_normalized FROM {} v JOIN {} c ON c.id = v.combined_street_id \
         WHERE c.municipality_code = $1 AND c.proposed_rqrr_discriminator AND v.old_normalized IS NOT NULL",
        get_full_combined_street_validations_table(),
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| (row.get("combined_street_id"), row.get("old_normalized")))
        .collect())
}

/// Section of a split street (see `set_proposed_section`)
pub struct SplitSection {
    /// Id of its combined street
    pub id: i32,
    /// Normalized name of the split street, without discriminator
    pub split_normalized: String,
    /// `identifiant_unique_reseau_routier` of its RQRR road segments
    pub segment_ids: Vec<String>,
}

/// Section named `normalized` of a split street of the municipality, None when the name is not one: road
/// segments attached to an OSM street (see `ValidationData::attach`) are validated on their own name
pub async fn get_split_section(
    municipality_code: i32,
    normalized: &str,
) -> Result<Option<SplitSection>> {
    let row = sqlx::query(&format!(
        "SELECT c.id, c.rqrr_segment_ids, v.old_normalized FROM {} c JOIN {} v ON v.combined_street_id = c.id \
         WHERE c.municipality_code = $1 AND c.normalized = $2 AND c.proposed_rqrr_discriminator \
         AND v.old_normalized <> c.normalized LIMIT 1",
        get_full_combined_streets_table(),
        get_full_combined_street_validations_table()
    ))
    .bind(municipality_code)
    .bind(normalized)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    Ok(row.map(|row| SplitSection {
        id: row.get("id"),
        split_normalized: row.get("old_normalized"),
        segment_ids: row.get("rqrr_segment_ids"),
    }))
}

/// Take the RQRR road segments `segment_ids` out of the section `combined_street_id`. A section left without
/// road segment is deleted with its validations, as by `delete_split`.
pub async fn remove_section_segments(
    combined_street_id: i32,
    segment_ids: &[String],
    conn: &mut PgConnection,
) -> Result<()> {
    let is_empty: bool = sqlx::query_scalar(&format!(
        "UPDATE {} SET rqrr_segment_ids = ARRAY(\
             SELECT segment_id FROM unnest(rqrr_segment_ids) AS segment_id WHERE segment_id <> ALL($2)\
         ) WHERE id = $1 RETURNING cardinality(rqrr_segment_ids) = 0",
        get_full_combined_streets_table()
    ))
    .bind(combined_street_id)
    .bind(segment_ids)
    .fetch_one(&mut *conn)
    .await?;
    if is_empty {
        for (table, column) in [
            (
                get_full_combined_street_validations_table(),
                "combined_street_id",
            ),
            (get_full_combined_streets_table(), "id"),
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
                .bind(combined_street_id)
                .execute(&mut *conn)
                .await?;
        }
    }
    Ok(())
}

/// Undo the split of the street `normalized` (without discriminator): delete its sections, their
/// validations and their linked property registry features
/// Returns the number of sections deleted
pub async fn delete_split(municipality_code: i32, normalized: &str) -> Result<u64> {
    let result = sqlx::query(&format!(
        r#"
        WITH sections AS (
            SELECT v.combined_street_id AS id FROM {validations} v JOIN {streets} c ON c.id = v.combined_street_id
            WHERE v.municipality_code = $1 AND v.old_normalized = $2 AND c.proposed_rqrr_discriminator
        ), deleted_validations AS (
            DELETE FROM {validations} WHERE combined_street_id IN (SELECT id FROM sections)
        )
        DELETE FROM {streets} WHERE id IN (SELECT id FROM sections)
        "#,
        validations = get_full_combined_street_validations_table(),
        streets = get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .bind(normalized)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(result.rows_affected())
}

/// SQL join of the RQA addresses `alias` to their proposed section (`section`, see `set_proposed_section`): the
/// one of the municipality with their road segment, for the addresses whose RQA street name has no discriminator,
/// or the discriminator of the RQRR name of the section, wrong as in the RQRR (see `rqa_section_name_sql`). An
/// address with another discriminator keeps it: the RQA knows its street better than the section drawn by hand.
///
/// * `alias` - Alias of the RQA addresses table
/// * `code` - SQL expression of the municipality code of the sections, e.g. the `$1` placeholder
pub(crate) fn rqa_section_join_sql(alias: &str, code: &str) -> String {
    format!(
        "LEFT JOIN (SELECT DISTINCT ON (segment_id) segment_id, discriminator, rqrr_name \
         FROM (SELECT unnest(rqrr_segment_ids) AS segment_id, discriminator, rqrr_name FROM {} \
         WHERE municipality_code = {code} AND proposed_rqrr_discriminator) s \
         ORDER BY segment_id, discriminator) section \
         ON section.segment_id = {alias}.identifiant_reseau_routier \
         AND (COALESCE({alias}.discriminant_odonyme, '') = '' \
         OR strpos(section.rqrr_name, ' (' || {alias}.discriminant_odonyme || ')') > 0)",
        get_full_combined_streets_table()
    )
}

/// SQL expression of `name` with the discriminator of a section: without its own discriminator, wherever it is
/// (e.g. before the orientation in `Boulevard Dagenais (Fabreville) Ouest`), followed by `discriminator` in
/// parentheses
fn name_with_discriminator_sql(name: &str, discriminator: &str) -> String {
    format!(r"regexp_replace({name}, ' \([^)]*\)', '') || ' (' || {discriminator} || ')'")
}

/// SQL expression of the street name of the RQA address `alias` in the address validation: its recomposed
/// odonym, with the discriminator of its proposed section in parentheses instead of its own (see
/// `rqa_section_join_sql`), as the RQA writes its own discriminators at the end of a name (e.g.
/// `Chemin Central (Cap-aux-Meules)`). The sections of a split street share their RQA name: with it, an address
/// is on its own section, as its OSM address is by the `official_name` of its street.
pub(crate) fn rqa_section_name_sql(alias: &str) -> String {
    format!(
        "CASE WHEN section.discriminator IS NULL THEN {alias}.odonyme_recompose_normal ELSE {} END",
        name_with_discriminator_sql(
            &format!("{alias}.odonyme_recompose_normal"),
            "section.discriminator"
        )
    )
}

/// SQL expression of the name `column` (`rqa_name` or `rqrr_name`) of the combined street `alias` in the address
/// validation: with its discriminator in parentheses for a proposed section whose name has none or another one,
/// as the name of its RQA addresses (see `rqa_section_name_sql`)
pub(crate) fn section_name_sql(alias: &str, column: &str) -> String {
    format!(
        "CASE WHEN {alias}.proposed_rqrr_discriminator \
         AND {alias}.{column} NOT LIKE '% (' || {alias}.discriminator || ')' \
         THEN {} ELSE {alias}.{column} END",
        name_with_discriminator_sql(
            &format!("{alias}.{column}"),
            &format!("{alias}.discriminator")
        )
    )
}
