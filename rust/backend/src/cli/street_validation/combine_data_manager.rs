use anyhow::Result;
use colored::*;
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationSimplified, CombinedStreetValidationType,
};
use shared::types::CombinedStreet;
use std::collections::HashMap;

use crate::db::combined::queries::{
    get_combined_streets_by_municipality, get_global_ignored_combined_streets,
    get_validations_simplified_by_old_normalized_by_municipality, upsert_combined,
    upsert_street_ignored_globally, upsert_validation,
};
use crate::utils::street_names::parse_street;

/// Struct to hold existing combined street data for a municipality
pub struct CombinedStreetGroup {
    pub combined_streets_by_normalized: HashMap<String, CombinedStreet>,
    pub validations_simplified_by_old_normalized:
        HashMap<String, Vec<CombinedStreetValidationSimplified>>,
    pub municipality_code: i32,
}

impl CombinedStreetGroup {
    /// Create a new empty instance
    pub fn new(municipality_code: i32) -> Self {
        Self {
            combined_streets_by_normalized: HashMap::new(),
            validations_simplified_by_old_normalized: HashMap::new(),
            municipality_code,
        }
    }

    /// Check if a normalized street name exists in the combined streets
    pub fn has_combined(&self, normalized: &str) -> bool {
        self.combined_streets_by_normalized.contains_key(normalized)
            || self
                .validations_simplified_by_old_normalized
                .contains_key(normalized)
    }

    /// Check if a normalized street is in the ignored list
    pub fn is_ignored(&self, normalized: &str) -> bool {
        self.combined_streets_by_normalized
            .get(normalized)
            .map(|street| street.is_ignored)
            .unwrap_or(false)
    }

    /// Check if a normalized street is in the errored list
    pub fn is_errored(&self, normalized: &str) -> bool {
        self.combined_streets_by_normalized
            .get(normalized)
            .map(|street| street.is_errored)
            .unwrap_or(false)
    }

    /// Check if a normalized street has missing discriminator
    pub fn has_missing_discriminator(&self, normalized: &str) -> bool {
        self.combined_streets_by_normalized
            .get(normalized)
            .map(|street| street.is_missing_discriminator)
            .unwrap_or(false)
    }

    /// Get a street by its normalized name
    pub fn get_combined_street(&self, normalized: &str) -> Option<&CombinedStreet> {
        self.combined_streets_by_normalized.get(normalized)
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
    /// This includes validation records or missing discriminator status
    /// This is used to avoid showing streets again in the validation workflow
    pub fn has_validation_actions(&self, old_normalized: &str) -> bool {
        self.validations_simplified_by_old_normalized
            .contains_key(old_normalized)
            || self.has_missing_discriminator(old_normalized)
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

    // Fetch combined streets with all status flags
    let mut combined_streets = get_combined_streets_by_municipality(municipality_code).await?;

    // Also fetch global ignore/error/missing discriminator records
    let global_ignored_streets = get_global_ignored_combined_streets().await?;
    println!(
        "  {} existing combined streets loaded ({} municipality-specific + {} global)",
        combined_streets.len() + global_ignored_streets.len(),
        combined_streets.len(),
        global_ignored_streets.len()
    );

    // Add global streets to the list
    combined_streets.extend(global_ignored_streets);

    // Convert to HashMap by normalized name
    // Note: Municipality-specific records will override global ones with same normalized name
    let combined_streets_by_normalized: HashMap<String, CombinedStreet> = combined_streets
        .into_iter()
        .map(|street| (street.normalized.clone(), street))
        .collect();

    // Count status flags for logging
    let ignored_count = combined_streets_by_normalized
        .values()
        .filter(|s| s.is_ignored)
        .count();
    let errored_count = combined_streets_by_normalized
        .values()
        .filter(|s| s.is_errored)
        .count();
    let missing_disc_count = combined_streets_by_normalized
        .values()
        .filter(|s| s.is_missing_discriminator)
        .count();

    println!("  {} ignored street names loaded", ignored_count);
    println!("  {} errored street names loaded", errored_count);
    println!("  {} missing discriminators loaded", missing_disc_count);

    // Fetch street validations
    let validations_simplified =
        get_validations_simplified_by_old_normalized_by_municipality(municipality_code).await?;
    println!(
        "  {} existing street validations loaded",
        validations_simplified.len()
    );

    Ok(CombinedStreetGroup {
        combined_streets_by_normalized,
        validations_simplified_by_old_normalized: validations_simplified,
        municipality_code,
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
        if let Some(existing_combined) = combined_group.get_combined_street(normalized) {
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
    pr_name: Option<&str>,
    osm_name: Option<&str>,
    aq_name: Option<&str>,
    oda_name: Option<&str>,
    qo_name: Option<&str>,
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
        pr_name,
        osm_name,
        aq_name,
        oda_name,
        qo_name,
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
    if let Some(code) = municipality_code {
        // Ensure the combined_streets record exists first
        let parsed_street = parse_street(street_name, code)?;
        let new_combined = CombinedStreet::new(&parsed_street).with_ignored_status(true, reason);

        // Insert or update the street
        let (combined_id, query_operation) = upsert_combined(&new_combined).await?;

        let operation_verb = match query_operation {
            "insert" => "created and marked as ignored",
            "update" => "updated and marked as ignored",
            _ => "processed and marked as ignored",
        };

        println!(
            "  {} Street '{}' {} for municipality {} (ID: {})",
            "✓".green(),
            street_name,
            operation_verb,
            code,
            combined_id
        );
    } else {
        // Upsert global ignore (update existing records or create new global record)
        let rows_affected = upsert_street_ignored_globally(normalized, reason).await?;

        // Log the action
        if rows_affected == 1 {
            println!(
                "  {} Street '{}' created as new global ignore record",
                "✓".green(),
                street_name
            );
        } else {
            println!(
                "  {} Street '{}' marked as globally ignored ({} existing records updated)",
                "✓".green(),
                street_name,
                rows_affected
            );
        }
    }

    Ok(())
}

/// Remove ignore status from a street (handles both global and municipality-specific ignores)
pub async fn remove_ignore_status(normalized: &str, municipality_code: Option<i32>) -> Result<()> {
    use crate::db::combined::queries::remove_ignore_status as db_remove_ignore_status;

    let rows_affected = db_remove_ignore_status(normalized, municipality_code).await?;

    if rows_affected > 0 {
        if municipality_code.is_none() {
            println!(
                "  {} Removed global ignore status for street: {}",
                "✓".green(),
                normalized
            );
        } else {
            println!(
                "  {} Removed ignore status for street: {} (municipality: {})",
                "✓".green(),
                normalized,
                municipality_code.unwrap()
            );
        }
    }

    Ok(())
}

/// Clear all statuses and validation actions for a street
/// This removes ignore, error, missing discriminator statuses and all validation records
pub async fn clear_all_street_statuses(normalized: &str, municipality_code: i32) -> Result<()> {
    use crate::db::combined::queries::clear_all_street_statuses as db_clear_all_street_statuses;

    db_clear_all_street_statuses(normalized, municipality_code).await?;

    println!(
        "  {} Cleared all statuses and validation actions for street: {}",
        "✓".green(),
        normalized
    );

    Ok(())
}

/// Save a street as errored (needs correction at data source level)
pub async fn save_errored_street(
    street_name: &str,
    _normalized: &str,
    municipality_code: i32,
    _borough_code: Option<&str>, // Keep for API compatibility but not used in new approach
    reason: Option<&str>,
    _pr_name: Option<&str>, // These source names are stored in the main combined_streets record
    _osm_name: Option<&str>,
    _aq_name: Option<&str>,
    _oda_name: Option<&str>,
    _qo_name: Option<&str>,
    _dgeq_odonym_no_sequence: Option<i32>,
    _sources: (bool, bool, bool, bool, bool, bool), // Source flags are in the main record
) -> Result<()> {
    // Ensure the combined_streets record exists first
    let parsed_street = parse_street(street_name, municipality_code)?;
    let new_combined = CombinedStreet::new(&parsed_street).with_errored_status(true, reason);

    // Insert or update the street
    let (combined_id, query_operation) = upsert_combined(&new_combined).await?;

    let operation_verb = match query_operation {
        "insert" => "created and marked as errored",
        "update" => "updated and marked as errored",
        _ => "processed and marked as errored",
    };

    println!(
        "  {} Street '{}' {} for municipality {} (ID: {})",
        "✓".green(),
        street_name,
        operation_verb,
        municipality_code,
        combined_id
    );

    Ok(())
}

/// Save a street as missing discriminator (needs discriminator to be added)
pub async fn save_missing_discriminator_street(
    street_name: &str,
    _normalized: &str,
    municipality_code: i32,
) -> Result<()> {
    // Ensure the combined_streets record exists first
    let parsed_street = parse_street(street_name, municipality_code)?;
    let new_combined = CombinedStreet::new(&parsed_street).with_missing_discriminator(true);

    // Insert or update the street
    let (combined_id, query_operation) = upsert_combined(&new_combined).await?;

    let operation_verb = match query_operation {
        "insert" => "created and marked as missing discriminator",
        "update" => "updated and marked as missing discriminator",
        _ => "processed and marked as missing discriminator",
    };

    println!(
        "  {} Street '{}' {} for municipality {} (ID: {})",
        "✓".green(),
        street_name,
        operation_verb,
        municipality_code,
        combined_id
    );

    Ok(())
}

/// Delete all existing data for a street (combined, validations, and status flags)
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

    // Delete from combined_streets (this now includes all status flags)
    match crate::db::combined::queries::delete_combined_by_normalized(normalized, municipality_code)
        .await
    {
        Ok(count) => {
            if count > 0 {
                println!(
                    "    {} Deleted {} combined street records (including status flags)",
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

    println!("  {} Existing data cleanup completed", "✅".green());
    Ok(())
}
