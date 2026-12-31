//! Changes of the RQA addresses of a municipality between the versions of the RQA (see `db::rqa::address_history`)

use super::{ReportSection, ReportTable};
use crate::db::rqa::address_history::{AddressChange, VersionChangeCounts, ADDED_KIND};

/// Kinds of the changes removing an address from the RQA, with their label
const REMOVAL_KINDS: [(&str, &str); 2] = [("end_date", "Date de fin"), ("absent", "Disparue")];

/// Kinds of the changes of an address which stays in the RQA, with their label
const MODIFICATION_KINDS: [(&str, &str); 8] = [
    ("returned", "Revenue"),
    ("civic_number", "Numéro"),
    ("unit", "Unité"),
    ("street", "Rue"),
    ("postal_code", "Code postal"),
    ("municipality", "Municipalité"),
    ("lot", "Lot"),
    ("point", "Point déplacé (m)"),
];

/// Rows of the changes of the kinds: version, address, label of the kind, former and new values
fn change_rows(changes: &[AddressChange], kinds: &[(&str, &str)]) -> Vec<Vec<String>> {
    changes
        .iter()
        .filter_map(|change| {
            let (_, label) = kinds.iter().find(|(kind, _)| *kind == change.kind)?;
            Some(vec![
                change.version.to_string(),
                change.address.clone(),
                label.to_string(),
                change.old_value.clone().unwrap_or_default(),
                change.new_value.clone().unwrap_or_default(),
            ])
        })
        .collect()
}

/// Changes of the RQA of the report: their count by version and kind, and the lists of the added, removed and modified
/// addresses. None without two versions of the RQA to compare.
///
/// * `counts` - Counts of each version of the history but the first one
/// * `changes` - Changes of the addresses of the municipality
pub(super) fn rqa_changes_section(
    counts: &[VersionChangeCounts],
    changes: &[AddressChange],
) -> Option<ReportSection> {
    if counts.is_empty() {
        return None;
    }
    let kinds: Vec<(&str, &str)> = [(ADDED_KIND, "Ajoutée")]
        .into_iter()
        .chain(REMOVAL_KINDS)
        .chain(MODIFICATION_KINDS)
        .collect();
    let columns: Vec<&str> = std::iter::once("Version")
        .chain(kinds.iter().map(|(_, label)| *label))
        .collect();
    let count_rows = counts
        .iter()
        .map(|version| {
            std::iter::once(version.version.to_string())
                .chain(kinds.iter().map(|(kind, _)| {
                    version
                        .counts
                        .get(*kind)
                        .copied()
                        .unwrap_or_default()
                        .to_string()
                }))
                .collect()
        })
        .collect();
    let added = changes
        .iter()
        .filter(|change| change.kind == ADDED_KIND)
        .map(|change| vec![change.version.to_string(), change.address.clone()])
        .collect();
    const CHANGE_COLUMNS: [&str; 5] = ["Version", "Adresse", "Changement", "Avant", "Après"];
    Some(ReportSection {
        title: "Changements du RQA".to_string(),
        tables: vec![
            ReportTable::new(
                "Changements par version du RQA, comparée à la précédente",
                &columns,
                count_rows,
            ),
            ReportTable::new(
                "Adresses ajoutées au RQA",
                &["Version", "Adresse"],
                added,
            ),
            ReportTable::new(
                "Adresses retirées du RQA (la date de fin est celle du retrait, pas d’une démolition)",
                &CHANGE_COLUMNS,
                change_rows(changes, &REMOVAL_KINDS),
            ),
            ReportTable::new(
                "Adresses modifiées dans le RQA",
                &CHANGE_COLUMNS,
                change_rows(changes, &MODIFICATION_KINDS),
            ),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn version(month: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, 1).unwrap()
    }

    fn change(kind: &str, old_value: Option<&str>, new_value: Option<&str>) -> AddressChange {
        AddressChange {
            version: version(3),
            address: "10 Rue A".to_string(),
            kind: kind.to_string(),
            old_value: old_value.map(str::to_string),
            new_value: new_value.map(str::to_string),
        }
    }

    #[test]
    fn test_rqa_changes_section() {
        assert_eq!(rqa_changes_section(&[], &[]), None);

        let counts = [
            VersionChangeCounts {
                version: version(3),
                counts: [("added", 1), ("absent", 2), ("lot", 1)]
                    .map(|(kind, count)| (kind.to_string(), count))
                    .into(),
            },
            VersionChangeCounts {
                version: version(4),
                counts: Default::default(),
            },
        ];
        let changes = [
            change("absent", None, None),
            change("added", None, None),
            change("end_date", None, Some("2026-02-12")),
            change("lot", Some("1"), Some("2")),
            change("point", None, Some("23")),
        ];
        let section = rqa_changes_section(&counts, &changes).unwrap();
        let rows: Vec<Vec<String>> = section
            .tables
            .iter()
            .map(|table| table.rows.iter().map(|row| row.join("|")).collect())
            .collect();
        assert_eq!(
            section.tables[0].columns.join("|"),
            "Version|Ajoutée|Date de fin|Disparue|Revenue|Numéro|Unité|Rue|Code postal|Municipalité|Lot|\
             Point déplacé (m)"
        );
        assert_eq!(
            rows,
            [
                vec![
                    "2026-03-01|1|0|2|0|0|0|0|0|0|1|0",
                    "2026-04-01|0|0|0|0|0|0|0|0|0|0|0"
                ],
                vec!["2026-03-01|10 Rue A"],
                vec![
                    "2026-03-01|10 Rue A|Disparue||",
                    "2026-03-01|10 Rue A|Date de fin||2026-02-12"
                ],
                vec![
                    "2026-03-01|10 Rue A|Lot|1|2",
                    "2026-03-01|10 Rue A|Point déplacé (m)||23"
                ],
            ]
        );
    }
}
