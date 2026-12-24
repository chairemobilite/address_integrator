//! OSM address interpolation lines of the report of a municipality, from their state (see `line_states`)

use super::{ReportSection, ReportTable};
use crate::db::combined::interpolation_lines::{InterpolationLine, LineState, LineStatus};

/// Labels of the states of an address interpolation line, from the one to delete
const LINE_STATUSES: [(LineStatus, &str); 3] = [
    (
        LineStatus::ToDelete,
        "À supprimer d’OSM: chaque adresse de sa plage a son point dans OSM",
    ),
    (
        LineStatus::Incomplete,
        "À garder: des adresses de sa plage n’ont pas leur point dans OSM",
    ),
    (
        LineStatus::ToCheck,
        "À vérifier: plage illisible ou sans adresse de la validation",
    ),
];

/// Address interpolation lines of the report: their count by state, and the list of those to delete from OSM with
/// their street and civic numbers. None for a municipality without lines.
///
/// * `lines` - Lines of the municipality
/// * `states` - State of each line, in the order of the lines
pub(super) fn interpolations_section(
    lines: &[InterpolationLine],
    states: &[LineState],
) -> Option<ReportSection> {
    if lines.is_empty() {
        return None;
    }
    let counts = LINE_STATUSES
        .iter()
        .map(|(status, label)| {
            let count = states
                .iter()
                .filter(|state| state.status == *status)
                .count();
            (label.to_string(), count)
        })
        .collect();
    let to_delete = lines
        .iter()
        .zip(states)
        .filter(|(_, state)| state.status == LineStatus::ToDelete)
        .map(|(line, state)| {
            vec![
                line.osm_id.clone(),
                line.street.clone().unwrap_or_default(),
                state
                    .range
                    .map(|(first, last)| format!("{first} à {last}"))
                    .unwrap_or_default(),
                line.interpolation.clone(),
            ]
        })
        .collect();
    Some(ReportSection {
        title: "Lignes d’interpolation d’adresses d’OSM".to_string(),
        tables: vec![
            ReportTable::counts("Lignes d’interpolation par état", "État", counts),
            ReportTable::new(
                "Lignes d’interpolation à supprimer d’OSM",
                &["Ligne OSM", "Rue", "Numéros", "addr:interpolation"],
                to_delete,
            ),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(osm_id: &str) -> InterpolationLine {
        InterpolationLine {
            osm_id: osm_id.to_string(),
            interpolation: "odd".to_string(),
            housenumbers: Vec::new(),
            street: Some("Rue A".to_string()),
        }
    }

    fn state(status: LineStatus) -> LineState {
        LineState {
            status,
            range: Some((1, 7)),
        }
    }

    #[test]
    fn test_interpolations_section() {
        assert_eq!(interpolations_section(&[], &[]), None);
        let section = interpolations_section(
            &[line("way/1"), line("way/2"), line("way/3")],
            &[
                state(LineStatus::Incomplete),
                state(LineStatus::ToDelete),
                state(LineStatus::Incomplete),
            ],
        )
        .unwrap();
        let counts: Vec<&str> = section.tables[0]
            .rows
            .iter()
            .map(|row| row[1].as_str())
            .collect();
        assert_eq!(counts, ["1", "2", "0"]);
        assert_eq!(section.tables[1].rows, [["way/2", "Rue A", "1 à 7", "odd"]]);
    }
}
