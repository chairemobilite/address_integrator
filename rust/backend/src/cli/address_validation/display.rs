//! Display utilities for the address validator CLI

use colored::*;
use shared::types::address_validation::{AddressValidationResult, StreetValidationSummary};

/// Format data sources in consistent order with fixed spacing
/// Order: PR | DGEQ | AQ | OSM | ODA | CP
/// Spacing: PR(2) | DGEQ(4) | AQ(2) | OSM(3) | ODA(3) | CP(2)
pub fn format_data_sources_consistent(sources: &[String]) -> String {
    let source_order = ["PR", "DGEQ", "AQ", "OSM", "ODA", "CP"];
    let source_widths = [2, 4, 2, 3, 3, 2]; // Fixed widths for alignment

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
            "Adresses Quebec" => "AQ".to_string(),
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
}

/// Display validation results for a single street immediately after processing
pub fn display_street_validation_results(
    street_summary: &StreetValidationSummary,
    validation_results: &[AddressValidationResult],
    street_index: usize,
    total_streets: usize,
) {
    let rate = street_summary.get_validation_rate() * 100.0;
    let rate_color = if rate >= 90.0 {
        rate.to_string().green()
    } else if rate >= 70.0 {
        rate.to_string().yellow()
    } else {
        rate.to_string().red()
    };

    println!();
    println!(
        "🏠 [{}/{}] {}",
        street_index,
        total_streets,
        street_summary.street_name.bold()
    );
    println!(
        "   Summary: {} addresses | {} found | {} not found | {}% found rate",
        street_summary.total_addresses.to_string().cyan(),
        street_summary.valid_in_canada_post.to_string().green(),
        street_summary.invalid_in_canada_post.to_string().red(),
        rate_color
    );

    // Show data sources
    let sources = abbreviate_data_sources(street_summary.data_sources.clone());
    println!(
        "   Data Sources: {}",
        format_data_sources_consistent(&sources)
    );
    println!();

    // Display detailed address table
    display_address_table(validation_results, &street_summary.street_name);
}

/// Display overall validation summary at the end
pub fn display_overall_validation_summary(
    total_addresses: usize,
    total_valid: usize,
    municipality_name: &str,
) {
    let overall_rate = if total_addresses == 0 {
        0.0
    } else {
        (total_valid as f64 / total_addresses as f64) * 100.0
    };

    println!();
    println!("{}", "Overall Canada Post Query Summary".bold().green());
    println!("{}", "===================================".green());
    println!();

    println!("{}: {}", "Municipality".bold(), municipality_name.cyan());
    println!(
        "{}: {}",
        "Total Addresses".bold(),
        total_addresses.to_string().cyan()
    );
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
}

/// Display a table of addresses for a street
pub fn display_address_table(validation_results: &[AddressValidationResult], street_name: &str) {
    if validation_results.is_empty() {
        println!("   No addresses found for this street.");
        return;
    }

    // Table header
    println!(
        "   {:<12} {:<8} {:<8} {:<25} {:<20} {:<12} {:<15} {:<45} {:<45}",
        "Civic #".bold(),
        "Unit".bold(),
        "Suffix".bold(),
        "Street Name".bold(),
        "Data Sources".bold(),
        "Postal Code".bold(),
        "PR Match Type".bold(),
        "CP Sent".bold(),
        "CP Response".bold()
    );
    println!("   {}", "─".repeat(200));

    // Sort addresses by civic number for better readability
    let mut sorted_results = validation_results.to_vec();
    sorted_results.sort_by_key(|r| r.address.civic_number);

    // Table rows
    for result in sorted_results {
        let unit_display = result
            .address
            .unit_number
            .map(|u| u.to_string())
            .unwrap_or_else(|| "-".to_string());

        let suffix_display = result
            .address
            .civic_number_suffix
            .as_ref()
            .map(|s| s.as_str())
            .unwrap_or("-");

        let street_name_display = street_name;

        let postal_code_display = result.address.postal_code.as_deref().unwrap_or("-");

        let pr_match_type_display = match result.address.pr_match_type.as_deref() {
            Some("exact_match") => "Exact",
            Some("match_without_unit") => "Unit-less",
            Some("match_without_suffix") => "Suffix-less",
            Some("match_civic_number_range") => "Range",
            Some("match_suffix_range") => "Suffix Range",
            Some(other) => other, // Fallback for any other match types
            None => "-",
        };

        // Include Canada Post as a data source if there's a valid match
        let mut sources = abbreviate_data_sources(result.address.data_sources.clone());
        if result.is_valid_in_canada_post {
            sources.push("CP".to_string());
        }
        let sources_display = format_data_sources_consistent(&sources);

        // Show CP details for all cases where Canada Post was contacted
        let (cp_sent_display, cp_response_display) = if result.canada_post_response.is_some() {
            let response_text = result
                .canada_post_response
                .as_deref()
                .unwrap_or("No response");

            // Color the response based on match status
            let colored_response = if result.is_valid_in_canada_post {
                response_text.green().to_string()
            } else {
                response_text.red().to_string()
            };

            (result.formatted_address_sent.clone(), colored_response)
        } else {
            ("-".to_string(), "No response".white().to_string())
        };

        println!(
            "   {:<12} {:<8} {:<8} {:<25} {:<20} {:<12} {:<15} {:<45} {:<45}",
            result.address.civic_number.to_string().cyan(),
            unit_display.blue(),
            suffix_display.magenta(),
            street_name_display.bright_white(),
            sources_display,
            postal_code_display.bright_green(),
            pr_match_type_display.bright_blue(),
            cp_sent_display.bright_yellow(),
            cp_response_display
        );
    }

    println!();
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
            "AQ".to_string(),
            "OSM".to_string(),
            "ODA".to_string(),
            "CP".to_string(),
        ];
        let result = format_data_sources_consistent(&all_sources);
        println!("All sources: '{}'", result);

        // Test with partial sources (like your screenshot)
        let partial_sources = vec!["AQ".to_string(), "DGEQ".to_string(), "PR".to_string()];
        let result = format_data_sources_consistent(&partial_sources);
        println!("AQ,DGEQ,PR: '{}'", result);

        // Test with different order input
        let different_order = vec!["DGEQ".to_string(), "PR".to_string(), "AQ".to_string()];
        let result = format_data_sources_consistent(&different_order);
        println!("DGEQ,PR,AQ: '{}'", result);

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
            "Adresses Quebec".to_string(),
            "OpenStreetMap".to_string(),
            "Statistics Canada ODA".to_string(),
        ];
        let abbreviated = abbreviate_data_sources(sources);
        assert_eq!(abbreviated, vec!["PR", "DGEQ", "AQ", "OSM", "ODA"]);
    }
}
