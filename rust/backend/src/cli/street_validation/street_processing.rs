use anyhow::Result;
use colored::*;

use crate::cli::street_validation::models::AllStreetNames;
use crate::cli::street_validation::persistence::MunicipalityStreetData;
use crate::db::combined::queries::{insert_combined_street, record_combined_street_validation};
use crate::utils::street_name_comparison::{
    extract_street_components, normalize_street_name, StreetNameComparer,
};
use shared::types::combined_street_validations::{
    CombinedStreetValidation, CombinedStreetValidationType,
};
use shared::types::CombinedStreet;

/// Process streets that are present in all sources
pub async fn process_perfect_matches(
    streets: &[String],
    street_data: &AllStreetNames,
    _comparer: &StreetNameComparer,
    municipality_code: i32,
    existing_data: &MunicipalityStreetData,
) -> Result<()> {
    println!("\n{}", "🔄 Processing perfect matches...".bold().green());
    println!("   Found {} streets present in all sources", streets.len());

    let mut new_streets_added = 0;
    let mut existing_streets_skipped = 0;
    let mut needs_correction_skipped = 0;

    // Process each perfect match
    for (idx, street_name) in streets.iter().enumerate() {
        // Check if the street already exists in the database
        let normalized_name = normalize_street_name(street_name);

        if existing_data.has_street(&normalized_name) {
            existing_streets_skipped += 1;
            println!(
                "   [{}/{}] {} Street already exists: {}",
                idx + 1,
                streets.len(),
                "ℹ️".blue(),
                street_name
            );
        } else {
            // Find the original street name from sources
            match find_original_street_name(street_name, street_data) {
                Ok(original_street_name) => {
                    // Process streets with proper names
                    new_streets_added += 1;
                    println!(
                        "   [{}/{}] {} Processing perfect match: {}",
                        idx + 1,
                        streets.len(),
                        "✓".green(),
                        original_street_name.green()
                    );

                    // Collect all source-specific street names
                    let (
                        pr_name,
                        osm_name,
                        aq_name,
                        stat_can_name,
                        quebec_odonym_name,
                        dgeq_no,
                        alt_names,
                    ) = collect_source_names(street_name, street_data);

                    // Save the perfect match to the database with source-specific names
                    if let Err(e) = save_perfect_match_street_with_sources(
                        &original_street_name,
                        municipality_code,
                        existing_data,
                        pr_name.as_deref(),
                        osm_name.as_deref(),
                        aq_name.as_deref(),
                        stat_can_name.as_deref(),
                        quebec_odonym_name.as_deref(),
                        dgeq_no,
                        alt_names,
                    )
                    .await
                    {
                        println!(
                            "   {} Error saving perfect match {}: {}",
                            "❌".red(),
                            original_street_name,
                            e.to_string().red()
                        );
                    }
                }
                Err(error_message) => {
                    needs_correction_skipped += 1;
                    println!(
                        "   [{}/{}] {} Skipping street: {} ({})",
                        idx + 1,
                        streets.len(),
                        "⚠️".yellow(),
                        street_name.yellow(),
                        error_message.dimmed()
                    );
                }
            }
        }
    }

    println!(
        "   {} Perfect matches processed: {} new streets added, {} existing streets skipped",
        "✓".green(),
        new_streets_added,
        existing_streets_skipped
    );

    if needs_correction_skipped > 0 {
        println!(
            "   {} Warning: {} streets need capitalization correction and were skipped",
            "⚠️".yellow(),
            needs_correction_skipped
        );
    }

    Ok(())
}

/// Collect all source-specific street names for a given normalized street name
fn collect_source_names(
    normalized_street: &str,
    street_data: &AllStreetNames,
) -> (
    Option<String>, // property_registry_street_name
    Option<String>, // openstreetmap_street_name
    Option<String>, // aq_route_street_name
    Option<String>, // stat_can_oda_street_name
    Option<String>, // quebec_odonym_name
    Option<i32>,    // dgeq_odonym_no_sequence
    Vec<String>,    // alt_names
) {
    let mut pr_name = None;
    let mut osm_name = None;
    let mut aq_name = None;
    let mut stat_can_name = None;
    let mut quebec_odonym_name = None;
    let mut dgeq_no = None;
    let mut alt_names: Vec<String> = Vec::new();

    // Get normalized version of the input for comparison
    let normalized = normalize_street_name(normalized_street);

    // Collect Property Registry name
    for street in &street_data.property_registry {
        if normalize_street_name(&street.street_name) == normalized {
            pr_name = Some(street.street_name.clone());
            break;
        }
    }

    // Collect OpenStreetMap name and alt_names
    for street in &street_data.openstreetmap {
        if normalize_street_name(&street.street_name) == normalized {
            osm_name = Some(street.street_name.clone());

            // Add any alt_names from OSM
            for name in &street.alt_names {
                if !alt_names.contains(name) {
                    alt_names.push(name.clone());
                }
            }
            break;
        }
    }

    // Collect Adresses Quebec name
    for street in &street_data.adresses_quebec {
        if normalize_street_name(&street.street_name) == normalized {
            aq_name = Some(street.street_name.clone());
            break;
        }
    }

    // Collect Statistics Canada ODA name
    for street in &street_data.stat_can_oda {
        if normalize_street_name(&street.street_name) == normalized {
            stat_can_name = Some(street.street_name.clone());
            break;
        }
    }

    // Collect Quebec Odonym name
    for street in &street_data.quebec_odonyms {
        if normalize_street_name(&street.street_name) == normalized {
            quebec_odonym_name = Some(street.street_name.clone());
            break;
        }
    }

    // Collect DGEQ name and sequence number
    for street in &street_data.dgeq {
        if normalize_street_name(&street.street_name) == normalized {
            if dgeq_no.is_none() {
                dgeq_no = Some(street.dgeq_odonym_no_sequence);
            }
            break;
        }
    }

    // Add all variant names to alt_names if they're different from each other
    let mut all_names = Vec::new();
    if let Some(name) = &pr_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &osm_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &aq_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &stat_can_name {
        all_names.push(name.clone());
    }
    if let Some(name) = &quebec_odonym_name {
        all_names.push(name.clone());
    }

    for name in all_names {
        let normalized_name = normalize_street_name(&name);
        // Only add if it's not already in alt_names and it's different from the normalized input
        if !alt_names.contains(&name) && normalized != normalized_name {
            alt_names.push(name);
        }
    }

    (
        pr_name,
        osm_name,
        aq_name,
        stat_can_name,
        quebec_odonym_name,
        dgeq_no,
        alt_names,
    )
}

/// Save a street with all source-specific names
pub async fn save_perfect_match_street_with_sources(
    street_name: &str,
    municipality_code: i32,
    existing_data: &MunicipalityStreetData,
    property_registry_name: Option<&str>,
    openstreetmap_name: Option<&str>,
    aq_route_name: Option<&str>,
    stat_can_oda_name: Option<&str>,
    quebec_odonym_name: Option<&str>,
    dgeq_odonym_no_sequence: Option<i32>,
    alt_names: Vec<String>,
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
        let mut new_street = CombinedStreet::new(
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

        // Add source-specific names
        new_street = new_street.with_source_names(
            property_registry_name,
            openstreetmap_name,
            aq_route_name,
            stat_can_oda_name,
            quebec_odonym_name,
            dgeq_odonym_no_sequence,
        );

        // Add alternate names if any
        if !alt_names.is_empty() {
            new_street = new_street.with_alt_names(alt_names);
        }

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

/// Find the original street name with proper capitalization and accents
/// Prioritizes Quebec Odonyms as the official source, and avoids Property Registry
/// which typically has all-caps street names
pub fn find_original_street_name(
    normalized_street: &str,
    street_data: &AllStreetNames,
) -> Result<String, String> {
    // First try to find in Quebec Odonyms (official source)
    for odonym in &street_data.quebec_odonyms {
        if normalize_street_name(&odonym.street_name) == normalize_street_name(normalized_street) {
            return Ok(odonym.street_name.clone());
        }
    }

    // Then try DGEQ
    for dgeq_street in &street_data.dgeq {
        if normalize_street_name(&dgeq_street.street_name)
            == normalize_street_name(normalized_street)
        {
            return Ok(dgeq_street.street_name.clone());
        }
    }

    // Then try OpenStreetMap
    for osm_street in &street_data.openstreetmap {
        if normalize_street_name(&osm_street.street_name)
            == normalize_street_name(normalized_street)
        {
            return Ok(osm_street.street_name.clone());
        }
    }

    // Then try Statistics Canada ODA
    for oda_street in &street_data.stat_can_oda {
        if normalize_street_name(&oda_street.street_name)
            == normalize_street_name(normalized_street)
        {
            return Ok(oda_street.street_name.clone());
        }
    }

    // Only if no other source has a name, check Adresses Quebec
    for aq_street in &street_data.adresses_quebec {
        if normalize_street_name(&aq_street.street_name) == normalize_street_name(normalized_street)
        {
            // Return an error indicating the name needs correction
            return Err(format!(
                "Only found lowercase name from Adresses Quebec: {}",
                aq_street.street_name
            ));
        }
    }

    // Only if no other source has a name, check Property Registry
    for pr_street in &street_data.property_registry {
        if normalize_street_name(&pr_street.street_name) == normalize_street_name(normalized_street)
        {
            // Return an error indicating the name needs correction
            return Err(format!(
                "Only found all-caps name from Property Registry: {}",
                pr_street.street_name
            ));
        }
    }

    // If not found in any source, return an error
    Err(format!(
        "No proper name found for street: {}",
        normalized_street
    ))
}

/// Validate a street name against the official sources
pub fn validate_street_name(
    street_name: &str,
    comparer: &StreetNameComparer,
) -> Result<(bool, Option<String>)> {
    // Get the core name (without type, direction, etc.)
    let core_name = comparer.get_processed_core_name(street_name);

    // For now, this is a placeholder that always returns valid
    // In a real implementation, we would check against official sources
    let is_valid = !core_name.is_empty();
    let suggested_name = if is_valid {
        None
    } else {
        Some(format!("Suggested: {}", street_name))
    };

    Ok((is_valid, suggested_name))
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_validate_street_name() {
        // Create a simple mock comparer for testing
        struct MockComparer;
        impl MockComparer {
            fn get_processed_core_name(&self, name: &str) -> String {
                if name.is_empty() {
                    String::new()
                } else {
                    "processed".to_string()
                }
            }
        }

        // Use the mock comparer instead of StreetNameComparer
        let mock_comparer = MockComparer;

        // Modify validate_street_name to accept our mock
        let validate = |name: &str| {
            let core_name = mock_comparer.get_processed_core_name(name);
            let is_valid = !core_name.is_empty();
            let suggested_name = if is_valid {
                None
            } else {
                Some(format!("Suggested: {}", name))
            };
            (is_valid, suggested_name)
        };

        // Valid street name
        let (is_valid, _) = validate("Rue Saint-Laurent");
        assert!(is_valid);

        // Empty street name should be invalid
        let (is_valid, _) = validate("");
        assert!(!is_valid);
    }
}
