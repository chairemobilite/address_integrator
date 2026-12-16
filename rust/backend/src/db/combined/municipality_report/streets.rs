//! Streets of the report of a municipality

use shared::types::combined_streets::CombinedStreet;
use std::collections::BTreeMap;

use super::{ReportSection, ReportTable};
use crate::cli::street_validation::combine_data_manager::DEFAULT_IGNORE_REASON;
use crate::db::combined::linked_streets::LinkedStreet;
use crate::db::quebec_odonyms::reported_differences::QoReport;
use crate::db::rqrr::ignored_differences::LapsedIgnoredDifference;
use crate::db::rqrr::reported_differences::InterventionCounts;

/// Combined street of the report, with what the street validation lists with it
pub(super) struct ReportedStreet {
    pub(super) street: CombinedStreet,
    /// Complete, see `is_complete`
    pub(super) complete: bool,
    /// Normalized name of the split street, for a section with a discriminator added by hand
    pub(super) split_from: Option<String>,
    /// Actions of the user on the street, in French (see `get_manual_actions`)
    pub(super) manual_actions: Vec<String>,
}

impl ReportedStreet {
    /// Name of the street: its corrected name, which has the discriminators added by hand, else its RQRR name
    fn name(&self) -> &str {
        let street = &self.street;
        street
            .corrected
            .as_deref()
            .or(street.rqrr_name.as_deref())
            .unwrap_or(&street.normalized)
    }
}

/// Labels of the actions linking a street to another name (see `LinkedStreet::action`)
fn link_label(action: &str) -> &str {
    match action {
        "replace" => "Remplacée par",
        "add_alternate" => "Nom alternatif de",
        "edit" => "Corrigée en",
        other => other,
    }
}

/// Counts of the values of the streets, each with its label, from the most frequent one, then by label
fn counts_by<'a>(values: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    let mut counts: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(value, count)| (value.to_string(), count))
        .collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
}

/// Streets of the report: counts of the combined streets (complete, ignored, with a discriminator, changed by
/// hand, reported), of their sources, languages and discriminators, and the lists of the streets with a
/// discriminator, split, changed by hand, linked to another name, ignored and reported
///
/// * `streets` - Combined streets of the municipality, ignored ones included
/// * `linked` - Streets linked to another name by the user
/// * `reported_rqrr` - Names of the RQRR streets reported to the ministry
/// * `interventions` - Numbers of corrections reported from the map
/// * `qo_reports` - Odonymie Québec odonyms reported to the Commission de toponymie
/// * `lapsed_ignored` - Ignored RQRR / OSM differences that no longer apply
pub(super) fn streets_section(
    streets: &[ReportedStreet],
    linked: &[LinkedStreet],
    reported_rqrr: &[String],
    interventions: &InterventionCounts,
    qo_reports: &[QoReport],
    lapsed_ignored: &[LapsedIgnoredDifference],
) -> ReportSection {
    let mut combined: Vec<&ReportedStreet> =
        streets.iter().filter(|s| !s.street.is_ignored).collect();
    combined.sort_by_key(|street| street.name().to_string());
    let mut ignored: Vec<&ReportedStreet> =
        streets.iter().filter(|s| s.street.is_ignored).collect();
    ignored.sort_by_key(|street| street.name().to_string());
    let with_discriminator: Vec<(&ReportedStreet, &str)> = combined
        .iter()
        .filter_map(|street| Some((*street, street.street.discriminator.as_deref()?)))
        .collect();
    let count = |is: &dyn Fn(&ReportedStreet) -> bool| combined.iter().filter(|s| is(s)).count();
    let summary = vec![
        ("Rues combinées".to_string(), combined.len()),
        (
            "Complètes (RQRR et OSM ou absence acceptée, sans différence RQRR / OSM)".to_string(),
            count(&|s| s.complete),
        ),
        ("Incomplètes".to_string(), count(&|s| !s.complete)),
        ("Avec discriminant".to_string(), with_discriminator.len()),
        (
            "Sections d’une rue scindée à la main".to_string(),
            count(&|s| s.split_from.is_some()),
        ),
        (
            "Modifiées ou confirmées à la main".to_string(),
            count(&|s| !s.manual_actions.is_empty()),
        ),
        (
            "Remplacées, corrigées ou nom alternatif d’une autre rue".to_string(),
            linked.len(),
        ),
        ("Rues ignorées".to_string(), ignored.len()),
        (
            "Rues signalées au MTMD (RQRR)".to_string(),
            reported_rqrr.len(),
        ),
        (
            "Corrections signalées au MTMD (tronçons qui se suivent regroupés)".to_string(),
            interventions.ministry,
        ),
        (
            "Corrections à faire dans OSM (voies qui se suivent regroupées)".to_string(),
            interventions.osm,
        ),
        (
            "Odonymes signalés à la Commission de toponymie (Odonymie Québec)".to_string(),
            qo_reports.len(),
        ),
    ];
    // Whether a combined street is in a source
    type IsInSource = fn(&CombinedStreet) -> bool;
    let sources: [(&str, IsInSource); 7] = [
        ("RQRR", |s| s.is_in_rqrr),
        ("Rôle foncier", |s| s.is_in_pr),
        ("OSM", |s| s.is_in_osm),
        ("Odonymie Québec", |s| s.is_in_qo),
        ("DGEQ", |s| s.is_in_dgeq),
        ("RQA", |s| s.is_in_rqa),
        ("ODA (Statistique Canada)", |s| s.is_in_oda),
    ];
    let languages = counts_by(combined.iter().map(
        |street| match street.street.language.as_deref() {
            Some("fr") => "Français",
            Some("en") => "Anglais",
            Some(other) => other,
            None => "Non déterminée",
        },
    ));
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    ReportSection {
        title: "Rues".to_string(),
        tables: vec![
            ReportTable::counts("Rues", "Rues", summary),
            ReportTable::counts(
                "Sources des rues combinées",
                "Source",
                sources
                    .iter()
                    .map(|(source, is_in)| (source.to_string(), count(&|s| is_in(&s.street))))
                    .collect(),
            ),
            ReportTable::counts("Langue des rues combinées", "Langue", languages),
            ReportTable::counts(
                "Discriminants des rues combinées",
                "Discriminant",
                counts_by(
                    with_discriminator
                        .iter()
                        .map(|(_, discriminator)| *discriminator),
                ),
            ),
            ReportTable::new(
                "Rues avec discriminant",
                &["Rue", "Discriminant"],
                with_discriminator
                    .iter()
                    .map(|(street, discriminator)| {
                        vec![street.name().to_string(), discriminator.to_string()]
                    })
                    .collect(),
            ),
            ReportTable::new(
                "Sections d’une rue scindée à la main",
                &["Section", "Rue scindée"],
                combined
                    .iter()
                    .filter_map(|street| {
                        Some(vec![street.name().to_string(), street.split_from.clone()?])
                    })
                    .collect(),
            ),
            ReportTable::new(
                "Rues modifiées ou confirmées à la main",
                &["Rue", "Action"],
                combined
                    .iter()
                    .flat_map(|street| {
                        street
                            .manual_actions
                            .iter()
                            .map(|action| vec![street.name().to_string(), action.clone()])
                    })
                    .collect(),
            ),
            ReportTable::new(
                "Rues remplacées, corrigées ou nom alternatif d’une autre rue",
                &["Rue", "Action", "Autre nom"],
                linked
                    .iter()
                    .map(|link| {
                        vec![
                            link.name.clone(),
                            link_label(&link.action).to_string(),
                            link.target.clone(),
                        ]
                    })
                    .collect(),
            ),
            ReportTable::new(
                "Rues ignorées",
                &["Rue", "Raison"],
                ignored
                    .iter()
                    .map(|street| {
                        let reason = text(&street.street.ignored_reason);
                        vec![
                            street.name().to_string(),
                            // The reason saved without one of the user
                            if reason == DEFAULT_IGNORE_REASON {
                                "Ignorée à la main".to_string()
                            } else {
                                reason
                            },
                        ]
                    })
                    .collect(),
            ),
            ReportTable::new(
                "Rues signalées au MTMD (RQRR)",
                &["Rue"],
                reported_rqrr
                    .iter()
                    .map(|name| vec![name.clone()])
                    .collect(),
            ),
            ReportTable::new(
                "Odonymes signalés à la Commission de toponymie (Odonymie Québec)",
                &["Odonyme", "Rues du RQRR", "Note"],
                qo_reports
                    .iter()
                    .map(|report| {
                        vec![
                            report.odonym.clone(),
                            report.rqrr_names.join(", "),
                            text(&report.note),
                        ]
                    })
                    .collect(),
            ),
            ReportTable::new(
                "Différences RQRR / OSM ignorées à décider de nouveau (tronçon ou voie disparu ou modifié)",
                &["Source", "Identifiant", "Ignorée le"],
                lapsed_ignored
                    .iter()
                    .map(|lapsed| {
                        vec![
                            lapsed.source.to_uppercase(),
                            lapsed.source_id.clone(),
                            lapsed.ignored_on.clone(),
                        ]
                    })
                    .collect(),
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows of the table of a section with this title
    fn rows(section: &ReportSection, title: &str) -> Vec<Vec<String>> {
        let table = section.tables.iter().find(|table| table.title == title);
        table.expect(title).rows.clone()
    }

    /// Rows expected in a table, from their cells
    fn expected(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|row| row.iter().map(|cell| cell.to_string()).collect())
            .collect()
    }

    #[test]
    fn test_streets_section() {
        let street = |name: &str, change: &dyn Fn(&mut ReportedStreet)| {
            let mut street = ReportedStreet {
                street: CombinedStreet {
                    corrected: Some(name.to_string()),
                    normalized: name.to_lowercase(),
                    is_in_rqrr: true,
                    is_in_osm: true,
                    language: Some("fr".to_string()),
                    ..Default::default()
                },
                complete: true,
                split_from: None,
                manual_actions: vec![],
            };
            change(&mut street);
            street
        };
        let streets = [
            street("Rue B", &|street| street.street.is_in_pr = true),
            street("Rue A (Fatima)", &|street| {
                street.street.discriminator = Some("Fatima".to_string());
                street.split_from = Some("rue a".to_string());
                street.manual_actions = vec!["Confirmée manuellement".to_string()];
                street.complete = false;
            }),
            street("Rue C", &|street| {
                street.street.is_ignored = true;
                street.street.ignored_reason = Some("Doublon".to_string());
                street.street.language = None;
            }),
        ];
        let linked = [LinkedStreet {
            normalized: "rue d".to_string(),
            action: "replace".to_string(),
            name: "Rue D".to_string(),
            target: "Rue B".to_string(),
            combined_street_id: None,
        }];
        let reported_rqrr = ["Rue E".to_string()];
        let qo_reports = [QoReport {
            odonym: "Rue A".to_string(),
            kind: "missing_discriminator".to_string(),
            rqrr_names: vec!["Rue A (Fatima)".to_string(), "Rue A (Bassin)".to_string()],
            note: None,
        }];
        let lapsed_ignored = [LapsedIgnoredDifference {
            source: "osm".to_string(),
            source_id: "way/27708092".to_string(),
            ignored_on: "2026-10-27".to_string(),
        }];
        let interventions = InterventionCounts {
            ministry: 3,
            osm: 2,
        };
        let section = streets_section(
            &streets,
            &linked,
            &reported_rqrr,
            &interventions,
            &qo_reports,
            &lapsed_ignored,
        );
        assert_eq!(section.title, "Rues");
        // (title of the table, expected rows)
        let cases: Vec<(&str, Vec<Vec<String>>)> = vec![
            (
                "Rues",
                expected(&[
                    &["Rues combinées", "2"],
                    &[
                        "Complètes (RQRR et OSM ou absence acceptée, sans différence RQRR / OSM)",
                        "1",
                    ],
                    &["Incomplètes", "1"],
                    &["Avec discriminant", "1"],
                    &["Sections d’une rue scindée à la main", "1"],
                    &["Modifiées ou confirmées à la main", "1"],
                    &[
                        "Remplacées, corrigées ou nom alternatif d’une autre rue",
                        "1",
                    ],
                    &["Rues ignorées", "1"],
                    &["Rues signalées au MTMD (RQRR)", "1"],
                    &[
                        "Corrections signalées au MTMD (tronçons qui se suivent regroupés)",
                        "3",
                    ],
                    &[
                        "Corrections à faire dans OSM (voies qui se suivent regroupées)",
                        "2",
                    ],
                    &[
                        "Odonymes signalés à la Commission de toponymie (Odonymie Québec)",
                        "1",
                    ],
                ]),
            ),
            (
                "Sources des rues combinées",
                expected(&[
                    &["RQRR", "2"],
                    &["Rôle foncier", "1"],
                    &["OSM", "2"],
                    &["Odonymie Québec", "0"],
                    &["DGEQ", "0"],
                    &["RQA", "0"],
                    &["ODA (Statistique Canada)", "0"],
                ]),
            ),
            ("Langue des rues combinées", expected(&[&["Français", "2"]])),
            (
                "Discriminants des rues combinées",
                expected(&[&["Fatima", "1"]]),
            ),
            (
                "Rues avec discriminant",
                expected(&[&["Rue A (Fatima)", "Fatima"]]),
            ),
            (
                "Sections d’une rue scindée à la main",
                expected(&[&["Rue A (Fatima)", "rue a"]]),
            ),
            (
                "Rues modifiées ou confirmées à la main",
                expected(&[&["Rue A (Fatima)", "Confirmée manuellement"]]),
            ),
            (
                "Rues remplacées, corrigées ou nom alternatif d’une autre rue",
                expected(&[&["Rue D", "Remplacée par", "Rue B"]]),
            ),
            ("Rues ignorées", expected(&[&["Rue C", "Doublon"]])),
            ("Rues signalées au MTMD (RQRR)", expected(&[&["Rue E"]])),
            (
                "Odonymes signalés à la Commission de toponymie (Odonymie Québec)",
                expected(&[&["Rue A", "Rue A (Fatima), Rue A (Bassin)", ""]]),
            ),
            (
                "Différences RQRR / OSM ignorées à décider de nouveau (tronçon ou voie disparu ou modifié)",
                expected(&[&["OSM", "way/27708092", "2026-10-27"]]),
            ),
        ];
        for (title, expected_rows) in cases {
            assert_eq!(rows(&section, title), expected_rows, "{title}");
        }
    }
}
