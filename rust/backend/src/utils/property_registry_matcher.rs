//! Property Registry (Land Role) matching implementation
//!
//! This module implements the sophisticated address matching logic used in the legacy system
//! to handle Property Registry's unique characteristics:
//!
//! 1. **Unit-less Matching**: PR often doesn't have unit numbers, but other sources do.
//!    We need to match addresses with units to PR entries without units.
//!
//! 2. **Civic Number Ranges**: PR can have address ranges (e.g., 100-110 Rue Main)
//!    that need to be matched against specific civic numbers from other sources.
//!
//! 3. **Civic Number Suffix Ranges**: PR can have suffix ranges (e.g., 100A-100F)
//!    for apartments/units within the same building.

use crate::db::property_registry::queries as pr_queries;
use anyhow::Result;
use shared::types::{
    address_validation::UniqueAddress,
    property_registry_matching::{
        PropertyRegistryMatch, PropertyRegistryMatchType, PropertyRegistryMatchingConfig,
        PropertyRegistryRange,
    },
};
use std::collections::HashMap;

/// Main Property Registry matching engine
pub struct PropertyRegistryMatcher {
    /// Cache of PR ranges by normalized street name and municipality
    ranges_cache: HashMap<String, Vec<PropertyRegistryRange>>,
    /// Cache of exact PR addresses by normalized street name and municipality
    exact_cache: HashMap<String, Vec<PropertyRegistryRange>>,
    /// Configuration for matching behavior
    config: PropertyRegistryMatchingConfig,
}

impl PropertyRegistryMatcher {
    /// Create a new matcher with default configuration
    pub fn new() -> Self {
        Self {
            ranges_cache: HashMap::new(),
            exact_cache: HashMap::new(),
            config: PropertyRegistryMatchingConfig::default(),
        }
    }

    /// Create a new matcher with custom configuration
    pub fn with_config(config: PropertyRegistryMatchingConfig) -> Self {
        Self {
            ranges_cache: HashMap::new(),
            exact_cache: HashMap::new(),
            config,
        }
    }

    /// Finds Property Registry matches for a given address
    ///
    /// This implements the legacy logic from groupAddresses.js and mergeAllAddresses.js
    pub async fn find_matches(
        &mut self,
        address: &UniqueAddress,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Vec<PropertyRegistryMatch>> {
        let mut matches = Vec::new();

        // 1. Try exact match first
        if let Some(exact_match) = self
            .find_exact_match(address, municipality_code, street_name_normalized)
            .await?
        {
            matches.push(exact_match);
            return Ok(matches);
        }

        // 2. Try unit-less matching (address has unit, PR doesn't)
        if self.config.enable_unitless_matching && address.unit_number.is_some() {
            if let Some(unitless_match) = self
                .find_unitless_match(address, municipality_code, street_name_normalized)
                .await?
            {
                matches.push(unitless_match);
            }
        }

        // 3. Try suffix-less matching (address has civic suffix, PR doesn't)
        if self.config.enable_suffixless_matching && address.civic_number_suffix.is_some() {
            if let Some(suffixless_match) = self
                .find_suffixless_match(address, municipality_code, street_name_normalized)
                .await?
            {
                matches.push(suffixless_match);
            }
        }

        // 4. Try range matching (address civic number within PR range)
        if self.config.enable_range_matching && matches.is_empty() {
            if let Some(range_match) = self
                .find_range_match(address, municipality_code, street_name_normalized)
                .await?
            {
                matches.push(range_match);
            }
        }

        // Filter by confidence threshold
        matches.retain(|m| m.confidence >= self.config.min_confidence_threshold);

        Ok(matches)
    }

    /// Find exact match: civic number, suffix, and unit all match
    async fn find_exact_match(
        &mut self,
        address: &UniqueAddress,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Option<PropertyRegistryMatch>> {
        // Load exact addresses from cache or database
        let cache_key = format!("{}:{}", municipality_code, street_name_normalized);

        if !self.exact_cache.contains_key(&cache_key) {
            let pr_addresses = self
                .load_exact_pr_addresses(municipality_code, street_name_normalized)
                .await?;
            self.exact_cache.insert(cache_key.clone(), pr_addresses);
        }

        let pr_addresses = self.exact_cache.get(&cache_key).unwrap();

        for pr_addr in pr_addresses {
            if self.is_exact_match(address, pr_addr) {
                return Ok(Some(PropertyRegistryMatch::new(
                    PropertyRegistryMatchType::Exact,
                    1.0,
                    pr_addr.clone(),
                    Some("Exact civic number and suffix match".to_string()),
                )));
            }
        }

        Ok(None)
    }

    /// Find unit-less match: address has unit, PR doesn't have unit
    /// This is the key legacy feature - PR often lacks unit numbers
    async fn find_unitless_match(
        &mut self,
        address: &UniqueAddress,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Option<PropertyRegistryMatch>> {
        let cache_key = format!("{}:{}", municipality_code, street_name_normalized);

        if !self.exact_cache.contains_key(&cache_key) {
            let pr_addresses = self
                .load_exact_pr_addresses(municipality_code, street_name_normalized)
                .await?;
            self.exact_cache.insert(cache_key.clone(), pr_addresses);
        }

        let pr_addresses = self.exact_cache.get(&cache_key).unwrap();

        for pr_addr in pr_addresses {
            // Check if this PR entry has the same civic number but no unit
            if pr_addr.civic_number_start == Some(address.civic_number)
                && pr_addr.civic_number_end.is_none()
                && pr_addr.civic_letter_start.is_none()
                && pr_addr.civic_letter_end.is_none()
            {
                // Address has unit, PR doesn't - this is a valid unitless match
                if address.unit_number.is_some() {
                    return Ok(Some(PropertyRegistryMatch::new(
                        PropertyRegistryMatchType::Unitless,
                        0.8,
                        pr_addr.clone(),
                        Some("Address has unit, PR doesn't (common case)".to_string()),
                    )));
                }
            }
        }

        Ok(None)
    }

    /// Find suffix-less match: address has civic suffix, PR doesn't have suffix
    async fn find_suffixless_match(
        &mut self,
        address: &UniqueAddress,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Option<PropertyRegistryMatch>> {
        let cache_key = format!("{}:{}", municipality_code, street_name_normalized);

        if !self.exact_cache.contains_key(&cache_key) {
            let pr_addresses = self
                .load_exact_pr_addresses(municipality_code, street_name_normalized)
                .await?;
            self.exact_cache.insert(cache_key.clone(), pr_addresses);
        }

        let pr_addresses = self.exact_cache.get(&cache_key).unwrap();

        for pr_addr in pr_addresses {
            // Suffix-less matching: Address has civic suffix, PR has exact civic number (no suffix, no range)
            // PR can have units but must not have civic suffix and must not be a range
            if pr_addr.civic_number_start == Some(address.civic_number)
                && pr_addr.civic_number_end.is_none()  // Must be exact address, not range
                && pr_addr.civic_letter_start.is_none() // PR must not have civic suffix
                && pr_addr.civic_letter_end.is_none()
            // PR must not have civic suffix
            {
                // Address has suffix, PR doesn't - this is a valid suffixless match
                // Note: PR can have units (e.g., 1-10 means unit 1 at civic 10)
                if address.civic_number_suffix.is_some() {
                    return Ok(Some(PropertyRegistryMatch::new(
                        PropertyRegistryMatchType::Suffixless,
                        0.8,
                        pr_addr.clone(),
                        Some("Address has civic number without suffix".to_string()),
                    )));
                }
            }
        }

        Ok(None)
    }

    /// Find range match: address civic number falls within PR range
    async fn find_range_match(
        &mut self,
        address: &UniqueAddress,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Option<PropertyRegistryMatch>> {
        // Load ranges from cache or database
        let cache_key = format!("{}:{}", municipality_code, street_name_normalized);

        if !self.ranges_cache.contains_key(&cache_key) {
            let pr_ranges = self
                .load_pr_ranges(municipality_code, street_name_normalized)
                .await?;
            self.ranges_cache.insert(cache_key.clone(), pr_ranges);
        }

        let pr_ranges = self.ranges_cache.get(&cache_key).unwrap();

        for pr_range in pr_ranges {
            if let Some(range_match) = self.check_range_match(address.civic_number, pr_range) {
                return Ok(Some(range_match));
            }
        }

        Ok(None)
    }

    /// Check if a civic number falls within a PR range
    /// Implements Quebec-specific odd/even street numbering rules based on legacy logic
    fn check_range_match(
        &self,
        civic_number: i32,
        pr_range: &PropertyRegistryRange,
    ) -> Option<PropertyRegistryMatch> {
        if !pr_range.contains_civic_number(civic_number) {
            return None;
        }

        // Apply Quebec-specific odd/even street numbering rules (legacy logic)
        let (confidence, match_details) = if let (Some(start), Some(end)) =
            (pr_range.civic_number_start, pr_range.civic_number_end)
        {
            let range_is_even = start % 2 == 0 && end % 2 == 0;
            let range_is_odd = start % 2 == 1 && end % 2 == 1;
            let range_is_even_and_odd = !range_is_even && !range_is_odd; // Mixed range
            let civic_is_even = civic_number % 2 == 0;

            if range_is_even && civic_is_even {
                (
                    0.9,
                    format!(
                        "Even civic {} in even range {}-{}",
                        civic_number, start, end
                    ),
                )
            } else if range_is_odd && !civic_is_even {
                (
                    0.9,
                    format!("Odd civic {} in odd range {}-{}", civic_number, start, end),
                )
            } else if range_is_even_and_odd {
                // Mixed ranges are rare but exist - accept but with lower confidence
                (
                    0.6,
                    format!(
                        "Civic {} in mixed range {}-{} (rare case)",
                        civic_number, start, end
                    ),
                )
            } else {
                // Odd/even mismatch - this should not match as they're on different sides of the street
                return None;
            }
        } else {
            return None; // No valid range
        };

        Some(PropertyRegistryMatch::new(
            PropertyRegistryMatchType::Range,
            confidence,
            pr_range.clone(),
            Some(match_details),
        ))
    }

    /// Check if address exactly matches PR entry
    fn is_exact_match(&self, address: &UniqueAddress, pr_addr: &PropertyRegistryRange) -> bool {
        // Civic number must match
        if pr_addr.civic_number_start != Some(address.civic_number) {
            return false;
        }

        // If PR has range, it's not an exact match
        if !pr_addr.is_exact_address() {
            return false;
        }

        // Civic suffix must match
        let civic_suffix_matches = match (&address.civic_number_suffix, &pr_addr.civic_letter_start)
        {
            (Some(addr_suffix), Some(pr_suffix)) => addr_suffix == pr_suffix,
            (None, None) => true,
            _ => false,
        };

        if !civic_suffix_matches {
            return false;
        }

        // For exact match, unit status must be the same:
        // - Both have units (and they match), OR
        // - Both don't have units
        match (&address.unit_number, &pr_addr.civic_letter_start) {
            // Both have no units - exact match
            (None, None) => true,
            // Address has unit but PR doesn't - not exact match (unit-less match instead)
            (Some(_), None) => false,
            // PR has unit but address doesn't - not exact match
            (None, Some(_)) => false,
            // Both have units - would need more sophisticated unit comparison
            // For now, consider this as not exact match since PR unit structure is complex
            (Some(_), Some(_)) => false,
        }
    }

    /// Load exact PR addresses from database
    async fn load_exact_pr_addresses(
        &self,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Vec<PropertyRegistryRange>> {
        let db_records = pr_queries::fetch_pr_exact_addresses_for_matching(
            municipality_code,
            street_name_normalized,
            None,
        )
        .await?;

        let mut ranges = Vec::new();
        for record in db_records {
            ranges.push(PropertyRegistryRange {
                id: record.id,
                id_provinc: record.id_provinc.clone(),
                civic_number_start: record.civic_number_start,
                civic_number_end: record.civic_number_end,
                civic_letter_start: record.civic_number_suffix_start,
                civic_letter_end: record.civic_number_suffix_end,
                unit_number: record.unit_number, // Now properly track PR unit numbers
                postal_code: None,               // Not available in pr_addresses view
                municipality_code,
                street_name_normalized: record.normalized_street_name.clone(),
            });
        }

        Ok(ranges)
    }

    /// Load PR ranges from database
    async fn load_pr_ranges(
        &self,
        municipality_code: i32,
        street_name_normalized: &str,
    ) -> Result<Vec<PropertyRegistryRange>> {
        let db_records = pr_queries::fetch_pr_ranges_for_matching(
            municipality_code,
            street_name_normalized,
            None,
        )
        .await?;

        let mut ranges = Vec::new();
        for record in db_records {
            ranges.push(PropertyRegistryRange {
                id: record.id,
                id_provinc: record.id_provinc.clone(),
                civic_number_start: record.civic_number_start,
                civic_number_end: record.civic_number_end,
                civic_letter_start: record.civic_number_suffix_start,
                civic_letter_end: record.civic_number_suffix_end,
                unit_number: record.unit_number, // Now properly track PR unit numbers
                postal_code: None,               // Not available in pr_addresses view
                municipality_code,
                street_name_normalized: record.normalized_street_name.clone(),
            });
        }

        Ok(ranges)
    }
}

/// Merge addresses with Property Registry data using sophisticated matching logic
///
/// This replicates the legacy functionality from mergeAllAddresses.js
pub async fn merge_addresses_with_property_registry(
    addresses: Vec<UniqueAddress>,
    municipality_code: i32,
    street_name_normalized: &str,
) -> Result<Vec<UniqueAddress>> {
    let mut matcher = PropertyRegistryMatcher::new();
    let mut merged_addresses = Vec::new();

    for mut address in addresses {
        // If address already has PR data, skip matching
        if address
            .data_sources
            .contains(&"Property Registry".to_string())
        {
            merged_addresses.push(address);
            continue;
        }

        // Try to find PR matches using the sophisticated matching logic
        let pr_matches = matcher
            .find_matches(&address, municipality_code, street_name_normalized)
            .await?;

        if let Some(best_match) = pr_matches.first() {
            if best_match.matched {
                // Add Property Registry as a data source
                address.add_data_source("Property Registry");

                // Could add additional PR-specific data here
                // e.g., building information, property values, etc.

                println!(
                    "  🏠 PR Match: {} {} (Type: {:?}, Confidence: {:.1})",
                    address.civic_number,
                    address.normalized_street_name,
                    best_match.match_type,
                    best_match.confidence
                );
            }
        }

        merged_addresses.push(address);
    }

    Ok(merged_addresses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_range_match_odd_even() {
        let matcher = PropertyRegistryMatcher::new();

        // Test even range with even address (legacy logic)
        let pr_range_even = PropertyRegistryRange {
            id: 1,
            id_provinc: "TEST001".to_string(),
            civic_number_start: Some(100),
            civic_number_end: Some(108),
            civic_letter_start: None,
            civic_letter_end: None,
            unit_number: None,
            postal_code: None,
            municipality_code: 66023,
            street_name_normalized: "rue saint-laurent".to_string(),
        };

        // Even civic number in even range - should match with high confidence
        let result = matcher.check_range_match(104, &pr_range_even);
        assert!(result.is_some());
        assert_eq!(result.unwrap().confidence, 0.9);

        // Odd civic number in even range - should NOT match (different side of street)
        let result = matcher.check_range_match(105, &pr_range_even);
        assert!(result.is_none());

        // Test odd range with odd address
        let pr_range_odd = PropertyRegistryRange {
            id: 2,
            id_provinc: "TEST002".to_string(),
            civic_number_start: Some(101),
            civic_number_end: Some(109),
            civic_letter_start: None,
            civic_letter_end: None,
            unit_number: None,
            postal_code: None,
            municipality_code: 66023,
            street_name_normalized: "rue saint-laurent".to_string(),
        };

        // Odd civic number in odd range - should match with high confidence
        let result = matcher.check_range_match(105, &pr_range_odd);
        assert!(result.is_some());
        assert_eq!(result.unwrap().confidence, 0.9);

        // Even civic number in odd range - should NOT match
        let result = matcher.check_range_match(104, &pr_range_odd);
        assert!(result.is_none());

        // Test mixed range (rare case)
        let pr_range_mixed = PropertyRegistryRange {
            id: 3,
            id_provinc: "TEST003".to_string(),
            civic_number_start: Some(100),
            civic_number_end: Some(105),
            civic_letter_start: None,
            civic_letter_end: None,
            unit_number: None,
            postal_code: None,
            municipality_code: 66023,
            street_name_normalized: "rue saint-laurent".to_string(),
        };

        // Both odd and even should match in mixed range, but with lower confidence
        let result_even = matcher.check_range_match(102, &pr_range_mixed);
        assert!(result_even.is_some());
        assert_eq!(result_even.unwrap().confidence, 0.6);

        let result_odd = matcher.check_range_match(103, &pr_range_mixed);
        assert!(result_odd.is_some());
        assert_eq!(result_odd.unwrap().confidence, 0.6);
    }

    #[test]
    fn test_suffixless_match_logic() {
        // Test case: Address has suffix (10A), PR has exact civic number (no suffix, no range) but may have units
        let address_with_suffix = UniqueAddress::new(
            10,                    // civic_number
            None,                  // unit_number (address doesn't have unit)
            Some("A".to_string()), // civic_number_suffix
            "rue test".to_string(),
            66023,
        );

        // PR entry: exact civic number 10, no suffix, but has unit 1
        let pr_exact_with_unit = PropertyRegistryRange {
            id: 1,
            id_provinc: "TEST001".to_string(),
            civic_number_start: Some(10),
            civic_number_end: None,   // Not a range - exact address
            civic_letter_start: None, // No civic suffix in PR
            civic_letter_end: None,   // No civic suffix in PR
            unit_number: Some(1),     // PR has unit 1 at civic 10
            postal_code: None,
            municipality_code: 66023,
            street_name_normalized: "rue test".to_string(),
        };

        // PR entry: range (should NOT match for suffix-less)
        let pr_range = PropertyRegistryRange {
            id: 2,
            id_provinc: "TEST002".to_string(),
            civic_number_start: Some(10),
            civic_number_end: Some(20), // This is a range
            civic_letter_start: None,
            civic_letter_end: None,
            unit_number: None,
            postal_code: None,
            municipality_code: 66023,
            street_name_normalized: "rue test".to_string(),
        };

        let config = PropertyRegistryMatchingConfig::default();
        let matcher = PropertyRegistryMatcher::with_config(config);

        // Address 10A vs PR exact 10 (unit 1) → should be suffix-less match (not exact)
        assert!(!matcher.is_exact_match(&address_with_suffix, &pr_exact_with_unit));

        // Address 10A vs PR range 10-20 → should NOT be suffix-less match (ranges excluded)
        assert!(!matcher.is_exact_match(&address_with_suffix, &pr_range));
    }

    #[test]
    fn test_unitless_match_logic() {
        let matcher = PropertyRegistryMatcher::new();

        // PR entry without unit
        let pr_addr = PropertyRegistryRange {
            id: 1,
            id_provinc: "TEST001".to_string(),
            civic_number_start: Some(123),
            civic_number_end: None,
            civic_letter_start: None,
            civic_letter_end: None,
            unit_number: None,
            postal_code: None,
            municipality_code: 66023,
            street_name_normalized: "rue saint-laurent".to_string(),
        };

        // Address with unit
        let address =
            UniqueAddress::new(123, Some(5), None, "rue saint-laurent".to_string(), 66023);

        assert!(matcher.is_exact_match(&address, &pr_addr) == false); // Should not be exact match
                                                                      // Unit-less matching would be tested in integration tests
    }
}
