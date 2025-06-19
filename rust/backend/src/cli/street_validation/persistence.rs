use anyhow::Result;
use colored::*;
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationType,
};
use shared::types::CombinedStreet;
use std::collections::HashMap;

use crate::db::combined::queries::{
    get_combined_street_validations_by_municipality, get_combined_streets_by_municipality,
    insert_combined_street, insert_or_update_combined_street, record_combined_street_validation,
};
use crate::utils::street_name_comparison::extract_street_components;

/// Struct to hold existing combined street data for a municipality
pub struct MunicipalityStreetData {
    pub combined_streets: HashMap<String, CombinedStreet>,
    pub street_validations: Vec<CombinedStreetValidation>,
}

impl MunicipalityStreetData {
    /// Create a new empty instance
    pub fn new() -> Self {
        Self {
            combined_streets: HashMap::new(),
            street_validations: Vec::new(),
        }
    }

    /// Check if a street exists in the combined streets
    pub fn has_street(&self, normalized_name: &str) -> bool {
        self.combined_streets.contains_key(normalized_name)
    }

    /// Get a street by its normalized name
    pub fn get_street(&self, normalized_name: &str) -> Option<&CombinedStreet> {
        self.combined_streets.get(normalized_name)
    }

    /// Get validations for a street
    pub fn get_validations_for_street(&self, street_name: &str) -> Vec<&CombinedStreetValidation> {
        self.street_validations
            .iter()
            .filter(|v| v.old_name.as_deref() == Some(street_name))
            .collect()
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
    let validations = get_combined_street_validations_by_municipality(municipality_code).await?;
    println!("  {} existing street validations loaded", validations.len());

    Ok(MunicipalityStreetData {
        combined_streets: streets_map,
        street_validations: validations,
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
