use anyhow::Result;
use colored::*;
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationSimplified, CombinedStreetValidationType,
};
use shared::types::{CombinedStreet, CombinedStreetIgnored, CombinedStreetSimplified};
use std::collections::HashMap;

use crate::db::combined::combined_streets_ignored::queries::{
    get_ignored_by_normalized_by_municipality, insert_ignored,
};
use crate::db::combined::queries::{
    get_combineds_simplified_by_municipality,
    get_validations_simplified_by_old_normalized_by_municipality, insert_validation,
    upsert_combined,
};
use crate::utils::street_names::parse_street;

/// Struct to hold existing combined street data for a municipality
pub struct CombinedStreetGroup {
    pub combined_simplified_by_normalized: HashMap<String, CombinedStreetSimplified>,
    pub validations_simplified_by_old_normalized:
        HashMap<String, Vec<CombinedStreetValidationSimplified>>,
    pub ignored_by_normalized: HashMap<String, CombinedStreetIgnored>, // Normalized street names that are ignored
}

impl CombinedStreetGroup {
    /// Create a new empty instance
    pub fn new() -> Self {
        Self {
            combined_simplified_by_normalized: HashMap::new(),
            validations_simplified_by_old_normalized: HashMap::new(),
            ignored_by_normalized: HashMap::new(),
        }
    }

    /// Check if a normalized street name exists in the combined streets
    pub fn has_combined(&self, normalized: &str) -> bool {
        self.combined_simplified_by_normalized
            .contains_key(normalized)
    }

    /// Check if a normalized street is in the ignored list
    pub fn is_ignored(&self, normalized: &str) -> bool {
        self.ignored_by_normalized.contains_key(normalized)
    }

    /// Get a street by its normalized name
    pub fn get_combined_simplified(&self, normalized: &str) -> Option<&CombinedStreetSimplified> {
        self.combined_simplified_by_normalized.get(normalized)
    }

    /// Get validations for a street
    pub fn get_validations_simplified_for_old_normalized(
        &self,
        old_normalized: &str,
    ) -> Option<&Vec<CombinedStreetValidationSimplified>> {
        self.validations_simplified_by_old_normalized
            .get(old_normalized)
    }

    /// Check if a street has existing validation actions (any except ignore)
    /// ignored streets are saved in a separate table
    /// This is used to avoid showing streets again in the validation workflow
    pub fn has_validation_actions(&self, old_normalized: &str) -> bool {
        self.validations_simplified_by_old_normalized
            .contains_key(old_normalized)
    }
}

/// Load existing street data for a municipality
pub async fn get_combined_group_for_municipality(
    municipality_code: i32,
) -> Result<CombinedStreetGroup> {
    println!();
    println!(
        "Loading existing street data for municipality {}...",
        municipality_code
    );

    // Fetch combined streets
    let streets = get_combineds_simplified_by_municipality(municipality_code).await?;
    println!("  {} existing combined streets loaded", streets.len());

    // Create a HashMap for faster lookups
    let combineds_simplified: HashMap<String, CombinedStreetSimplified> = streets
        .into_iter()
        .map(|combined| {
            (
                combined.normalized.clone(),
                CombinedStreetSimplified {
                    id: combined.id,
                    municipality_code: combined.municipality_code,
                    borough_code: combined.borough_code,
                    normalized: combined.normalized,
                },
            )
        })
        .collect();

    // Fetch street validations
    let validations_simplified =
        get_validations_simplified_by_old_normalized_by_municipality(municipality_code).await?;
    println!(
        "  {} existing street validations loaded",
        validations_simplified.len()
    );

    // Fetch ignored street names (both global and municipality-specific)
    let ignoreds = get_ignored_by_normalized_by_municipality(Some(municipality_code)).await?;
    println!("  {} ignored street names loaded", ignoreds.len());

    // Create a HashMap of normalized ignored street names
    let ignoreds_map: HashMap<String, CombinedStreetIgnored> = ignoreds
        .into_iter()
        .map(|(street_name, street)| (street_name, street))
        .collect();

    Ok(CombinedStreetGroup {
        combined_simplified_by_normalized: combineds_simplified,
        validations_simplified_by_old_normalized: validations_simplified,
        ignored_by_normalized: ignoreds_map,
    })
}

/// Save a street validation action to the database
pub async fn save_street_validation(
    street_name: &str,
    normalized: &str,
    action_type: CombinedStreetValidationType,
    municipality_code: i32,
    new_normalized: Option<&str>,
    action_details: Option<&str>,
    sources: (bool, bool, bool, bool, bool, bool),
    combined_group: &CombinedStreetGroup,
) -> Result<()> {
    // Extract street components for proper storage

    let parsed_street = parse_street(street_name, municipality_code)?;

    // Check if we have an existing street
    let combined_id =
        if let Some(existing_combined) = combined_group.get_combined_simplified(normalized) {
            // Update existing street if needed
            existing_combined.id
        } else {
            // Create a new combined street
            let new_combined = CombinedStreet::new(&parsed_street).with_sources(
                sources.0, // property_registry
                sources.1, // quebec_odonyms
                sources.2, // openstreetmap
                sources.3, // stat_can_oda
                sources.4, // dgeq
                sources.5, // adresses_quebec
            );

            // Insert the new street
            let new_combined_id = upsert_combined(&new_combined).await?;
            Some(new_combined_id)
        };

    // Create validation record
    let validation = CombinedStreetValidation::new(
        action_type,
        municipality_code,
        Some(normalized),
        new_normalized,
    )
    .with_related_sources(
        sources.0, // property_registry
        sources.1, // quebec_odonyms
        sources.2, // openstreetmap
        sources.3, // stat_can_oda
        sources.4, // dgeq
        sources.5, // adresses_quebec
    );

    // Add action details if provided
    let validation = if let Some(details) = action_details {
        validation.with_action_details(details)
    } else {
        validation
    };

    // Add combined street ID if available
    let validation = if let Some(id) = combined_id {
        validation.with_combined_id(id)
    } else {
        validation
    };

    // Save the validation
    let validation_id = insert_validation(&validation).await?;
    println!(
        "  {} Street validation saved with ID: {}",
        "✓".green(),
        validation_id
    );

    Ok(())
}

/// Save a street that is present in all sources
pub async fn save_perfect_match_street(
    street_name: &str,
    municipality_code: i32,
    existing_data: &CombinedStreetGroup,
) -> Result<()> {
    // Extract street components for proper storage
    let parsed_street = parse_street(street_name, municipality_code)?;

    // Check if we have an existing street
    if !existing_data.has_combined(&parsed_street.normalized) {
        println!(
            "  {} Creating new combined street for perfect match: {}",
            "✓".green(),
            street_name
        );

        // Create a new combined street with all sources set to true
        let new_combined = CombinedStreet::new(&parsed_street).with_sources(
            true, // property_registry
            true, // quebec_odonyms
            true, // openstreetmap
            true, // stat_can_oda
            true, // dgeq
            true, // adresses_quebec
        );

        // Insert the new street
        let combined_id = upsert_combined(&new_combined).await?;

        // Create a "keep" validation record for this perfect match
        let validation = CombinedStreetValidation::new(
            CombinedStreetValidationType::Keep,
            municipality_code,
            Some(&parsed_street.normalized),
            None,
        )
        .with_related_sources(true, true, true, true, true, true)
        .with_action_details("Perfect match across all sources")
        .with_combined_id(combined_id);

        // Save the validation
        let validation_id = insert_validation(&validation).await?;
        println!(
            "  {} Street validation saved with ID: {}",
            "✓".green(),
            validation_id
        );
    } else {
        println!("  Street already exists in database: {}", street_name);
    }

    Ok(())
}

/// Save a street as ignored (either globally or for a specific municipality)
pub async fn save_ignored_street(
    street_name: &str,
    normalized: &str,
    municipality_code: Option<i32>,
    reason: Option<&str>,
) -> Result<()> {
    // Create a new ignored street record
    let ignored_street = if let Some(code) = municipality_code {
        CombinedStreetIgnored::for_municipality(normalized, code, reason)
    } else {
        CombinedStreetIgnored::global(normalized, reason)
    };

    // Insert the ignored street
    let id = insert_ignored(&ignored_street).await?;

    // Log the action
    if let Some(code) = municipality_code {
        println!(
            "  {} Street '{}' added to ignored list for municipality {} with ID: {}",
            "✓".green(),
            street_name,
            code,
            id
        );
    } else {
        println!(
            "  {} Street '{}' added to global ignored list with ID: {}",
            "✓".green(),
            street_name,
            id
        );
    }

    Ok(())
}
