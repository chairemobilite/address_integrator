use anyhow::Result;
use colored::*;
use shared::types::combined_street_validations::CombinedStreetValidationSimplified;
use shared::types::CombinedStreet;
use std::collections::{HashMap, HashSet};

use crate::db::combined::street_status_queries::upsert_street_ignored_globally;
use crate::db::combined::streets_crud::{
    get_combined_streets_by_municipality, get_global_ignored_combined_streets, upsert_combined,
};
use crate::db::combined::validations_queries::get_validations_simplified_by_old_normalized_by_municipality;
use crate::db::rqrr::queries::get_place_normalizeds;
use crate::utils::street_names::parse_street;

/// Ignore reason of a street touching the municipality boundary without being in the municipality
pub const BOUNDARY_IGNORE_REASON: &str = "Street touches boundary but not in municipality";
/// Ignore reason when the user gives none
pub const DEFAULT_IGNORE_REASON: &str = "User selected to ignore this street name";

/// Struct to hold existing combined street data for a municipality
pub struct CombinedStreetGroup {
    pub combined_streets_by_normalized: HashMap<String, CombinedStreet>,
    pub validations_simplified_by_old_normalized:
        HashMap<String, Vec<CombinedStreetValidationSimplified>>,
    pub municipality_code: i32,
    /// Normalized names of the RQRR places of the municipality (see `get_place_normalizeds`), which need
    /// no property registry name
    pub place_normalizeds: HashSet<String>,
}

impl CombinedStreetGroup {
    /// Create a new empty instance
    pub fn new(municipality_code: i32) -> Self {
        Self {
            combined_streets_by_normalized: HashMap::new(),
            validations_simplified_by_old_normalized: HashMap::new(),
            municipality_code,
            place_normalizeds: HashSet::new(),
        }
    }

    /// Whether a normalized name is a RQRR place, which needs no property registry name
    pub fn is_place(&self, normalized: &str) -> bool {
        self.place_normalizeds.contains(normalized)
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

    /// Labels of the current status of a street, for the CLI: combined, its validation actions,
    /// ignored (boundary or municipality), errored, missing discriminator
    pub fn status_labels(&self, normalized: &str) -> Vec<String> {
        let mut labels = Vec::new();
        if self.has_combined(normalized) {
            labels.push("Combined".to_string());
        }
        for validation in self
            .get_validations_simplified_for_old_normalized(normalized)
            .into_iter()
            .flatten()
        {
            let target = validation.new_normalized.as_ref();
            labels.push(match (validation.action.as_str(), target) {
                ("keep", _) => "Keep".to_string(),
                ("replace", Some(new)) => format!("Replace (replaced by {new})"),
                ("replace", None) => "Replace".to_string(),
                ("add_alternate", Some(new)) => {
                    format!("Add Alternate (added as alternate to {new})")
                }
                ("add_alternate", None) => "Add Alternate".to_string(),
                ("edit", Some(new)) => {
                    let corrected = self
                        .get_combined_street(new)
                        .and_then(|street| street.corrected.as_ref())
                        .unwrap_or(new);
                    format!("Edit (corrected to '{corrected}')")
                }
                ("edit", None) => "Edit".to_string(),
                ("future", _) => "Future".to_string(),
                ("validate_later", _) => "Validate Later".to_string(),
                (action, _) => action.to_string(),
            });
        }
        if self.is_ignored(normalized) {
            let at_boundary = self
                .get_combined_street(normalized)
                .and_then(|street| street.ignored_reason.as_deref())
                .is_some_and(|reason| reason.contains(BOUNDARY_IGNORE_REASON));
            labels.push(
                if at_boundary {
                    "Ignored (Boundary)"
                } else {
                    "Ignored (Municipality)"
                }
                .to_string(),
            );
        }
        if self.is_errored(normalized) {
            labels.push("Errored".to_string());
        }
        if self.has_missing_discriminator(normalized) {
            labels.push("Missing Discriminator".to_string());
        }
        labels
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
        place_normalizeds: get_place_normalizeds(municipality_code).await?,
    })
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
    use crate::db::combined::street_status_queries::remove_ignore_status as db_remove_ignore_status;

    let rows_affected = db_remove_ignore_status(normalized, municipality_code).await?;

    if rows_affected > 0 {
        match municipality_code {
            None => println!(
                "  {} Removed global ignore status for street: {}",
                "✓".green(),
                normalized
            ),
            Some(code) => println!(
                "  {} Removed ignore status for street: {} (municipality: {})",
                "✓".green(),
                normalized,
                code
            ),
        }
    }

    Ok(())
}

/// Clear all statuses and validation actions for a street
/// This removes ignore, error, missing discriminator statuses and all validation records
pub async fn clear_all_street_statuses(normalized: &str, municipality_code: i32) -> Result<()> {
    use crate::db::combined::street_status_queries::clear_all_street_statuses as db_clear_all_street_statuses;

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
    reason: Option<&str>,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn validation(
        action: &str,
        new_normalized: Option<&str>,
    ) -> CombinedStreetValidationSimplified {
        CombinedStreetValidationSimplified {
            action: action.to_string(),
            new_normalized: new_normalized.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn test_status_labels() {
        let mut group = CombinedStreetGroup::new(1);
        let streets = [
            ("ignoredboundary", true, Some(BOUNDARY_IGNORE_REASON), false),
            ("ignored", true, None, false),
            ("errored", false, None, true),
            ("ruedeschenes", false, None, false),
        ];
        for (normalized, is_ignored, reason, is_errored) in streets {
            group.combined_streets_by_normalized.insert(
                normalized.to_string(),
                CombinedStreet {
                    normalized: normalized.to_string(),
                    corrected: Some("Rue des Chênes".to_string()),
                    is_ignored,
                    ignored_reason: reason.map(str::to_string),
                    is_errored,
                    ..Default::default()
                },
            );
        }
        group.validations_simplified_by_old_normalized.insert(
            "ruedeschene".to_string(),
            vec![
                validation("edit", Some("ruedeschenes")),
                validation("replace", None),
                validation("other", None),
            ],
        );

        let cases = [
            ("ignoredboundary", vec!["Combined", "Ignored (Boundary)"]),
            ("ignored", vec!["Combined", "Ignored (Municipality)"]),
            ("errored", vec!["Combined", "Errored"]),
            (
                "ruedeschene",
                vec![
                    "Combined",
                    "Edit (corrected to 'Rue des Chênes')",
                    "Replace",
                    "other",
                ],
            ),
            ("unknown", vec![]),
        ];
        for (normalized, expected) in cases {
            assert_eq!(group.status_labels(normalized), expected, "{normalized}");
        }
    }
}
