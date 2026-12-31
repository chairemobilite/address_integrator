use anyhow::{ensure, Result};
use shared::types::CombinedStreet;
use sqlx::postgres::{PgArguments, PgConnection};
use sqlx::query::Query;
use sqlx::Postgres;
use sqlx::Row;

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;
use crate::utils::street_names::street_language;

/// Columns selected for a full `CombinedStreet` (matching its `FromRow` fields)
const COMBINED_STREET_COLUMNS: &str = r#"
    id, uuid::TEXT AS uuid, municipality_code, borough_code, corrected,
    normalized, generic, generic_normalized, specific, specific_normalized,
    determinant, determinant_normalized, orientation, orientation_normalized,
    discriminator, discriminator_normalized,
    postal_full_name, sign_name, postal_municipality_name, alt_names,
    is_number, "number", number_suffix, pr_name,
    osm_name, rqa_name, oda_name,
    qo_name, dgeq_odonym_no_sequence, is_in_pr,
    is_in_qo, is_in_osm, is_in_oda, is_in_dgeq,
    is_in_rqa, note,
    is_ignored, ignored_reason, is_errored, error_reason, is_missing_discriminator,
    rqrr_name, is_in_rqrr, language
"#;

/// SELECT list of a full `CombinedStreet`
///
/// * `prefix` - Table alias with its dot (`"s."`), or `""` without alias
fn combined_street_columns(prefix: &str) -> String {
    COMBINED_STREET_COLUMNS
        .split(',')
        .map(|column| format!("{prefix}{}", column.trim()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// How updating an existing combined street sets a column
#[derive(Clone, Copy)]
enum OnUpdate {
    /// Set at the insert only: the municipality and the normalized name identify the street
    Never,
    /// The new value, or the saved one when the new value is null
    Coalesce,
    /// True once true: a source having the street stays a source of it
    KeepTrue,
    /// The saved value, or the new one when none is saved: a value edited by hand stays
    KeepSaved,
}

use OnUpdate::{Coalesce, KeepSaved, KeepTrue, Never};

/// Columns written by the insert and the update, in the order of the values of [`bind_street`]
const WRITTEN_COLUMNS: &[(&str, OnUpdate)] = &[
    ("municipality_code", Never),
    ("borough_code", Coalesce),
    ("corrected", Coalesce),
    ("normalized", Never),
    ("generic", Coalesce),
    ("generic_normalized", Coalesce),
    ("specific", Coalesce),
    ("specific_normalized", Coalesce),
    ("determinant", Coalesce),
    ("determinant_normalized", Coalesce),
    ("orientation", Coalesce),
    ("orientation_normalized", Coalesce),
    ("discriminator", Coalesce),
    ("discriminator_normalized", Coalesce),
    ("postal_full_name", Coalesce),
    ("sign_name", Coalesce),
    ("postal_municipality_name", Coalesce),
    ("alt_names", Coalesce),
    ("is_number", Coalesce),
    (r#""number""#, Coalesce),
    ("number_suffix", Coalesce),
    ("pr_name", Coalesce),
    ("osm_name", Coalesce),
    ("rqa_name", Coalesce),
    ("oda_name", Coalesce),
    ("qo_name", Coalesce),
    ("dgeq_odonym_no_sequence", Coalesce),
    ("is_in_pr", KeepTrue),
    ("is_in_qo", KeepTrue),
    ("is_in_osm", KeepTrue),
    ("is_in_oda", KeepTrue),
    ("is_in_dgeq", KeepTrue),
    ("is_in_rqa", KeepTrue),
    ("note", Coalesce),
    ("is_ignored", Coalesce),
    ("ignored_reason", Coalesce),
    ("is_errored", Coalesce),
    ("error_reason", Coalesce),
    ("is_missing_discriminator", Coalesce),
    ("rqrr_name", Coalesce),
    ("is_in_rqrr", KeepTrue),
    // The normalized name of a street does not change: its language computed from it neither
    ("language", KeepSaved),
];

/// Bind the values of the written columns of a combined street, in the order of [`WRITTEN_COLUMNS`]; without
/// language, the one of its normalized name (see `street_language`)
fn bind_street<'q>(
    query: Query<'q, Postgres, PgArguments>,
    street: &'q CombinedStreet,
) -> Query<'q, Postgres, PgArguments> {
    query
        .bind(street.municipality_code)
        .bind(&street.borough_code)
        .bind(&street.corrected)
        .bind(&street.normalized)
        .bind(&street.generic)
        .bind(&street.generic_normalized)
        .bind(&street.specific)
        .bind(&street.specific_normalized)
        .bind(&street.determinant)
        .bind(&street.determinant_normalized)
        .bind(&street.orientation)
        .bind(&street.orientation_normalized)
        .bind(&street.discriminator)
        .bind(&street.discriminator_normalized)
        .bind(&street.postal_full_name)
        .bind(&street.sign_name)
        .bind(&street.postal_municipality_name)
        .bind(street.alt_names.as_deref())
        .bind(street.is_number)
        .bind(street.number)
        .bind(&street.number_suffix)
        .bind(&street.pr_name)
        .bind(&street.osm_name)
        .bind(&street.rqa_name)
        .bind(&street.oda_name)
        .bind(&street.qo_name)
        .bind(street.dgeq_odonym_no_sequence)
        .bind(street.is_in_pr)
        .bind(street.is_in_qo)
        .bind(street.is_in_osm)
        .bind(street.is_in_oda)
        .bind(street.is_in_dgeq)
        .bind(street.is_in_rqa)
        .bind(&street.note)
        .bind(street.is_ignored)
        .bind(&street.ignored_reason)
        .bind(street.is_errored)
        .bind(&street.error_reason)
        .bind(street.is_missing_discriminator)
        .bind(&street.rqrr_name)
        .bind(street.is_in_rqrr)
        .bind(
            street
                .language
                .clone()
                .unwrap_or_else(|| street_language(&street.normalized).to_string()),
        )
}

/// INSERT of a combined street into `table`, returning its id
fn insert_sql(table: &str) -> String {
    let columns: Vec<&str> = WRITTEN_COLUMNS.iter().map(|(column, _)| *column).collect();
    let values: Vec<String> = (1..=columns.len()).map(|i| format!("${i}")).collect();
    format!(
        "INSERT INTO {table} ({}) VALUES ({}) RETURNING id",
        columns.join(", "),
        values.join(", ")
    )
}

/// UPDATE of the combined street of id `$n + 1` in `table`, `n` being the number of written columns
/// (their values are bound first, as for the insert)
fn update_sql(table: &str) -> String {
    let assignments: Vec<String> = WRITTEN_COLUMNS
        .iter()
        .enumerate()
        .filter_map(|(i, (column, on_update))| {
            let value = format!("${}", i + 1);
            match on_update {
                Never => None,
                Coalesce => Some(format!("{column} = COALESCE({value}, {column})")),
                KeepTrue => Some(format!(
                    "{column} = CASE WHEN {value} THEN TRUE ELSE {column} END"
                )),
                KeepSaved => Some(format!("{column} = COALESCE({column}, {value})")),
            }
        })
        .collect();
    format!(
        "UPDATE {table} SET {} WHERE id = ${}",
        // One assignment per line, the values having commas (COALESCE)
        assignments.join(",\n"),
        WRITTEN_COLUMNS.len() + 1
    )
}

/// Insert a new combined street record into the database
pub async fn insert_combined(street: &CombinedStreet, conn: &mut PgConnection) -> Result<i32> {
    let query = insert_sql(&get_full_combined_streets_table());
    let record = bind_street(sqlx::query(&query), street)
        .fetch_one(conn)
        .await?;
    Ok(record.get("id"))
}

/// Get all combined streets for a specific municipality
pub async fn get_combined_streets_by_municipality(
    municipality_code: i32,
) -> Result<Vec<CombinedStreet>> {
    let pool = get_shared_pool().await;
    let table = get_full_combined_streets_table();

    let query = format!(
        r#"
        SELECT {}
        FROM {}
        WHERE municipality_code = $1
        ORDER BY normalized
        "#,
        combined_street_columns(""),
        table
    );

    let streets = sqlx::query_as::<_, CombinedStreet>(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    Ok(streets)
}

/// Insert or update a combined street record
pub async fn upsert_combined(street: &CombinedStreet) -> Result<(i32, &'static str)> {
    let mut conn = get_shared_pool().await.acquire().await?;
    upsert_combined_with_connection(street, &mut conn).await
}

/// Whether a street name has parentheses elsewhere than around its discriminator, last in the name: a
/// discriminator added to a name that already has one, e.g. `Boulevard Dagenais Ouest (Vimont) (Fabreville)`,
/// or parentheses in the name itself
fn has_other_parentheses(name: &str) -> bool {
    let discriminated = name
        .strip_suffix(')')
        .and_then(|name| name.rsplit_once(" ("));
    let without_discriminator = match discriminated {
        Some((base, discriminator)) if !discriminator.is_empty() => base,
        _ => name,
    };
    without_discriminator.contains(['(', ')'])
}

/// Insert or update a combined street record on the given connection (or transaction). The parentheses
/// separate the discriminator from the name: a street with other parentheses in its name (see
/// `has_other_parentheses`), or with parentheses and no discriminator, is refused, as by the check constraint
/// of the table, unless it is an ignored or errored name, kept as in its source.
pub async fn upsert_combined_with_connection(
    street: &CombinedStreet,
    conn: &mut PgConnection,
) -> Result<(i32, &'static str)> {
    let names = [Some(&street.normalized), street.corrected.as_ref()];
    let has_wrong_parentheses = names.into_iter().flatten().any(|name| {
        has_other_parentheses(name) || (name.contains('(') && street.discriminator.is_none())
    });
    ensure!(
        street.is_ignored || street.is_errored || !has_wrong_parentheses,
        "Parentheses are only for the discriminator of a street name, last in the name: {}",
        street.corrected.as_ref().unwrap_or(&street.normalized)
    );
    let table = get_full_combined_streets_table();

    // Check if street already exists for this municipality and normalized name
    let check_query = format!(
        r#"
        SELECT id FROM {}
        WHERE municipality_code = $1 AND normalized = $2
        LIMIT 1
        "#,
        table
    );

    let maybe_existing = sqlx::query(&check_query)
        .bind(street.municipality_code)
        .bind(&street.normalized)
        .fetch_optional(&mut *conn)
        .await?;

    if let Some(row) = maybe_existing {
        // Street exists, update it
        let id: i32 = row.get("id");
        let query = update_sql(&table);
        bind_street(sqlx::query(&query), street)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        Ok((id, "update"))
    } else {
        // Street doesn't exist, insert new
        let id = insert_combined(street, conn).await?;
        Ok((id, "insert"))
    }
}

/// Replace the sources of a saved combined street and their names by those of `street`, with the same id. Unlike
/// `upsert_combined_with_connection`, which only adds sources, those `street` is not in are removed.
pub async fn replace_sources(street: &CombinedStreet, conn: &mut PgConnection) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {} SET is_in_pr = $2, pr_name = $3, is_in_osm = $4, osm_name = $5, is_in_rqa = $6, rqa_name = $7, \
         is_in_oda = $8, oda_name = $9, is_in_qo = $10, qo_name = $11, is_in_dgeq = $12, \
         dgeq_odonym_no_sequence = $13, is_in_rqrr = $14, rqrr_name = $15 WHERE id = $1",
        get_full_combined_streets_table()
    ))
    .bind(street.id)
    .bind(street.is_in_pr)
    .bind(&street.pr_name)
    .bind(street.is_in_osm)
    .bind(&street.osm_name)
    .bind(street.is_in_rqa)
    .bind(&street.rqa_name)
    .bind(street.is_in_oda)
    .bind(&street.oda_name)
    .bind(street.is_in_qo)
    .bind(&street.qo_name)
    .bind(street.is_in_dgeq)
    .bind(street.dgeq_odonym_no_sequence)
    .bind(street.is_in_rqrr)
    .bind(&street.rqrr_name)
    .execute(conn)
    .await?;
    Ok(())
}

/// Delete the combined streets of the municipality saved automatically with `details` (perfect
/// matches) for these old normalized names, unless they also have another validation
/// Returns the number of combined streets deleted
pub async fn delete_automatic_combined(
    municipality_code: i32,
    old_normalizeds: &[String],
    details: &str,
) -> Result<u64> {
    let query = format!(
        r#"
        WITH deleted AS (
            DELETE FROM {validations}
            WHERE municipality_code = $1 AND old_normalized IN (SELECT unnest($2::text[])) AND action_details = $3
            RETURNING combined_street_id
        )
        DELETE FROM {streets} s
        WHERE s.id IN (SELECT combined_street_id FROM deleted)
            AND NOT EXISTS (
                SELECT 1 FROM {validations} v
                WHERE v.combined_street_id = s.id AND v.action_details IS DISTINCT FROM $3
            )
        "#,
        validations = get_full_combined_street_validations_table(),
        streets = get_full_combined_streets_table(),
    );
    let result = sqlx::query(&query)
        .bind(municipality_code)
        .bind(old_normalizeds)
        .bind(details)
        .execute(&get_shared_pool().await)
        .await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_other_parentheses() {
        let cases = [
            ("Boulevard Dagenais Ouest", false),
            ("Boulevard Dagenais Ouest (Vimont)", false),
            ("Boulevard Dagenais (Fabreville) Ouest", true),
            ("Boulevard Dagenais Ouest (Vimont) (Fabreville)", true),
            ("Boulevard Dagenais Ouest (Vimont (Est))", true),
            ("Boulevard Dagenais Ouest ()", true),
            ("Boulevard Dagenais Ouest (Vimont", true),
            ("Boulevard Dagenais Ouest) (Vimont)", true),
        ];
        for (name, expected) in cases {
            assert_eq!(has_other_parentheses(name), expected, "{name}");
        }
    }

    #[test]
    fn test_combined_street_columns() {
        let cases = [
            ("", "id", "uuid::TEXT AS uuid", "language"),
            ("s.", "s.id", "s.uuid::TEXT AS uuid", "s.language"),
        ];
        for (prefix, first, second, last) in cases {
            let columns = combined_street_columns(prefix);
            let columns: Vec<&str> = columns.split(", ").collect();
            assert_eq!(columns.len(), 44, "prefix {prefix:?}");
            assert_eq!(columns[0], first, "prefix {prefix:?}");
            assert_eq!(columns[1], second, "prefix {prefix:?}");
            assert_eq!(columns[43], last, "prefix {prefix:?}");
        }
    }

    #[test]
    fn test_insert_sql() {
        let sql = insert_sql("t");
        assert!(sql.starts_with("INSERT INTO t (municipality_code, borough_code, corrected, "));
        assert!(sql.ends_with(", $41, $42) RETURNING id"), "{sql}");
    }

    #[test]
    fn test_update_sql() {
        let sql = update_sql("t");
        let (set, filter) = sql
            .strip_prefix("UPDATE t SET ")
            .and_then(|rest| rest.split_once(" WHERE "))
            .unwrap();
        assert_eq!(filter, "id = $43");
        let assignments: Vec<&str> = set.split(",\n").collect();
        // (assignment, expected in the update): the key of the street is never updated
        let cases = [
            ("corrected = COALESCE($3, corrected)", true),
            (r#""number" = COALESCE($20, "number")"#, true),
            ("is_in_pr = CASE WHEN $28 THEN TRUE ELSE is_in_pr END", true),
            (
                "is_in_rqrr = CASE WHEN $41 THEN TRUE ELSE is_in_rqrr END",
                true,
            ),
            ("language = COALESCE(language, $42)", true),
            ("municipality_code = COALESCE($1, municipality_code)", false),
            ("normalized = COALESCE($4, normalized)", false),
        ];
        for (assignment, expected) in cases {
            assert_eq!(assignments.contains(&assignment), expected, "{assignment}");
        }
        assert_eq!(assignments.len(), WRITTEN_COLUMNS.len() - 2);
    }
}
