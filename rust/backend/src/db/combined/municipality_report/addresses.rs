//! Addresses of the report of a municipality, from the features of its address validation (see
//! `get_matched_addresses_geojson`)

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

use super::{ReportSection, ReportTable};
use crate::db::combined::matched_addresses::OsmStatus;
use crate::db::rqa::unit_counts::RqaUnitCounts;
use crate::utils::street_names::discriminator;

/// Labels of the reasons why an address is not combined (see `Unmatched`), as `UNMATCHED_REASONS` in the frontend
const UNMATCHED_REASONS: [(&str, &str); 10] = [
    ("doubtful", "Section douteuse"),
    ("not_simple", "Suffixe, unité ou plage"),
    ("not_in_rqa", "Absente du RQA"),
    (
        "rqa_of_other_unit",
        "Absente du RQA: son adresse RQA est celle d’une autre unité du rôle (matricule)",
    ),
    ("invalid_suffix", "Suffixe RQA à valider"),
    ("range", "Plage du rôle foncier: numéros absents du RQA"),
    ("not_in_pr", "Absente du rôle foncier (RQA seulement)"),
    (
        "pr_on_other_street",
        "Point du rôle foncier plus près d’une autre rue (point RQA sur sa rue)",
    ),
    (
        "civic_out_of_sequence",
        "Numéro hors séquence sur sa rue (nom de rue du rôle foncier douteux)",
    ),
    ("ignored", "Combinée automatiquement, ignorée à la main"),
];

/// Labels of the decisions taken by hand on an address (see `AddressAction`)
const DECISIONS: [(&str, &str); 9] = [
    (
        "ignore",
        "Ignorée (n’existe pas, n’existe plus ou autre raison)",
    ),
    (
        "postpone",
        "Reportée (nouveau bâtiment, en construction, à revérifier dans un an, etc.)",
    ),
    ("unit", "Suffixe RQA mis dans l’unité"),
    ("suffix", "Suffixe RQA mis dans le suffixe civique"),
    ("keep", "Conservée et combinée (absente du RQA)"),
    (
        "accept_rqa",
        "Point RQA accepté (point du rôle foncier à corriger)",
    ),
    (
        "accept_rqa_street",
        "Combinée avec l’adresse du RQA au même numéro (nom de rue du rôle foncier à corriger)",
    ),
    (
        "accept_without_pr",
        "Acceptée et combinée sans le rôle foncier",
    ),
    (
        "accept_out_of_sequence",
        "Numéro accepté malgré ses voisins",
    ),
];

/// Labels of the OSM statuses of a combined address (see `get_matched_addresses_geojson`), from the one in OSM
const OSM_STATUSES: [(OsmStatus, &str); 7] = [
    (OsmStatus::Present, "Présente dans OSM"),
    (OsmStatus::ToComplete, "À compléter dans OSM"),
    (
        OsmStatus::ToCorrect,
        "Point OSM trop loin: à corriger ou confirmer",
    ),
    (
        OsmStatus::OtherSection,
        "Sur une autre section de sa rue dans OSM",
    ),
    (OsmStatus::Duplicates, "Sur plusieurs points OSM"),
    (OsmStatus::Absent, "Absente d’OSM"),
    (OsmStatus::StreetToValidate, "Rue à valider avant l’adresse"),
];

/// Label of a key among `labels`, the key itself when it has none
fn label_of(labels: &[(&str, &'static str)], key: &str) -> String {
    labels
        .iter()
        .find(|(labelled, _)| *labelled == key)
        .map(|(_, label)| label.to_string())
        .unwrap_or_else(|| key.to_string())
}

/// Text of a property of an address feature, empty without it
fn text(feature: &Value, property: &str) -> String {
    feature["properties"][property]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// Whether a property of an address feature is true
fn is(feature: &Value, property: &str) -> bool {
    feature["properties"][property] == true
}

/// Street name of an address feature: its RQA name, else the one of the property registry
fn street(feature: &Value) -> String {
    let properties = &feature["properties"];
    properties["odonyme"]
        .as_str()
        .or(properties["odonyme_pr"].as_str())
        .unwrap_or_default()
        .to_string()
}

/// Address of a feature: its label (civic number with its suffix, unit or range) and street name
fn address(feature: &Value) -> String {
    let properties = &feature["properties"];
    let label = match properties["etiquette"].as_str() {
        Some(label) => label.to_string(),
        None => properties["numero"].to_string(),
    };
    format!("{label} {}", street(feature))
}

/// Reason why an address is ignored: the one given by the user, else the vacant lot of an address ignored without a
/// saved decision (`ignoree_auto`), else that it does not exist, the most frequent reason to ignore an address
fn ignored_reason(feature: &Value) -> String {
    match text(feature, "raison_decision") {
        reason if !reason.is_empty() => reason,
        _ if is(feature, "ignoree_auto") => {
            "Terrain vague sans adresse du rôle foncier ni d’OSM (ignorée automatiquement)"
                .to_string()
        }
        _ => "N’existe pas".to_string(),
    }
}

/// Type of a combined address, by its civic suffix and units
fn address_type(feature: &Value) -> &'static str {
    let properties = &feature["properties"];
    let has_units = !properties["unites"].is_null();
    match (!properties["suffixe"].is_null(), has_units) {
        // A unit with its own point is not compared with OSM
        (false, true) if properties["osm"].is_null() => "Unité sur son propre point",
        (false, true) => "Numéro civique avec unités",
        (true, true) => "Numéro civique avec suffixe civique et unités",
        (true, false) => "Numéro civique avec suffixe civique",
        (false, false) => "Numéro civique seul",
    }
}

/// Counts of the labels, in the order of `order` then by label for the others, without those absent
fn counts_in_order(labels: impl Iterator<Item = String>, order: &[&str]) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for label in labels {
        *counts.entry(label).or_default() += 1;
    }
    let mut ordered: Vec<(String, usize)> = order
        .iter()
        .filter_map(|label| counts.remove_entry(*label))
        .collect();
    ordered.extend(counts);
    ordered
}

/// Rows of a list of addresses with other cells, sorted by street name, then civic number and label
fn address_rows<'a>(
    features: impl Iterator<Item = &'a Value>,
    cells: impl Fn(&Value) -> Vec<String>,
) -> Vec<Vec<String>> {
    let mut features: Vec<&Value> = features.collect();
    features.sort_by_cached_key(|feature| {
        (
            street(feature),
            feature["properties"]["numero"].as_i64(),
            text(feature, "etiquette"),
        )
    });
    features
        .into_iter()
        .map(|feature| {
            let mut row = vec![address(feature)];
            row.extend(cells(feature));
            row
        })
        .collect()
}

/// Addresses of the report: counts of the RQA addresses and of their units, of the combined addresses by type,
/// postal municipality name, discriminator of their street and OSM status, of the addresses not combined by reason and
/// of the decisions taken by hand, and the lists of the addresses ignored, postponed, reported, otherwise decided and
/// left to validate
///
/// * `features` - Features of the address validation of the whole municipality
/// * `rqa` - Counts of the RQA addresses of the municipality
pub(super) fn addresses_section(features: &[Value], rqa: &RqaUnitCounts) -> ReportSection {
    let combined: Vec<&Value> = features.iter().filter(|f| is(f, "combinee")).collect();
    let unmatched: Vec<&Value> = features.iter().filter(|f| !is(f, "combinee")).collect();
    let decision = |feature: &Value| text(feature, "decision");
    let with_decision = |decision: &'static str| {
        features
            .iter()
            .filter(move |feature| text(feature, "decision") == decision)
    };
    let units: usize = combined
        .iter()
        .filter_map(|feature| feature["properties"]["unites"].as_str())
        .map(|units| units.split(", ").count())
        .sum();
    let count = |list: &[&Value], property: &str| list.iter().filter(|f| is(f, property)).count();
    let summary = vec![
        ("Adresses de la validation".to_string(), features.len()),
        ("Adresses combinées".to_string(), combined.len()),
        ("Unités des adresses combinées".to_string(), units),
        ("Adresses non combinées".to_string(), unmatched.len()),
        (
            "Non combinées sans décision ni signalement, à valider".to_string(),
            unmatched
                .iter()
                .filter(|f| decision(f).is_empty() && !is(f, "signalee") && !is(f, "signalee_mamh"))
                .count(),
        ),
        (
            "Adresses avec une décision à la main".to_string(),
            features.iter().filter(|f| !decision(f).is_empty()).count(),
        ),
        (
            "Adresses signalées au RQA".to_string(),
            features.iter().filter(|f| is(f, "signalee")).count(),
        ),
        (
            "Adresses signalées au MAMH (rôle foncier)".to_string(),
            features.iter().filter(|f| is(f, "signalee_mamh")).count(),
        ),
    ];
    let rqa_counts = [
        ("Adresses (numéro civique et suffixe)", rqa.addresses),
        ("Adresses avec unités", rqa.with_units),
        ("Unités de ces adresses", rqa.units),
        (
            "Adresses avec unités, aussi présentes sans unité",
            rqa.also_without_unit,
        ),
    ];
    let particularities = vec![
        (
            "Sans adresse du rôle foncier (RQA seulement)".to_string(),
            combined
                .iter()
                .filter(|f| f["properties"]["id_provinc"].is_null())
                .count(),
        ),
        (
            "Adresse de plusieurs unités du rôle foncier".to_string(),
            combined
                .iter()
                .filter(|f| !f["properties"]["id_provinc_meme_adresse"].is_null())
                .count(),
        ),
        ("Dans la DGEQ".to_string(), count(&combined, "dgeq")),
        (
            "Point déplacé à la main".to_string(),
            count(&combined, "deplacee"),
        ),
        (
            "Point OSM accepté à la main (point du rôle foncier à corriger)".to_string(),
            combined
                .iter()
                .filter(|f| !f["properties"]["osm_accepte"].is_null())
                .count(),
        ),
        (
            "Adresse OSM acceptée telle quelle à la main".to_string(),
            combined
                .iter()
                .filter(|f| !f["properties"]["osm_force"].is_null())
                .count(),
        ),
    ];
    // City names of a combined address: the municipality name, then the Canada Post names of its postal codes
    let postal_city = |feature: &&&Value| {
        let cities = feature["properties"]["villes"].as_array()?;
        let other: Vec<&str> = cities.iter().skip(1).filter_map(Value::as_str).collect();
        (!other.is_empty()).then(|| other.join(" ou "))
    };
    let osm_order: Vec<&str> = OSM_STATUSES.iter().map(|(_, label)| *label).collect();
    let reason_order: Vec<&str> = UNMATCHED_REASONS.iter().map(|(_, label)| *label).collect();
    let decision_order: Vec<&str> = DECISIONS.iter().map(|(_, label)| *label).collect();
    let reason = |feature: &Value| label_of(&UNMATCHED_REASONS, &text(feature, "raison"));
    let is_other_decision =
        |feature: &&Value| !["", "ignore", "postpone"].contains(&decision(feature).as_str());
    ReportSection {
        title: "Adresses".to_string(),
        tables: vec![
            ReportTable::counts("Adresses", "Adresses", summary),
            ReportTable::counts(
                "Adresses et unités du RQA",
                "Adresses",
                rqa_counts
                    .map(|(label, count)| (label.to_string(), count as usize))
                    .to_vec(),
            ),
            ReportTable::counts(
                "Types des adresses combinées",
                "Type",
                counts_in_order(
                    combined.iter().map(|f| address_type(f).to_string()),
                    &[
                        "Numéro civique seul",
                        "Numéro civique avec suffixe civique",
                        "Numéro civique avec unités",
                        "Numéro civique avec suffixe civique et unités",
                        "Unité sur son propre point",
                    ],
                ),
            ),
            ReportTable::counts(
                "Particularités des adresses combinées",
                "Particularité",
                particularities,
            ),
            ReportTable::counts(
                "Adresses combinées dont le nom de municipalité postale diffère du nom de la municipalité",
                "Nom de municipalité postale",
                counts_in_order(combined.iter().filter_map(|f| postal_city(&f)), &[]),
            ),
            ReportTable::counts(
                "Adresses combinées sur une rue avec discriminant",
                "Discriminant",
                counts_in_order(
                    combined
                        .iter()
                        .filter_map(|f| discriminator(&street(f)).map(str::to_string)),
                    &[],
                ),
            ),
            ReportTable::counts(
                "Adresses combinées dans OSM",
                "Statut",
                counts_in_order(
                    combined.iter().map(|f| {
                        let status = OsmStatus::deserialize(&f["properties"]["osm"]).ok();
                        OSM_STATUSES
                            .iter()
                            .find(|(labelled, _)| Some(*labelled) == status)
                            .map_or("Non comparée à OSM (unité sur son propre point)", |(_, label)| *label)
                            .to_string()
                    }),
                    &osm_order,
                ),
            ),
            ReportTable::counts(
                "Adresses non combinées, par raison",
                "Raison",
                counts_in_order(unmatched.iter().map(|f| reason(f)), &reason_order),
            ),
            ReportTable::counts(
                "Décisions à la main",
                "Décision",
                counts_in_order(
                    features
                        .iter()
                        .map(decision)
                        .filter(|decision| !decision.is_empty())
                        .map(|decision| label_of(&DECISIONS, &decision)),
                    &decision_order,
                ),
            ),
            ReportTable::new(
                "Adresses ignorées (n’existe pas, n’existe plus ou autre raison)",
                &["Adresse", "Raison"],
                address_rows(with_decision("ignore"), |f| vec![ignored_reason(f)]),
            ),
            ReportTable::new(
                "Adresses reportées (nouveau bâtiment, en construction, à revérifier dans un an, etc.)",
                &["Adresse", "Raison"],
                address_rows(with_decision("postpone"), |f| vec![text(f, "raison_decision")]),
            ),
            ReportTable::new(
                "Autres décisions à la main",
                &["Adresse", "Décision", "Raison"],
                address_rows(features.iter().filter(is_other_decision), |f| {
                    vec![
                        label_of(&DECISIONS, &decision(f)),
                        text(f, "raison_decision"),
                    ]
                }),
            ),
            ReportTable::new(
                "Adresses signalées au RQA",
                &["Adresse", "Raison"],
                address_rows(features.iter().filter(|f| is(f, "signalee")), |f| {
                    vec![text(f, "raison_signalement")]
                }),
            ),
            ReportTable::new(
                "Adresses signalées au MAMH (rôle foncier)",
                &["Adresse", "Raison"],
                address_rows(features.iter().filter(|f| is(f, "signalee_mamh")), |f| {
                    vec![text(f, "raison_signalement_mamh")]
                }),
            ),
            ReportTable::new(
                "Adresses non combinées sans décision ni signalement, à valider",
                &["Adresse", "Raison"],
                address_rows(
                    unmatched.iter().copied().filter(|f| {
                        decision(f).is_empty() && !is(f, "signalee") && !is(f, "signalee_mamh")
                    }),
                    |f| vec![reason(f)],
                ),
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
    fn test_addresses_section() {
        let combined = |label: &str, street: &str, properties: Value| {
            let mut feature = json!({ "properties": {
                "combinee": true, "numero": 7, "etiquette": label, "odonyme": street,
                "id_provinc": "1", "osm": "presente", "villes": ["Les Îles"],
            } });
            for (key, value) in properties.as_object().unwrap() {
                feature["properties"][key] = value.clone();
            }
            feature
        };
        let unmatched = |label: &str, reason: &str, properties: Value| {
            let mut feature = json!({ "properties": {
                "combinee": false, "numero": 9, "etiquette": label, "odonyme": "Rue B", "raison": reason,
            } });
            for (key, value) in properties.as_object().unwrap() {
                feature["properties"][key] = value.clone();
            }
            feature
        };
        let features = vec![
            combined("7", "Rue A", json!({})),
            combined("7A", "Rue A", json!({ "suffixe": "A", "osm": "absente" })),
            combined(
                "7",
                "Rue C (Fatima)",
                json!({ "unites": "1, 2", "villes": ["Les Îles", "Fatima"],
                    "osm": "a_completer", "deplacee": true }),
            ),
            combined("3-7", "Rue A", json!({ "unites": "3", "osm": null })),
            combined(
                "8",
                "Rue A",
                json!({ "id_provinc": null, "decision": "accept_without_pr", "raison_decision": "Parc" }),
            ),
            unmatched("9", "not_in_rqa", json!({})),
            unmatched(
                "10",
                "not_in_pr",
                json!({ "decision": "ignore", "raison_decision": "Terrain vague" }),
            ),
            unmatched("13", "not_in_pr", json!({ "decision": "ignore" })),
            unmatched(
                "14",
                "not_in_pr",
                json!({ "decision": "ignore", "ignoree_auto": true }),
            ),
            unmatched(
                "11",
                "not_in_rqa",
                json!({ "decision": "postpone", "signalee_mamh": true, "raison_signalement_mamh": "N'existe plus" }),
            ),
            unmatched(
                "12",
                "invalid_suffix",
                json!({ "signalee": true, "raison_signalement": "Suffixe 0" }),
            ),
        ];
        let rqa = RqaUnitCounts {
            addresses: 10,
            with_units: 4,
            units: 9,
            also_without_unit: 3,
        };
        let section = addresses_section(&features, &rqa);
        assert_eq!(section.title, "Adresses");
        // (title of the table, expected rows)
        let cases: Vec<(&str, Vec<Vec<String>>)> = vec![
            (
                "Adresses",
                expected(&[
                    &["Adresses de la validation", "11"],
                    &["Adresses combinées", "5"],
                    &["Unités des adresses combinées", "3"],
                    &["Adresses non combinées", "6"],
                    &["Non combinées sans décision ni signalement, à valider", "1"],
                    &["Adresses avec une décision à la main", "5"],
                    &["Adresses signalées au RQA", "1"],
                    &["Adresses signalées au MAMH (rôle foncier)", "1"],
                ]),
            ),
            (
                "Adresses et unités du RQA",
                expected(&[
                    &["Adresses (numéro civique et suffixe)", "10"],
                    &["Adresses avec unités", "4"],
                    &["Unités de ces adresses", "9"],
                    &["Adresses avec unités, aussi présentes sans unité", "3"],
                ]),
            ),
            (
                "Types des adresses combinées",
                expected(&[
                    &["Numéro civique seul", "2"],
                    &["Numéro civique avec suffixe civique", "1"],
                    &["Numéro civique avec unités", "1"],
                    &["Unité sur son propre point", "1"],
                ]),
            ),
            (
                "Particularités des adresses combinées",
                expected(&[
                    &["Sans adresse du rôle foncier (RQA seulement)", "1"],
                    &["Adresse de plusieurs unités du rôle foncier", "0"],
                    &["Dans la DGEQ", "0"],
                    &["Point déplacé à la main", "1"],
                    &[
                        "Point OSM accepté à la main (point du rôle foncier à corriger)",
                        "0",
                    ],
                    &["Adresse OSM acceptée telle quelle à la main", "0"],
                ]),
            ),
            (
                "Adresses combinées dont le nom de municipalité postale diffère du nom de la municipalité",
                expected(&[&["Fatima", "1"]]),
            ),
            (
                "Adresses combinées sur une rue avec discriminant",
                expected(&[&["Fatima", "1"]]),
            ),
            (
                "Adresses combinées dans OSM",
                expected(&[
                    &["Présente dans OSM", "2"],
                    &["À compléter dans OSM", "1"],
                    &["Absente d’OSM", "1"],
                    &["Non comparée à OSM (unité sur son propre point)", "1"],
                ]),
            ),
            (
                "Adresses non combinées, par raison",
                expected(&[
                    &["Absente du RQA", "2"],
                    &["Suffixe RQA à valider", "1"],
                    &["Absente du rôle foncier (RQA seulement)", "3"],
                ]),
            ),
            (
                "Décisions à la main",
                expected(&[
                    &["Ignorée (n’existe pas, n’existe plus ou autre raison)", "3"],
                    &["Reportée (nouveau bâtiment, en construction, à revérifier dans un an, etc.)", "1"],
                    &["Acceptée et combinée sans le rôle foncier", "1"],
                ]),
            ),
            ("Adresses ignorées (n’existe pas, n’existe plus ou autre raison)", expected(&[
                    &["10 Rue B", "Terrain vague"],
                    &["13 Rue B", "N’existe pas"],
                    &[
                        "14 Rue B",
                        "Terrain vague sans adresse du rôle foncier ni d’OSM (ignorée automatiquement)",
                    ],
                ])),
            ("Adresses reportées (nouveau bâtiment, en construction, à revérifier dans un an, etc.)", expected(&[&["11 Rue B", ""]])),
            (
                "Autres décisions à la main",
                expected(&[&["8 Rue A", "Acceptée et combinée sans le rôle foncier", "Parc"]]),
            ),
            ("Adresses signalées au RQA", expected(&[&["12 Rue B", "Suffixe 0"]])),
            (
                "Adresses signalées au MAMH (rôle foncier)",
                expected(&[&["11 Rue B", "N'existe plus"]]),
            ),
            (
                "Adresses non combinées sans décision ni signalement, à valider",
                expected(&[&["9 Rue B", "Absente du RQA"]]),
            ),
        ];
        for (title, expected_rows) in cases {
            assert_eq!(rows(&section, title), expected_rows, "{title}");
        }
    }
}
