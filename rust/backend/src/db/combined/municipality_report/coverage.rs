//! Coverage of the sources of the streets in a report: every RQRR road segment and OSM street of the
//! municipality in one state, so that none is lost between the sources and the combined streets

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::Result;
use sqlx::Row;

use super::{ReportSection, ReportTable};
use crate::db::combined::combination_errors::{LeftOutReason, StreetCombinations};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::osm_mismatch_reason::StreetSource;
use crate::db::rqrr::queries::is_excluded_sql;
use crate::db::rqrr::reported_differences::removed_ids_sql;

/// Whether a RQRR road segment or an OSM street of the municipality is compared with the combined streets
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    /// RQRR road segment whose sides in the municipality are all excluded (see `is_excluded_sql`)
    Excluded,
    /// RQRR road segment reported as no longer existing (see `removed_ids_sql`)
    Removed,
    /// OSM street without name
    Unnamed,
    Compared,
}

/// RQRR road segments with a side in the municipality and OSM streets of the municipality, by id, with their
/// scope. They are read apart from the combination of the streets (see `get_street_combinations`), which
/// must then give a state to each of those compared.
pub(super) async fn get_source_scopes(
    municipality_code: i32,
) -> Result<Vec<(StreetSource, i32, Scope)>> {
    let pool = get_shared_pool().await;
    let side = |side: &str| {
        format!(
            "SELECT id, COALESCE({}, true) AS is_excluded FROM {} WHERE municipality_code_{side} = $1",
            is_excluded_sql(side),
            get_full_road_segments_table()
        )
    };
    let segments = sqlx::query(&format!(
        "SELECT id, bool_and(is_excluded) AS is_excluded, id IN ({}) AS is_removed \
         FROM ({} UNION ALL {}) AS sides GROUP BY id",
        removed_ids_sql(),
        side("gauche"),
        side("droite")
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?;
    let osm_streets = sqlx::query(&format!(
        "SELECT id, name IS NULL AS is_unnamed FROM {} WHERE municipality_code = $1",
        get_full_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?;
    let segment_scope = |row: &sqlx::postgres::PgRow| {
        if row.get("is_excluded") {
            Scope::Excluded
        } else if row.get("is_removed") {
            Scope::Removed
        } else {
            Scope::Compared
        }
    };
    Ok(segments
        .iter()
        .map(|row| (StreetSource::Rqrr, row.get("id"), segment_scope(row)))
        .chain(osm_streets.iter().map(|row| {
            let scope = if row.get("is_unnamed") {
                Scope::Unnamed
            } else {
                Scope::Compared
            };
            (StreetSource::Osm, row.get("id"), scope)
        }))
        .collect())
}

/// State of a RQRR road segment or OSM street of the municipality, in the order of the rows of its table
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Excluded,
    Removed,
    Unnamed,
    Combined,
    ToCorrect,
    LeftOut(LeftOutReason),
    /// Compared, but in no list of the combination of the streets: none is expected
    Unclassified,
}

fn state_label(state: State) -> &'static str {
    match state {
        State::Excluded => "Exclus: sans nom, pas une rue ou terminé",
        State::Removed => "Signalé comme inexistant",
        State::Unnamed => "Sans nom",
        State::Combined => "Rue combinée sans erreur",
        State::ToCorrect => "À corriger: rue non combinée ou combinée avec une erreur",
        State::LeftOut(LeftOutReason::Ignored) => "Rue ignorée",
        State::LeftOut(LeftOutReason::WaitingForDifferences) => {
            "Rue combinée une fois ses différences RQRR / OSM corrigées"
        }
        State::LeftOut(LeftOutReason::Postponed) => "Reporté, rue non combinée",
        State::LeftOut(LeftOutReason::OtherStreetName) => "Signalé: nom d’une autre rue",
        State::LeftOut(LeftOutReason::PlaceName) => "Toponyme (segment virtuel)",
        State::LeftOut(LeftOutReason::ReportedMissing) => {
            "Signalée manquante au RQRR, non combinée"
        }
        State::Unclassified => "Non classé (erreur à corriger dans le code)",
    }
}

fn source_label(source: StreetSource) -> &'static str {
    match source {
        StreetSource::Rqrr => "RQRR",
        StreetSource::Osm => "OSM",
    }
}

/// Coverage of the report: the RQRR road segments and the OSM streets of the municipality counted by state,
/// each one in a single state (an error first, then a combined street, then the reason it is left out: a road
/// segment has two sides), and the names of those left without combined street nor error, to review the
/// decisions that left them out. Those compared and in no list of `combinations` are listed by id.
///
/// * `scopes` - Road segments and streets of the municipality (see `get_source_scopes`)
/// * `combinations` - Their combination (see `get_street_combinations`)
pub(super) fn coverage_section(
    scopes: &[(StreetSource, i32, Scope)],
    combinations: &StreetCombinations,
) -> ReportSection {
    let to_correct: HashSet<(StreetSource, i32)> = combinations
        .errors
        .iter()
        .map(|error| (error.source, error.id))
        .collect();
    let combined: HashSet<(StreetSource, i32)> = combinations.combined.iter().copied().collect();
    let mut left_out: HashMap<(StreetSource, i32), (LeftOutReason, &str)> = HashMap::new();
    for street in &combinations.left_out {
        left_out
            .entry((street.source, street.id))
            .or_insert((street.reason, &street.name));
    }
    let mut counts: BTreeMap<(usize, State), usize> = BTreeMap::new();
    let mut left_out_names: BTreeMap<(usize, State, &str), usize> = BTreeMap::new();
    let mut unclassified = Vec::new();
    let mut totals = [0, 0];
    for &(source, id, scope) in scopes {
        let source_index = usize::from(source == StreetSource::Osm);
        let key = (source, id);
        let state = match scope {
            Scope::Excluded => State::Excluded,
            Scope::Removed => State::Removed,
            Scope::Unnamed => State::Unnamed,
            Scope::Compared if to_correct.contains(&key) => State::ToCorrect,
            Scope::Compared if combined.contains(&key) => State::Combined,
            Scope::Compared => match left_out.get(&key) {
                Some(&(reason, name)) => {
                    let state = State::LeftOut(reason);
                    *left_out_names
                        .entry((source_index, state, name))
                        .or_default() += 1;
                    state
                }
                None => {
                    unclassified.push(vec![source_label(source).to_string(), id.to_string()]);
                    State::Unclassified
                }
            },
        };
        totals[source_index] += 1;
        *counts.entry((source_index, state)).or_default() += 1;
    }
    let counts_table = |source: StreetSource, title: &str, total_label: &str| {
        let source_index = usize::from(source == StreetSource::Osm);
        let mut rows = vec![(total_label.to_string(), totals[source_index])];
        rows.extend(
            counts
                .iter()
                .filter(|((index, _), _)| *index == source_index)
                .map(|((_, state), count)| (state_label(*state).to_string(), *count)),
        );
        ReportTable::counts(title, "État", rows)
    };
    let mut tables = vec![
        counts_table(
            StreetSource::Rqrr,
            "Tronçons RQRR par état",
            "Tronçons avec un côté dans la municipalité",
        ),
        counts_table(
            StreetSource::Osm,
            "Rues OSM par état",
            "Rues OSM de la municipalité",
        ),
        ReportTable::new(
            "Sans rue combinée ni erreur: décisions à revoir au besoin",
            &["Source", "État", "Nom", "Nombre"],
            left_out_names
                .iter()
                .map(|((source_index, state, name), count)| {
                    let source = [StreetSource::Rqrr, StreetSource::Osm][*source_index];
                    vec![
                        source_label(source).to_string(),
                        state_label(*state).to_string(),
                        name.to_string(),
                        count.to_string(),
                    ]
                })
                .collect(),
        ),
    ];
    if !unclassified.is_empty() {
        tables.push(ReportTable::new(
            state_label(State::Unclassified),
            &["Source", "Identifiant"],
            unclassified,
        ));
    }
    ReportSection {
        title: "Couverture des sources".to_string(),
        tables,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::combined::combination_errors::{
        CombinationError, LeftOutStreet, StreetCombinationError,
    };

    fn rows(table: &ReportTable) -> Vec<Vec<&str>> {
        table
            .rows
            .iter()
            .map(|row| row.iter().map(String::as_str).collect())
            .collect()
    }

    #[test]
    fn test_coverage_section() {
        let left_out = |source, id, reason, name: &str| LeftOutStreet {
            source,
            id,
            reason,
            name: name.to_string(),
        };
        let combinations = StreetCombinations {
            errors: vec![StreetCombinationError {
                source: StreetSource::Rqrr,
                id: 3,
                error: CombinationError::NotCombined,
                key: "rue c".to_string(),
                bounds: [0.0; 4],
            }],
            combined: vec![(StreetSource::Rqrr, 4), (StreetSource::Osm, 1)],
            left_out: vec![
                // An error or a combined street on the other side comes first
                left_out(StreetSource::Rqrr, 3, LeftOutReason::Ignored, "Rue Z"),
                left_out(StreetSource::Rqrr, 4, LeftOutReason::Ignored, "Rue Z"),
                left_out(StreetSource::Rqrr, 5, LeftOutReason::Postponed, "Rue E"),
                left_out(StreetSource::Rqrr, 6, LeftOutReason::Postponed, "Rue E"),
                left_out(StreetSource::Rqrr, 7, LeftOutReason::Ignored, "Rue G"),
                // Second side of the same road segment
                left_out(StreetSource::Rqrr, 7, LeftOutReason::Ignored, "Rue G"),
                left_out(
                    StreetSource::Osm,
                    2,
                    LeftOutReason::ReportedMissing,
                    "Rue H",
                ),
            ],
            ..Default::default()
        };
        let scopes = [
            (StreetSource::Rqrr, 1, Scope::Excluded),
            (StreetSource::Rqrr, 2, Scope::Removed),
            (StreetSource::Rqrr, 3, Scope::Compared),
            (StreetSource::Rqrr, 4, Scope::Compared),
            (StreetSource::Rqrr, 5, Scope::Compared),
            (StreetSource::Rqrr, 6, Scope::Compared),
            (StreetSource::Rqrr, 7, Scope::Compared),
            (StreetSource::Rqrr, 8, Scope::Compared),
            (StreetSource::Osm, 1, Scope::Compared),
            (StreetSource::Osm, 2, Scope::Compared),
            (StreetSource::Osm, 3, Scope::Unnamed),
        ];

        let section = coverage_section(&scopes, &combinations);

        assert_eq!(section.title, "Couverture des sources");
        assert_eq!(section.tables.len(), 4);
        assert_eq!(
            rows(&section.tables[0]),
            vec![
                vec!["Tronçons avec un côté dans la municipalité", "8"],
                vec!["Exclus: sans nom, pas une rue ou terminé", "1"],
                vec!["Signalé comme inexistant", "1"],
                vec!["Rue combinée sans erreur", "1"],
                vec![
                    "À corriger: rue non combinée ou combinée avec une erreur",
                    "1"
                ],
                vec!["Rue ignorée", "1"],
                vec!["Reporté, rue non combinée", "2"],
                vec!["Non classé (erreur à corriger dans le code)", "1"],
            ]
        );
        assert_eq!(
            rows(&section.tables[1]),
            vec![
                vec!["Rues OSM de la municipalité", "3"],
                vec!["Sans nom", "1"],
                vec!["Rue combinée sans erreur", "1"],
                vec!["Signalée manquante au RQRR, non combinée", "1"],
            ]
        );
        assert_eq!(
            rows(&section.tables[2]),
            vec![
                vec!["RQRR", "Rue ignorée", "Rue G", "1"],
                vec!["RQRR", "Reporté, rue non combinée", "Rue E", "2"],
                vec![
                    "OSM",
                    "Signalée manquante au RQRR, non combinée",
                    "Rue H",
                    "1"
                ],
            ]
        );
        assert_eq!(rows(&section.tables[3]), vec![vec!["RQRR", "8"]]);
    }

    #[test]
    fn test_coverage_section_without_unclassified() {
        let combinations = StreetCombinations {
            combined: vec![(StreetSource::Rqrr, 1)],
            ..Default::default()
        };
        let scopes = [(StreetSource::Rqrr, 1, Scope::Compared)];

        let section = coverage_section(&scopes, &combinations);

        assert_eq!(section.tables.len(), 3);
        assert_eq!(
            rows(&section.tables[0]),
            vec![
                vec!["Tronçons avec un côté dans la municipalité", "1"],
                vec!["Rue combinée sans erreur", "1"],
            ]
        );
    }
}
