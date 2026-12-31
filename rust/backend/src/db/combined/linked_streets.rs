//! Streets replaced by another street, added as its alternate name or corrected by hand by the user (see
//! `ValidationData::link` and `ValidationData::edit`), and the undo of these actions.

use anyhow::Result;
use serde::Serialize;
use sqlx::{PgConnection, Row};

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Validation actions linking a street to another name
const LINK_ACTIONS: [&str; 3] = ["replace", "add_alternate", "edit"];

/// `action_details` prefix of the street created as target of a link (see `ValidationData::link`)
pub(crate) const BASE_DETAILS_PREFIX: &str = "Created as base street for";

/// Street linked to another name by the user
#[derive(Debug, Serialize)]
pub struct LinkedStreet {
    /// Normalized name of the linked street
    pub normalized: String,
    /// `replace`, `add_alternate` or `edit`
    pub action: String,
    /// Names of the linked street and of its target (or its correction), from the `action_details`
    pub name: String,
    pub target: String,
    /// Combined street of the target (or of the correction)
    pub combined_street_id: Option<i32>,
}

/// Names of the street and of its target in the `action_details` of a link, e.g.
/// `User selected replacement: Rue Marconi -> Chemin Marconi`
fn linked_names(details: &str) -> Option<(String, String)> {
    let (_, names) = details.split_once(": ")?;
    let (name, target) = names.rsplit_once(" -> ")?;
    Some((name.to_string(), target.to_string()))
}

/// Streets of the municipality linked to another name by the user, sorted by name
pub async fn get_linked_streets(municipality_code: i32) -> Result<Vec<LinkedStreet>> {
    let rows = sqlx::query(&format!(
        "SELECT old_normalized, action, action_details, combined_street_id FROM {} \
         WHERE municipality_code = $1 AND action = ANY($2) AND action_details LIKE 'User %'",
        get_full_combined_street_validations_table()
    ))
    .bind(municipality_code)
    .bind(&LINK_ACTIONS[..])
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut streets: Vec<LinkedStreet> = rows
        .iter()
        .filter_map(|row| {
            let (name, target) = linked_names(row.get("action_details"))?;
            Some(LinkedStreet {
                normalized: row.get("old_normalized"),
                action: row.get("action"),
                name,
                target,
                combined_street_id: row.get("combined_street_id"),
            })
        })
        .collect();
    streets.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(streets)
}

/// Undo the link of the street `normalized` to another name: delete its link validations, then the
/// combined streets left without other validation, decision nor correction to their name (the correction of an
/// edit), and the target created only for this link with its validation. The sources of a target which stays are not
/// changed here, see `ValidationData::unlink`.
/// Returns the number of validations deleted
pub async fn delete_link(
    municipality_code: i32,
    normalized: &str,
    conn: &mut PgConnection,
) -> Result<u64> {
    let result = sqlx::query(&format!(
        r#"
        WITH links AS (
            DELETE FROM {validations}
            WHERE municipality_code = $1 AND old_normalized = $2 AND action = ANY($3)
            RETURNING id, combined_street_id, action, new_normalized
        ), bases AS (
            DELETE FROM {validations} b
            WHERE b.combined_street_id IN (SELECT combined_street_id FROM links)
                AND b.action_details LIKE '{BASE_DETAILS_PREFIX}%'
                AND NOT EXISTS (
                    SELECT 1 FROM {validations} o
                    WHERE o.combined_street_id = b.combined_street_id AND o.id <> b.id
                        AND o.id NOT IN (SELECT id FROM links)
                )
            RETURNING id
        ), streets AS (
            DELETE FROM {streets} s
            -- The correction of a street already combined is saved on this one, not on the street of the new name
            WHERE (s.id IN (SELECT combined_street_id FROM links)
                    OR (s.municipality_code = $1
                        AND s.normalized IN (SELECT new_normalized FROM links WHERE action = 'edit')))
                -- Decisions saved on the street, without validation
                AND NOT s.is_ignored AND NOT s.is_errored
                AND NOT EXISTS (
                    SELECT 1 FROM {validations} o
                    WHERE (o.combined_street_id = s.id
                            OR (o.municipality_code = $1 AND o.action = 'edit' AND o.new_normalized = s.normalized))
                        AND o.id NOT IN (SELECT id FROM links UNION ALL SELECT id FROM bases)
                )
        )
        SELECT count(*) AS count FROM links
        "#,
        validations = get_full_combined_street_validations_table(),
        streets = get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .bind(normalized)
    .bind(&LINK_ACTIONS[..])
    .fetch_one(conn)
    .await?;
    Ok(result.get::<i64, _>("count") as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linked_names() {
        let cases = [
            (
                "User selected replacement: Rue Marconi -> Chemin Marconi",
                Some(("Rue Marconi", "Chemin Marconi")),
            ),
            (
                "User manually edited: rue st-pierre -> Rue Saint-Pierre",
                Some(("rue st-pierre", "Rue Saint-Pierre")),
            ),
            ("User selected replacement", None),
        ];
        for (details, expected) in cases {
            let expected = expected.map(|(a, b)| (a.to_string(), b.to_string()));
            assert_eq!(linked_names(details), expected, "{details}");
        }
    }
}
