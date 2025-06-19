use anyhow::Result;
use colored::*;
use shared::types::CombinedStreet;

use crate::{
    db::combined::queries::insert_combined_street,
    utils::street_name_comparison::{normalize_street_name, StreetNameComparer},
};

use super::street_name_validation::AllStreetNames;

pub async fn process_perfect_matches(
    streets_in_all_sources: &[String],
    street_data: &AllStreetNames,
    comparer: &StreetNameComparer,
    municipality_code: i32,
) -> Result<()> {
    println!("\n{}", "🤖 Automating perfect matches...".bold().purple());
    for street_name in streets_in_all_sources {
        let parsed = comparer.parse(street_name);

        // Find original names and IDs from each source
        let pr_street = street_data
            .property_registry
            .iter()
            .find(|s| normalize_street_name(&s.street_name) == *street_name);
        let qo_street = street_data
            .quebec_odonyms
            .iter()
            .find(|s| normalize_street_name(&s.street_name) == *street_name);
        let osm_street = street_data
            .openstreetmap
            .iter()
            .find(|s| normalize_street_name(&s.street_name) == *street_name);
        let oda_street = street_data
            .stat_can_oda
            .iter()
            .find(|s| normalize_street_name(&s.street_name) == *street_name);
        let dgeq_street = street_data
            .dgeq
            .iter()
            .find(|s| normalize_street_name(&s.street_name) == *street_name);
        let aq_street = street_data
            .adresses_quebec
            .iter()
            .find(|s| normalize_street_name(&s.street_name) == *street_name);

        let combined_street = CombinedStreet::new(
            street_name,
            &parsed.normalized,
            parsed.generic.as_deref(),
            &parsed.specific,
            parsed.determinant.as_deref(),
            parsed.orientation.as_deref(),
            Some(municipality_code),
        )
        .with_sources(true, true, true, true, true, true)
        .with_source_names(
            pr_street.map(|s| s.street_name.as_str()),
            osm_street.map(|s| s.street_name.as_str()),
            aq_street.map(|s| s.street_name.as_str()),
            oda_street.map(|s| s.street_name.as_str()),
            qo_street.map(|s| s.street_name.as_str()),
            dgeq_street.map(|s| s.no_sequence),
        )
        .with_numeric_properties(
            parsed.is_number,
            parsed.number,
            parsed.number_suffix.as_deref(),
        )
        .with_alt_names(osm_street.map(|s| s.alt_names.clone()).unwrap_or_default());

        match insert_combined_street(&combined_street).await {
            Ok(id) => {
                println!(
                    "   {} Added '{}' to combined streets (ID: {})",
                    "✔".green(),
                    street_name.cyan(),
                    id
                );
            }
            Err(e) => {
                println!(
                    "   {} Failed to add '{}': {}",
                    "❌".red(),
                    street_name.red(),
                    e
                );
            }
        }
    }
    Ok(())
}
