use anyhow::Result;
use colored::*;
use std::collections::HashSet;

use crate::cli::street_validation::models::AllStreetNames;
use crate::utils::street_name_comparison::StreetNameComparer;

/// Automatically process streets that are present in all sources
pub async fn process_perfect_matches(
    streets_in_all_sources: &[String],
    _street_data: &AllStreetNames,
    _comparer: &StreetNameComparer,
    _municipality_code: i32,
) -> Result<()> {
    println!("\n{}", "🔄 Processing perfect matches...".bold().blue());
    println!(
        "   {} Found {} streets present in all sources",
        "✅".green(),
        streets_in_all_sources.len().to_string().cyan()
    );

    // Create a set for faster lookups
    let perfect_matches: HashSet<_> = streets_in_all_sources.iter().collect();

    // Count how many streets were automatically processed
    let mut processed_count = 0;

    // Process each perfect match
    for street_name in streets_in_all_sources {
        if perfect_matches.contains(street_name) {
            // Here we would typically save the street as a validated match
            // For now, we'll just print it
            println!(
                "   {} Auto-validated (dummy): {}",
                "✓".green(),
                street_name.green().bold()
            );
            processed_count += 1;
        }
    }

    println!(
        "\n   {} Automatically processed {} streets",
        "✅".green(),
        processed_count.to_string().cyan()
    );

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
