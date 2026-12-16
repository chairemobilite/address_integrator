//! Actions made by the user on the combined streets, shown with the street once combined: kept or split
//! street (see `combined_street_validations`), and difference with OSM ignored or reported to the
//! ministry for one of its RQRR road segments or OSM streets (see `ignored_differences` and
//! `reported_differences`)

use anyhow::Result;
use sqlx::Row;
use std::collections::HashMap;

use super::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::combined::linked_streets::BASE_DETAILS_PREFIX;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::ignored_differences::get_full_ignored_table;
use crate::db::rqrr::reported_differences::get_full_reported_table;

/// `action_details` of the validations saved without the user (see `ValidationData::perfect_match`)
const AUTOMATIC_DETAILS_PREFIX: &str = "Perfect match";

/// Description of the confirmation of a street by the user (see `ValidationData::keep`)
pub const CONFIRMED_DESCRIPTION: &str = "Confirmée manuellement";

/// French description of a validation of the user, from its `action` and `action_details`
fn describe_validation(action: &str, details: &str) -> String {
    match (action, details.strip_prefix("User split in sections: ")) {
        (_, Some(sections)) => format!(
            "Scindée: {}",
            sections
                .replace(
                    "discriminator to propose to the RQRR",
                    "discriminant à proposer au RQRR"
                )
                .replace(" and Odonymie Québec", " et à Odonymie Québec")
        ),
        ("keep", None) if details.starts_with(BASE_DETAILS_PREFIX) => {
            "Créée comme cible d’un remplacement ou d’un nom alternatif".to_string()
        }
        ("keep", None) => CONFIRMED_DESCRIPTION.to_string(),
        ("future", None) => "Reportée: proposée ou en construction, à revérifier".to_string(),
        _ => format!("{action}: {details}"),
    }
}

/// Actions of the user on the combined streets of the municipality, in French, by combined street id.
/// A RQRR road segment or OSM street belongs to the combined streets with its name (RQRR name, or
/// corrected name for a section with a discriminator).
pub async fn get_manual_actions(municipality_code: i32) -> Result<HashMap<i32, Vec<String>>> {
    let rows = sqlx::query(&format!(
        r#"
        WITH lines AS (
            SELECT 'rqrr' AS source, identifiant_unique_reseau_routier AS source_id,
                ARRAY[odonyme_recompose_normal_gauche, odonyme_recompose_normal_droite] AS names
            FROM {rqrr}
            WHERE $1 IN (municipality_code_gauche, municipality_code_droite)
            UNION ALL
            SELECT 'osm', osm_id, ARRAY[name, NULLIF(official_name, '')] FROM {osm} WHERE municipality_code = $1
        ), changes AS (
            SELECT source, source_id, 'Différence avec l’autre source ignorée' || COALESCE(': ' || reason, '') AS text
            FROM {ignored} WHERE municipality_code = $1
            UNION ALL
            SELECT source, source_id, CASE kind::text WHEN 'postponed' THEN 'Différence reportée, à revérifier'
                ELSE 'Signalé au MTMD: ' || CASE kind::text
                WHEN 'removed' THEN 'tronçon inexistant'
                WHEN 'geometry' THEN 'géométrie à corriger'
                WHEN 'rqrr_missing_discriminator' THEN 'discriminant manquant'
                WHEN 'qo_discriminator' THEN 'discriminant différent dans Odonymie Québec'
                WHEN 'odonym' THEN 'odonyme non standard ou incorrect'
                WHEN 'other_street' THEN 'nom de rue incorrect'
                WHEN 'missing' THEN 'tronçon manquant dans le RQRR'
                ELSE 'à corriger dans OSM' END END || COALESCE(' (' || note || ')', '')
            FROM {reported} WHERE municipality_code = $1
        )
        SELECT combined_street_id AS id, action, action_details AS details FROM {validations}
        WHERE municipality_code = $1 AND combined_street_id IS NOT NULL
            AND action_details NOT LIKE '{AUTOMATIC_DETAILS_PREFIX}%'
        UNION
        SELECT c.id, NULL, ch.text || ' (' || ch.source || ' ' || ch.source_id || ')'
        FROM changes ch
        JOIN lines l ON l.source = ch.source AND l.source_id = ch.source_id
        JOIN {combined} c ON c.municipality_code = $1
            AND (c.rqrr_name = ANY(l.names) OR c.corrected = ANY(l.names))
        "#,
        rqrr = get_full_road_segments_table(),
        osm = get_full_streets_table(),
        ignored = get_full_ignored_table(),
        reported = get_full_reported_table(),
        validations = get_full_combined_street_validations_table(),
        combined = get_full_combined_streets_table(),
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut actions: HashMap<i32, Vec<String>> = HashMap::new();
    for row in rows {
        let details: String = row.get("details");
        let text = match row.get::<Option<String>, _>("action") {
            Some(action) => describe_validation(&action, &details),
            None => details,
        };
        actions.entry(row.get("id")).or_default().push(text);
    }
    actions.values_mut().for_each(|texts| texts.sort());
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_describe_validation() {
        let cases = [
            (
                "keep",
                "User selected to keep this street name",
                "Confirmée manuellement",
            ),
            (
                "keep",
                "User split in sections: Chemin Massé -> Chemin Massé (Havre-Aubert) (discriminator to \
                 propose to the RQRR and Odonymie Québec)",
                "Scindée: Chemin Massé -> Chemin Massé (Havre-Aubert) (discriminant à proposer au RQRR et \
                 à Odonymie Québec)",
            ),
            (
                "keep",
                "Created as base street for replacement match",
                "Créée comme cible d’un remplacement ou d’un nom alternatif",
            ),
            (
                "future",
                "Marked as proposed or under construction - recheck in the future",
                "Reportée: proposée ou en construction, à revérifier",
            ),
            (
                "replace",
                "User selected replacement",
                "replace: User selected replacement",
            ),
        ];
        for (action, details, expected) in cases {
            assert_eq!(describe_validation(action, details), expected, "{details}");
        }
    }
}
