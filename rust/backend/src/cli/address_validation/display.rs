//! Display utilities for the address validator CLI

use colored::*;
use shared::types::address_validation::save_criteria_label;

/// Format data sources in consistent order with fixed spacing
/// Order: PR | DGEQ | RQA | OSM | ODA | CP
/// Spacing: PR(2) | DGEQ(4) | RQA(3) | OSM(3) | ODA(3) | CP(2)
pub fn format_data_sources_consistent(sources: &[String]) -> String {
    let source_order = ["PR", "DGEQ", "RQA", "OSM", "ODA", "CP"];
    let source_widths = [2, 4, 3, 3, 3, 2]; // Fixed widths for alignment

    let mut formatted_parts = Vec::new();

    for (i, &source_name) in source_order.iter().enumerate() {
        let width = source_widths[i];
        if sources.contains(&source_name.to_string()) {
            // Source is present - show it in color (all sources use yellow)
            formatted_parts.push(
                format!("{:width$}", source_name, width = width)
                    .yellow()
                    .to_string(),
            );
        } else {
            // Source is absent - show spaces to maintain alignment
            formatted_parts.push(format!("{:width$}", "", width = width));
        }
    }

    formatted_parts.join("|")
}

/// Convert full data source names to abbreviations
/// Maps the actual data source names used in the system to display abbreviations
pub fn abbreviate_data_sources<I>(sources: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    sources
        .into_iter()
        .map(|s| match s.as_str() {
            // Full names that need abbreviation
            "Property Registry" => "PR".to_string(),
            "RQA" => "RQA".to_string(),
            "OpenStreetMap" => "OSM".to_string(),
            "Statistics Canada ODA" => "ODA".to_string(),
            // Already abbreviated names (pass through)
            "DGEQ" => "DGEQ".to_string(),
            // Fallback for any unexpected names
            _ => s,
        })
        .collect()
}

/// Display municipality information and validation settings
pub fn display_municipality_info(
    municipality: &crate::db::quebec_municipalities::queries::Municipality,
    stop_at_all_addresses: bool,
    use_canada_post: bool,
) {
    println!("{}", "Municipality Information".bold().green());
    println!("{}", "========================".green());
    println!(
        "{}: {}",
        "Municipality ID".bold(),
        municipality.id.to_string().cyan()
    );
    println!(
        "{}: {}",
        "Municipality Code".bold(),
        municipality.code_int.unwrap_or(0).to_string().cyan()
    );
    println!(
        "{}: {}",
        "Municipality Name".bold(),
        municipality.name.cyan()
    );
    println!();
    println!("{}", "Validation Settings".bold().green());
    println!("{}", "===================".green());
    println!(
        "{}: {}",
        "Stop at all addresses".bold(),
        if stop_at_all_addresses {
            "Yes".green()
        } else {
            "No".red()
        }
    );
    if stop_at_all_addresses {
        println!(
            "   {}",
            "Will show prompts for all addresses, including perfect matches".yellow()
        );
    } else {
        println!(
            "   {}",
            "Will auto-process perfect matches without prompts".yellow()
        );
    }
    println!(
        "{}: {}",
        "Canada Post API".bold(),
        if use_canada_post {
            "Yes (paid)".yellow()
        } else {
            "No (postal from RQA/DGEQ)".green()
        }
    );
    println!(
        "{}: {}",
        "Save criteria".bold(),
        save_criteria_label(use_canada_post).cyan()
    );
}

/// Display overall validation summary at the end
pub fn display_overall_validation_summary(
    total_addresses: usize,
    total_valid: usize,
    municipality_name: &str,
    use_canada_post: bool,
) {
    let overall_rate = if total_addresses == 0 {
        0.0
    } else {
        (total_valid as f64 / total_addresses as f64) * 100.0
    };

    println!();
    if use_canada_post {
        println!("{}", "Overall Canada Post Query Summary".bold().green());
        println!("{}", "===================================".green());
    } else {
        println!("{}", "Overall Address Matching Summary".bold().green());
        println!("{}", "================================".green());
    }
    println!();

    println!("{}: {}", "Municipality".bold(), municipality_name.cyan());
    println!(
        "{}: {}",
        "Total Addresses".bold(),
        total_addresses.to_string().cyan()
    );
    if use_canada_post {
        println!(
            "{}: {}",
            "Found in Canada Post".bold(),
            total_valid.to_string().green()
        );
        println!(
            "{}: {}",
            "Not Found in Canada Post".bold(),
            (total_addresses - total_valid).to_string().red()
        );
        println!(
            "{}: {:.1}%",
            "Overall Found Rate".bold(),
            overall_rate.to_string().cyan()
        );
        println!();
        println!("{}", "✅ Canada Post queries completed!".bold().green());
    } else {
        println!(
            "{}: {}",
            "With RQA/DGEQ postal code".bold(),
            total_valid.to_string().green()
        );
        println!(
            "{}: {}",
            "Without postal code".bold(),
            (total_addresses - total_valid).to_string().red()
        );
        println!(
            "{}: {:.1}%",
            "Overall Postal Rate".bold(),
            overall_rate.to_string().cyan()
        );
        println!();
        println!("{}", "✅ Address matching completed!".bold().green());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_data_sources_consistent() {
        // Test with all sources including CP
        let all_sources = vec![
            "PR".to_string(),
            "DGEQ".to_string(),
            "RQA".to_string(),
            "OSM".to_string(),
            "ODA".to_string(),
            "CP".to_string(),
        ];
        let result = format_data_sources_consistent(&all_sources);
        println!("All sources: '{}'", result);

        // Test with partial sources (like your screenshot)
        let partial_sources = vec!["RQA".to_string(), "DGEQ".to_string(), "PR".to_string()];
        let result = format_data_sources_consistent(&partial_sources);
        println!("RQA,DGEQ,PR: '{}'", result);

        // Test with different order input
        let different_order = vec!["DGEQ".to_string(), "PR".to_string(), "RQA".to_string()];
        let result = format_data_sources_consistent(&different_order);
        println!("DGEQ,PR,RQA: '{}'", result);

        // Test with just Canada Post
        let cp_only = vec!["CP".to_string()];
        let result = format_data_sources_consistent(&cp_only);
        println!("CP only: '{}'", result);

        // Test with PR and CP together
        let pr_cp = vec!["PR".to_string(), "CP".to_string()];
        let result = format_data_sources_consistent(&pr_cp);
        println!("PR+CP: '{}'", result);
    }

    #[test]
    fn test_abbreviate_data_sources() {
        // Test with the actual data source names used in the system
        let sources = vec![
            "Property Registry".to_string(),
            "DGEQ".to_string(),
            "RQA".to_string(),
            "OpenStreetMap".to_string(),
            "Statistics Canada ODA".to_string(),
        ];
        let abbreviated = abbreviate_data_sources(sources);
        assert_eq!(abbreviated, vec!["PR", "DGEQ", "RQA", "OSM", "ODA"]);
    }
}
