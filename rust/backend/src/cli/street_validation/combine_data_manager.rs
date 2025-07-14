use anyhow::Result;
use colored::*;
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationSimplified, CombinedStreetValidationType,
};
use shared::types::{
    CombinedError, CombinedStreet, CombinedStreetIgnored, CombinedStreetMissingDiscriminator,
    CombinedStreetSimplified,
};
use std::collections::HashMap;

use crate::db::combined::combined_streets_errored::queries::{
    get_errored_by_normalized_by_municipality, insert_errored,
};
use crate::db::combined::combined_streets_ignored::queries::{
    get_ignored_by_normalized_by_municipality, insert_ignored,
};
use crate::db::combined::combined_streets_missing_discriminator::queries::{
    get_missing_discriminator_by_normalized_by_municipality, insert_missing_discriminator,
};
use crate::db::combined::queries::{
    get_combineds_simplified_by_municipality,
    get_validations_simplified_by_old_normalized_by_municipality, upsert_combined,
    upsert_validation,
};
use crate::utils::street_names::parse_street;

/// Struct to hold existing combined street data for a municipality
pub struct CombinedStreetGroup {
    pub combined_simplified_by_normalized: HashMap<String, CombinedStreetSimplified>,
    pub validations_simplified_by_old_normalized:
        HashMap<String, Vec<CombinedStreetValidationSimplified>>,
    pub ignored_by_normalized: HashMap<String, CombinedStreetIgnored>, // Normalized street names that are ignored
    pub errored_by_normalized: HashMap<String, CombinedError>, // Normalized street names that have errors
    pub missing_discriminator_by_normalized: HashMap<String, CombinedStreetMissingDiscriminator>, // Normalized street names that need discriminators
}

impl CombinedStreetGroup {
    /// Create a new empty instance
    pub fn new() -> Self {
        Self {
            combined_simplified_by_normalized: HashMap::new(),
            validations_simplified_by_old_normalized: HashMap::new(),
            ignored_by_normalized: HashMap::new(),
            errored_by_normalized: HashMap::new(),
            missing_discriminator_by_normalized: HashMap::new(),
        }
    }

    /// Check if a normalized street name exists in the combined streets
    pub fn has_combined(&self, normalized: &str) -> bool {
        self.combined_simplified_by_normalized
            .contains_key(normalized)
            || self
                .validations_simplified_by_old_normalized
                .contains_key(normalized)
    }

    /// Check if a normalized street is in the ignored list
    pub fn is_ignored(&self, normalized: &str) -> bool {
        self.ignored_by_normalized.contains_key(normalized)
    }

    /// Check if a normalized street is in the errored list
    pub fn is_errored(&self, normalized: &str) -> bool {
        self.errored_by_normalized.contains_key(normalized)
    }

    /// Check if a normalized street has missing discriminator
    pub fn has_missing_discriminator(&self, normalized: &str) -> bool {
        self.missing_discriminator_by_normalized
            .contains_key(normalized)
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
            || self
                .missing_discriminator_by_normalized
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

    // Fetch combined streets (already returns HashMap<String, CombinedStreetSimplified>)
    let combineds_simplified = get_combineds_simplified_by_municipality(municipality_code).await?;
    println!(
        "  {} existing combined streets loaded",
        combineds_simplified.len()
    );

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

    // Fetch errored street names for this municipality
    let erreds = get_errored_by_normalized_by_municipality(Some(municipality_code)).await?;
    println!("  {} errored street names loaded", erreds.len());

    // Fetch missing discriminators for this municipality
    let missing_discriminators =
        get_missing_discriminator_by_normalized_by_municipality(Some(municipality_code)).await?;
    println!(
        "  {} missing discriminators loaded",
        missing_discriminators.len()
    );

    Ok(CombinedStreetGroup {
        combined_simplified_by_normalized: combineds_simplified,
        validations_simplified_by_old_normalized: validations_simplified,
        ignored_by_normalized: ignoreds_map,
        errored_by_normalized: erreds,
        missing_discriminator_by_normalized: missing_discriminators,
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

            // Insert or update the street
            let (new_combined_id, query_operation) = upsert_combined(&new_combined).await?;

            let operation_verb = match query_operation {
                "insert" => "created",
                "update" => "updated",
                _ => "processed",
            };

            println!(
                "  {} Combined street {} with ID: {}",
                "✓".green(),
                operation_verb,
                new_combined_id
            );

            Some(new_combined_id)
        };

    // Parse the new street name if provided
    let new_normalized_parsed = if let Some(new_name) = new_normalized {
        Some(parse_street(new_name, municipality_code)?)
    } else {
        None
    };

    // Create validation record
    let validation = CombinedStreetValidation::new(
        action_type,
        municipality_code,
        Some(&parsed_street.normalized), // Use the parsed normalized name
        new_normalized_parsed
            .as_ref()
            .map(|p| p.normalized.as_str()),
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
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "  {} Street validation {} with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

    Ok(())
}

/// Save a street with all source-specific names
pub async fn save_perfect_match_combined_with_sources(
    street_name: &str,
    municipality_code: i32,
    property_registry_name: Option<&str>,
    openstreetmap_name: Option<&str>,
    aq_route_name: Option<&str>,
    stat_can_oda_name: Option<&str>,
    quebec_odonym_name: Option<&str>,
    dgeq_odonym_no_sequence: Option<i32>,
    alt_names: Vec<String>,
) -> Result<()> {
    let parsed_street = parse_street(street_name, municipality_code)?;

    // Create a combined street with all sources set to true
    let mut new_combined = CombinedStreet::new(&parsed_street).with_sources(
        true, // property_registry
        true, // quebec_odonyms
        true, // openstreetmap
        true, // stat_can_oda
        true, // dgeq
        true, // adresses_quebec
    );

    // Add source-specific names
    new_combined = new_combined.with_source_names(
        property_registry_name,
        openstreetmap_name,
        aq_route_name,
        stat_can_oda_name,
        quebec_odonym_name,
        dgeq_odonym_no_sequence,
    );

    // Add alternate names if any
    if !alt_names.is_empty() {
        new_combined = new_combined.with_alt_names(alt_names);
    }

    // Insert or update the street
    let (combined_id, combined_operation) = upsert_combined(&new_combined).await?;

    let operation_verb = match combined_operation {
        "insert" => "Creating new",
        "update" => "Updating existing",
        _ => "Processing",
    };

    println!(
        "  {} {} combined street for perfect match: {}",
        "✓".green(),
        operation_verb,
        street_name
    );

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
    let (validation_id, query_operation) = upsert_validation(&validation).await?;

    let validation_verb = match query_operation {
        "insert" => "saved",
        "update" => "updated",
        _ => "processed",
    };

    println!(
        "  {} Street validation {} with ID: {}",
        "✓".green(),
        validation_verb,
        validation_id
    );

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

/// Save a street as errored (needs correction at data source level)
pub async fn save_errored_street(
    street_name: &str,
    normalized: &str,
    municipality_code: i32,
    borough_code: Option<&str>,
    reason: Option<&str>,
    property_registry_name: Option<&str>,
    openstreetmap_name: Option<&str>,
    aq_route_name: Option<&str>,
    stat_can_oda_name: Option<&str>,
    quebec_odonym_name: Option<&str>,
    dgeq_odonym_no_sequence: Option<i32>,
    sources: (bool, bool, bool, bool, bool, bool),
) -> Result<()> {
    // Create a new errored street record
    let errored_street = CombinedError::new(normalized, municipality_code, borough_code, reason)
        .with_sources(
            sources.0, // property_registry
            sources.1, // quebec_odonyms
            sources.2, // openstreetmap
            sources.3, // stat_can_oda
            sources.4, // dgeq
            sources.5, // adresses_quebec
        )
        .with_source_names(
            property_registry_name,
            openstreetmap_name,
            aq_route_name,
            stat_can_oda_name,
            quebec_odonym_name,
            dgeq_odonym_no_sequence,
        );

    // Insert the errored street
    let id = insert_errored(&errored_street).await?;

    // Log the action
    println!(
        "  {} Street '{}' marked as errored for municipality {} with ID: {}",
        "✓".green(),
        street_name,
        municipality_code,
        id
    );

    Ok(())
}

/// Save a street as missing discriminator (needs discriminator to be added)
pub async fn save_missing_discriminator_street(
    street_name: &str,
    normalized: &str,
    municipality_code: i32,
) -> Result<()> {
    // Create a new missing discriminator street record
    let missing_discriminator =
        CombinedStreetMissingDiscriminator::new(normalized, municipality_code);

    // Insert the missing discriminator street
    let id = insert_missing_discriminator(&missing_discriminator).await?;

    // Log the action
    println!(
        "  {} Street '{}' marked as missing discriminator for municipality {} with ID: {}",
        "✓".green(),
        street_name,
        municipality_code,
        id
    );

    Ok(())
}

/// Delete all existing data for a street (combined, validations, ignored, errored)
/// This is used when editing a custom street to clear previous data before applying new actions
pub async fn delete_existing_street_data(normalized: &str, municipality_code: i32) -> Result<()> {
    println!(
        "  {} Deleting existing data for street: {}",
        "🗑️".yellow(),
        normalized
    );

    // Delete from combined_street_validations first (due to foreign key constraints)
    match crate::db::combined::queries::delete_validations_by_old_normalized(
        normalized,
        municipality_code,
    )
    .await
    {
        Ok(count) => {
            if count > 0 {
                println!("    {} Deleted {} validation records", "✓".green(), count);
            }
        }
        Err(e) => {
            println!(
                "    {} Warning: Error deleting validations: {}",
                "⚠️".yellow(),
                e
            );
        }
    }

    // Delete from combined_streets
    match crate::db::combined::queries::delete_combined_by_normalized(normalized, municipality_code)
        .await
    {
        Ok(count) => {
            if count > 0 {
                println!(
                    "    {} Deleted {} combined street records",
                    "✓".green(),
                    count
                );
            }
        }
        Err(e) => {
            println!(
                "    {} Warning: Error deleting combined streets: {}",
                "⚠️".yellow(),
                e
            );
        }
    }

    // Delete from combined_streets_ignored
    match crate::db::combined::combined_streets_ignored::queries::delete_ignored_by_normalized(
        normalized,
        Some(municipality_code),
    )
    .await
    {
        Ok(count) => {
            if count > 0 {
                println!(
                    "    {} Deleted {} ignored street records",
                    "✓".green(),
                    count
                );
            }
        }
        Err(e) => {
            println!(
                "    {} Warning: Error deleting ignored streets: {}",
                "⚠️".yellow(),
                e
            );
        }
    }

    // Delete from combined_errors
    match crate::db::combined::combined_streets_errored::queries::delete_errored_by_normalized(
        normalized,
        municipality_code,
    )
    .await
    {
        Ok(count) => {
            if count > 0 {
                println!(
                    "    {} Deleted {} errored street records",
                    "✓".green(),
                    count
                );
            }
        }
        Err(e) => {
            println!(
                "    {} Warning: Error deleting errored streets: {}",
                "⚠️".yellow(),
                e
            );
        }
    }

    // Delete from combined_streets_missing_discriminator
    match crate::db::combined::combined_streets_missing_discriminator::queries::delete_missing_discriminator_by_normalized(
        normalized,
        municipality_code,
    )
    .await
    {
        Ok(count) => {
            if count > 0 {
                println!(
                    "    {} Deleted {} missing discriminator records",
                    "✓".green(),
                    count
                );
            }
        }
        Err(e) => {
            println!(
                "    {} Warning: Error deleting missing discriminators: {}",
                "⚠️".yellow(),
                e
            );
        }
    }

    println!("  {} Existing data cleanup completed", "✅".green());
    Ok(())
}
