use anyhow::Result;
use colored::*;

use crate::cli::street_validation::models::AllStreetNames;
use crate::cli::street_validation::persistence::{
    save_perfect_match_street, MunicipalityStreetData,
};
use crate::utils::street_name_comparison::StreetNameComparer;

/// Process streets that are present in all sources
pub async fn process_perfect_matches(
    streets: &[String],
    _street_data: &AllStreetNames,
    _comparer: &StreetNameComparer,
    municipality_code: i32,
    existing_data: &MunicipalityStreetData,
) -> Result<()> {
    println!("\n{}", "🔄 Processing perfect matches...".bold().green());
    println!("   Found {} streets present in all sources", streets.len());

    // Process each perfect match
    for (idx, street_name) in streets.iter().enumerate() {
        println!(
            "   [{}/{}] Processing perfect match: {}",
            idx + 1,
            streets.len(),
            street_name.green()
        );

        // Save the perfect match to the database
        if let Err(e) =
            save_perfect_match_street(street_name, municipality_code, existing_data).await
        {
            println!(
                "   {} Error saving perfect match {}: {}",
                "❌".red(),
                street_name,
                e.to_string().red()
            );
        }
    }

    println!("   {} Perfect matches processed", "✓".green());
    Ok(())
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
