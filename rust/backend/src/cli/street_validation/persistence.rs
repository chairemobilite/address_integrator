use anyhow::Result;
use colored::*;
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationType,
};
use shared::types::{CombinedStreet, CombinedStreetIgnored};
use std::collections::HashMap;

use crate::db::combined::combined_streets_ignored::queries::{
    get_ignored_street_names_by_street_name_by_municipality, insert_ignored_street_name,
};
use crate::db::combined::queries::{
    get_combined_street_validations_by_street_name_by_municipality,
    get_combined_streets_by_municipality, insert_combined_street,
    record_combined_street_validation,
};
use crate::utils::street_name_comparison::extract_street_components;

/// Struct to hold existing combined street data for a municipality
pub struct MunicipalityStreetData {
    pub combined_streets: HashMap<String, CombinedStreet>,
    pub street_validations: HashMap<String, Vec<CombinedStreetValidation>>,
    pub ignored_streets: HashMap<String, CombinedStreetIgnored>, // Normalized street names that are ignored
}

impl MunicipalityStreetData {
    /// Create a new empty instance
    pub fn new() -> Self {
        Self {
            combined_streets: HashMap::new(),
            street_validations: HashMap::new(),
            ignored_streets: HashMap::new(),
        }
    }

    /// Check if a street exists in the combined streets
    pub fn has_street(&self, normalized_name: &str) -> bool {
        self.combined_streets.contains_key(normalized_name)
    }

    /// Check if a street is in the ignored list
    pub fn is_ignored(&self, normalized_name: &str) -> bool {
        self.ignored_streets.contains_key(normalized_name)
    }

    /// Get a street by its normalized name
    pub fn get_street(&self, normalized_name: &str) -> Option<&CombinedStreet> {
        self.combined_streets.get(normalized_name)
    }

    /// Get validations for a street
    pub fn get_validations_for_street(
        &self,
        street_name: &str,
    ) -> Option<&Vec<CombinedStreetValidation>> {
        self.street_validations.get(street_name)
    }
}

/// Load existing street data for a municipality
pub async fn load_municipality_street_data(
    municipality_code: i32,
) -> Result<MunicipalityStreetData> {
    println!(
        "Loading existing street data for municipality {}...",
        municipality_code
    );

    // Fetch combined streets
    let streets = get_combined_streets_by_municipality(municipality_code).await?;
    println!("  {} existing combined streets loaded", streets.len());

    // Create a HashMap for faster lookups
    let streets_map: HashMap<String, CombinedStreet> = streets
        .into_iter()
        .map(|street| (street.normalized_street_name.clone(), street))
        .collect();

    // Fetch street validations
    let validations =
        get_combined_street_validations_by_street_name_by_municipality(municipality_code).await?;
    println!("  {} existing street validations loaded", validations.len());

    // Fetch ignored street names (both global and municipality-specific)
    let ignored_streets =
        get_ignored_street_names_by_street_name_by_municipality(Some(municipality_code)).await?;
    println!("  {} ignored street names loaded", ignored_streets.len());

    // Create a HashMap of normalized ignored street names
    let ignored_streets_map: HashMap<String, CombinedStreetIgnored> = ignored_streets
        .into_iter()
        .map(|(street_name, street)| (street_name, street))
        .collect();

    Ok(MunicipalityStreetData {
        combined_streets: streets_map,
        street_validations: validations,
        ignored_streets: ignored_streets_map,
    })
}

/// Save a street validation action to the database
pub async fn save_street_validation(
    street_name: &str,
    normalized_name: &str,
    action_type: CombinedStreetValidationType,
    municipality_code: i32,
    new_name: Option<&str>,
    action_details: Option<&str>,
    sources: (bool, bool, bool, bool, bool, bool),
    existing_data: &MunicipalityStreetData,
) -> Result<()> {
    // Extract street components for proper storage
    let (normalized, generic, specific, determinant, orientation, number, number_suffix) =
        extract_street_components(street_name);

    // Check if we have an existing street
    let combined_street_id =
        if let Some(existing_street) = existing_data.get_street(normalized_name) {
            // Update existing street if needed
            existing_street.id
        } else {
            // Create a new combined street
            let new_street = CombinedStreet::new(
                street_name,
                &normalized,
                generic.as_deref(),
                specific.as_deref(),
                determinant.as_deref(),
                orientation.as_deref(),
                Some(municipality_code),
                number,
                number_suffix.as_deref(),
            )
            .with_sources(
                sources.0, // property_registry
                sources.1, // quebec_odonyms
                sources.2, // openstreetmap
                sources.3, // stat_can_oda
                sources.4, // dgeq
                sources.5, // adresses_quebec
            );

            // Insert the new street
            let street_id = insert_combined_street(&new_street).await?;
            Some(street_id)
        };

    // Create validation record
    let validation =
        CombinedStreetValidation::new(action_type, municipality_code, Some(street_name), new_name)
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
    let validation = if let Some(id) = combined_street_id {
        validation.with_combined_street_id(id)
    } else {
        validation
    };

    // Save the validation
    let validation_id = record_combined_street_validation(&validation).await?;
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
    existing_data: &MunicipalityStreetData,
) -> Result<()> {
    // Extract street components for proper storage
    let (normalized, generic, specific, determinant, orientation, number, number_suffix) =
        extract_street_components(street_name);

    // Check if we have an existing street
    if !existing_data.has_street(&normalized) {
        println!(
            "  {} Creating new combined street for perfect match: {}",
            "✓".green(),
            street_name
        );

        // Create a new combined street with all sources set to true
        let new_street = CombinedStreet::new(
            street_name,
            &normalized,
            generic.as_deref(),
            specific.as_deref(),
            determinant.as_deref(),
            orientation.as_deref(),
            Some(municipality_code),
            number,
            number_suffix.as_deref(),
        )
        .with_sources(
            true, // property_registry
            true, // quebec_odonyms
            true, // openstreetmap
            true, // stat_can_oda
            true, // dgeq
            true, // adresses_quebec
        );

        // Insert the new street
        let street_id = insert_combined_street(&new_street).await?;

        // Create a "keep" validation record for this perfect match
        let validation = CombinedStreetValidation::new(
            CombinedStreetValidationType::Keep,
            municipality_code,
            Some(street_name),
            None,
        )
        .with_related_sources(true, true, true, true, true, true)
        .with_action_details("Perfect match across all sources")
        .with_combined_street_id(street_id);

        // Save the validation
        let validation_id = record_combined_street_validation(&validation).await?;
        println!(
            "  {} Street validation saved with ID: {}",
            "✓".green(),
            validation_id
        );
    } else {
        println!(
            "  {} Street already exists in database: {}",
            "ℹ️".blue(),
            street_name
        );
    }

    Ok(())
}

/// Save a street as ignored (either globally or for a specific municipality)
pub async fn save_ignored_street(
    street_name: &str,
    normalized_name: &str,
    municipality_code: Option<i32>,
    reason: Option<&str>,
) -> Result<()> {
    // Create a new ignored street record
    let ignored_street = if let Some(code) = municipality_code {
        CombinedStreetIgnored::for_municipality(normalized_name, code, reason)
    } else {
        CombinedStreetIgnored::global(normalized_name, reason)
    };

    // Insert the ignored street
    let id = insert_ignored_street_name(&ignored_street).await?;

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
