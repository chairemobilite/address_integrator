//! Helper functions for advanced Property Registry matching in address queries

use anyhow::Result;
use shared::types::address_validation::UniqueAddress;
use std::collections::HashMap;

/// Find addresses that don't have Property Registry matches yet
pub fn find_addresses_without_pr_match(
    addresses: &HashMap<String, UniqueAddress>,
) -> Vec<UniqueAddress> {
    addresses
        .values()
        .filter(|addr| !addr.data_sources.contains("Property Registry"))
        .cloned()
        .collect()
}

/// Apply advanced Property Registry matching (unit-less and range matching)
pub async fn apply_advanced_pr_matching(
    addresses: Vec<UniqueAddress>,
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<HashMap<String, HashMap<String, String>>> {
    use crate::utils::property_registry_matcher::PropertyRegistryMatcher;

    let mut matcher = PropertyRegistryMatcher::new();
    let mut matches = HashMap::new();

    for address in addresses {
        // Try sophisticated matching
        let pr_match_results = matcher
            .find_matches(&address, municipality_code, normalized_street_name)
            .await?;

        if let Some(best_match) = pr_match_results.first() {
            if best_match.matched {
                let mut match_metadata = HashMap::new();
                let match_type_str = match best_match.match_type {
                    shared::types::property_registry_matching::PropertyRegistryMatchType::Exact => "exact_match",
                    shared::types::property_registry_matching::PropertyRegistryMatchType::Unitless => "match_without_unit",
                    shared::types::property_registry_matching::PropertyRegistryMatchType::Suffixless => "match_without_suffix",
                    shared::types::property_registry_matching::PropertyRegistryMatchType::Range => "match_civic_number_range",
                    shared::types::property_registry_matching::PropertyRegistryMatchType::SuffixRange => "match_suffix_range",
                };

                match_metadata.insert("match_type".to_string(), match_type_str.to_string());
                match_metadata.insert("confidence".to_string(), best_match.confidence.to_string());
                match_metadata.insert(
                    "pr_address_id".to_string(),
                    best_match.pr_address.id.to_string(),
                );
                match_metadata.insert(
                    "pr_id_provinc".to_string(),
                    best_match.pr_address.id_provinc.clone(),
                );

                if let Some(notes) = &best_match.notes {
                    match_metadata.insert("notes".to_string(), notes.clone());
                }

                matches.insert(address.get_unique_key(), match_metadata);

                println!(
                    "    Advanced PR Match: {} {} (Type: {}, Confidence: {:.1})",
                    address.civic_number,
                    address.normalized_street_name,
                    match_type_str,
                    best_match.confidence
                );
            }
        }
    }

    Ok(matches)
}
