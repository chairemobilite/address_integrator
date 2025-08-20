//! Property Registry matching types and structures
//!
//! This module defines the types used for sophisticated Property Registry address matching
//! including range handling, civic number suffixes, and unit-less matching logic.

use serde::{Deserialize, Serialize};

/// Represents a Property Registry address range or exact address
/// Used for matching logic that handles ranges, units, and civic suffixes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyRegistryRange {
    pub id: i32,
    pub id_provinc: String, // Property Registry unique identifier
    pub civic_number_start: Option<i32>,
    pub civic_number_end: Option<i32>,
    pub civic_letter_start: Option<String>,
    pub civic_letter_end: Option<String>,
    pub unit_number: Option<i32>, // Added to track PR unit numbers separately from civic suffixes
    pub postal_code: Option<String>,
    pub municipality_code: i32,
    pub street_name_normalized: String,
}

/// Result of a Property Registry matching operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyRegistryMatch {
    pub matched: bool,
    pub match_type: PropertyRegistryMatchType,
    pub confidence: f32,
    pub pr_address: PropertyRegistryRange,
    pub notes: Option<String>,
}

/// Types of Property Registry matches based on legacy logic
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PropertyRegistryMatchType {
    /// Exact match: civic number, suffix, and unit all match
    Exact,
    /// Unit-less match: address has unit but PR doesn't (common case)
    Unitless,
    /// Suffix-less match: address has civic suffix but PR doesn't  
    Suffixless,
    /// Range match: civic number falls within PR range
    Range,
    /// Suffix range match: civic suffix falls within PR suffix range
    SuffixRange,
}

impl PropertyRegistryRange {
    /// Check if a civic number falls within this range
    pub fn contains_civic_number(&self, civic_number: i32) -> bool {
        match (self.civic_number_start, self.civic_number_end) {
            (Some(start), Some(end)) => civic_number >= start && civic_number <= end,
            (Some(start), None) => civic_number == start,
            _ => false,
        }
    }

    /// Check if a civic letter falls within this range
    pub fn contains_civic_letter(&self, civic_letter: &str) -> bool {
        match (&self.civic_letter_start, &self.civic_letter_end) {
            (Some(start), Some(end)) => {
                if start == end {
                    civic_letter == start
                } else {
                    // Range of letters (e.g., A-F)
                    let start_char = start.chars().next().unwrap_or('A');
                    let end_char = end.chars().next().unwrap_or('Z');
                    let letter_char = civic_letter.chars().next().unwrap_or('A');
                    letter_char >= start_char && letter_char <= end_char
                }
            }
            (Some(start), None) => civic_letter == start,
            _ => false,
        }
    }

    /// Check if this represents an exact address (not a range)
    pub fn is_exact_address(&self) -> bool {
        // If PR has range, it's not an exact match
        if self.civic_number_end.is_some() && self.civic_number_end != self.civic_number_start {
            return false;
        }

        // If PR has letter range, it's not an exact match
        if self.civic_letter_end.is_some() && self.civic_letter_end != self.civic_letter_start {
            return false;
        }

        true
    }

    /// Check if this represents a numeric range
    pub fn is_numeric_range(&self) -> bool {
        self.civic_number_end.is_some() && self.civic_number_end != self.civic_number_start
    }

    /// Check if this represents a letter/suffix range
    pub fn is_suffix_range(&self) -> bool {
        self.civic_letter_end.is_some() && self.civic_letter_end != self.civic_letter_start
    }
}

impl PropertyRegistryMatch {
    /// Create a new match result
    pub fn new(
        match_type: PropertyRegistryMatchType,
        confidence: f32,
        pr_address: PropertyRegistryRange,
        notes: Option<String>,
    ) -> Self {
        Self {
            matched: true,
            match_type,
            confidence,
            pr_address,
            notes,
        }
    }

    /// Create a no-match result
    pub fn no_match() -> Self {
        Self {
            matched: false,
            match_type: PropertyRegistryMatchType::Exact, // Doesn't matter for no match
            confidence: 0.0,
            pr_address: PropertyRegistryRange {
                id: 0,
                id_provinc: String::new(),
                civic_number_start: None,
                civic_number_end: None,
                civic_letter_start: None,
                civic_letter_end: None,
                unit_number: None,
                postal_code: None,
                municipality_code: 0,
                street_name_normalized: String::new(),
            },
            notes: Some("No match found".to_string()),
        }
    }
}

/// Configuration for Property Registry matching behavior
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyRegistryMatchingConfig {
    /// Whether to enable unit-less matching (address has unit, PR doesn't)
    pub enable_unitless_matching: bool,
    /// Whether to enable suffix-less matching (address has suffix, PR doesn't)
    pub enable_suffixless_matching: bool,
    /// Whether to enable range matching (civic number within PR range)
    pub enable_range_matching: bool,
    /// Whether to enable suffix range matching (civic suffix within PR range)
    pub enable_suffix_range_matching: bool,
    /// Minimum confidence threshold for matches
    pub min_confidence_threshold: f32,
}

impl Default for PropertyRegistryMatchingConfig {
    fn default() -> Self {
        Self {
            enable_unitless_matching: true,
            enable_suffixless_matching: true,
            enable_range_matching: true,
            enable_suffix_range_matching: true,
            min_confidence_threshold: 0.8,
        }
    }
}
