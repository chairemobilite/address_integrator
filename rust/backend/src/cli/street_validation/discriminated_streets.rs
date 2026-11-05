//! Streets with a discriminator in the RQRR (e.g. `Chemin Boudreau (Havre-Aubert)`, a street name shared
//! by several former municipalities of a merged municipality) whose name has no discriminator in the
//! sources without discriminators (property registry, DGEQ, Statistics Canada ODA): the street of these
//! sources is moved to each RQRR street, so they are in all the required sources. Their features are then
//! linked to the nearest one by the geometry (see `link_sources`).

use std::collections::HashMap;

use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};

/// Parsed street sources without discriminator, see `AllParsedStreetsByDataSource`
const SOURCES_WITHOUT_DISCRIMINATOR: [&str; 3] =
    ["Property Registry", "DGEQ", "Statistics Canada ODA"];

/// Normalized names of the RQRR streets with a discriminator, by normalized name without it, when the
/// RQRR has no street with the name without discriminator (otherwise a street to split, see
/// `get_keys_to_check`)
fn discriminated_by_base(
    all_parsed: &AllParsedStreetsByDataSource,
) -> HashMap<String, Vec<String>> {
    let Some(rqrr) = all_parsed.get("RQRR") else {
        return HashMap::new();
    };
    let mut by_base: HashMap<String, Vec<String>> = HashMap::new();
    for (normalized, parsed) in rqrr {
        let base = parsed
            .discriminator_normalized
            .as_ref()
            .and_then(|discriminator| normalized.strip_suffix(&format!(" ({discriminator})")));
        if let Some(base) = base.filter(|base| !rqrr.contains_key(*base)) {
            by_base
                .entry(base.to_string())
                .or_default()
                .push(normalized.clone());
        }
    }
    by_base
}

/// Move the street `base` of `streets` to each of the `discriminated` names
pub(crate) fn spread<T: Clone>(
    streets: &mut HashMap<String, T>,
    by_base: &HashMap<String, Vec<String>>,
) {
    for (base, discriminated) in by_base {
        if let Some(street) = streets.remove(base) {
            for normalized in discriminated {
                streets
                    .entry(normalized.clone())
                    .or_insert_with(|| street.clone());
            }
        }
    }
}

/// Move the streets without discriminator of the sources without discriminators to the RQRR streets with
/// a discriminator of the same name (see the module documentation)
pub fn spread_to_discriminated(
    all_streets: &mut AllStreetsByDataSource,
    all_parsed: &mut AllParsedStreetsByDataSource,
) {
    let by_base = discriminated_by_base(all_parsed);
    for source in SOURCES_WITHOUT_DISCRIMINATOR {
        if let Some(streets) = all_parsed.get_mut(source) {
            spread(streets, &by_base);
        }
    }
    spread(&mut all_streets.property_registry, &by_base);
    spread(&mut all_streets.dgeq, &by_base);
    spread(&mut all_streets.stat_can_oda, &by_base);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::street_names::parse_street;

    /// Parsed streets of each source, by normalized name
    fn parsed(sources: &[(&str, &[&str])]) -> AllParsedStreetsByDataSource {
        sources
            .iter()
            .map(|(source, names)| {
                let streets = names
                    .iter()
                    .map(|name| {
                        let parsed = parse_street(name, 1023).unwrap();
                        (parsed.normalized.clone(), parsed)
                    })
                    .collect();
                (source.to_string(), streets)
            })
            .collect()
    }

    #[test]
    fn test_spread_to_discriminated() {
        /// (description, RQRR names, property registry names, expected property registry normalized names)
        type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);
        let cases: [Case; 4] = [
            (
                "moved to each RQRR street with a discriminator",
                &["Chemin Boudreau (Havre-Aubert)", "Chemin Boudreau (Fatima)"],
                &["Chemin Boudreau"],
                &["chemin boudreau (fatima)", "chemin boudreau (havre-aubert)"],
            ),
            (
                "kept when the RQRR has the name without discriminator",
                &["Chemin Boudreau (Havre-Aubert)", "Chemin Boudreau"],
                &["Chemin Boudreau"],
                &["chemin boudreau"],
            ),
            (
                "other name unchanged",
                &["Chemin Boudreau (Havre-Aubert)"],
                &["Chemin Cormier"],
                &["chemin cormier"],
            ),
            (
                "RQRR without discriminator",
                &["Chemin Boudreau"],
                &["Chemin Boudreau"],
                &["chemin boudreau"],
            ),
        ];
        for (description, rqrr, pr, expected) in cases {
            let mut all_parsed = parsed(&[("RQRR", rqrr), ("Property Registry", pr)]);
            let mut all_streets = AllStreetsByDataSource::default();
            spread_to_discriminated(&mut all_streets, &mut all_parsed);
            let mut pr_names: Vec<&String> = all_parsed["Property Registry"].keys().collect();
            pr_names.sort();
            assert_eq!(pr_names, expected, "{description}");
        }
    }
}
