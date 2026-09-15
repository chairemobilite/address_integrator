//! Display utilities for the address validator CLI

use colored::*;
use shared::types::address_validation::{
    save_criteria_label, AddressValidationResult, StreetValidationSummary,
};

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
    display_address_table(validation_results, &street_summary.street_name, true);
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

fn is_address_saveable(result: &AddressValidationResult, require_canada_post: bool) -> bool {
    result
        .address
        .meets_save_criteria(require_canada_post, result.is_valid_in_canada_post)
}

fn get_save_criteria_status(
    result: &AddressValidationResult,
    require_canada_post: bool,
) -> String {
    let has_pr = result.address.data_sources.contains("Property Registry");
    let has_dgeq = result.address.data_sources.contains("DGEQ");
    let has_rqa = result.address.data_sources.contains("RQA");
    let has_cp = result.is_valid_in_canada_post;
    let has_postal = result.address.has_source_postal_code();

    let extra_ok = if require_canada_post {
        has_cp
    } else {
        has_postal
    };

    if has_pr && has_dgeq && has_rqa && extra_ok {
        return "✅ Meets all criteria".green().to_string();
    }

    let mut missing = Vec::new();
    if !has_pr {
        missing.push("PR");
    }
    if !has_dgeq {
        missing.push("DGEQ");
    }
    if !has_rqa {
        missing.push("RQA");
    }
    if require_canada_post && !has_cp {
        missing.push("CP");
    }
    if !require_canada_post && !has_postal {
        missing.push("postal");
    }

    format!("❌ Missing: {}", missing.join(", "))
        .red()
        .to_string()
}

/// Display a table of addresses for a street with saved/non-saved separation
pub fn display_address_table(
    validation_results: &[AddressValidationResult],
    street_name: &str,
    require_canada_post: bool,
) {
    display_address_table_with_filtered(
        validation_results,
        street_name,
        &[],
        require_canada_post,
    )
}

/// Display a table of addresses for a street with saved/non-saved separation and filtered addresses
pub fn display_address_table_with_filtered(
    validation_results: &[AddressValidationResult],
    street_name: &str,
    filtered_addresses: &[shared::types::address_validation::UniqueAddress],
    require_canada_post: bool,
) {
    if validation_results.is_empty() && filtered_addresses.is_empty() {
        println!("   No addresses found for this street.");
        return;
    }

    // Table header - always show if we have any addresses (validation or filtered)
    println!(
        "   {:<4} {:<12} {:<8} {:<8} {:<25} {:<20} {:<12} {:<15} {:<45} {:<45}",
        "Save".bold(),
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
    println!("   {}", "─".repeat(204));

    // Separate addresses into saved and non-saved (only if we have validation results)
    let (saved_addresses, non_saved_addresses): (Vec<_>, Vec<_>) = if !validation_results.is_empty()
    {
        let mut sorted_results = validation_results.to_vec();
        sorted_results.sort_by_key(|r| r.address.civic_number);

        sorted_results
            .into_iter()
            .partition(|r| is_address_saveable(r, require_canada_post))
    } else {
        (Vec::new(), Vec::new())
    };

    // Display saved addresses first
    if !saved_addresses.is_empty() {
        println!(
            "   Addresses that will be saved ({}):",
            save_criteria_label(require_canada_post)
        );
        for result in &saved_addresses {
            display_address_row(result, true, street_name);
        }

        // Add spacing between saved and non-saved if both exist
        if !non_saved_addresses.is_empty() {
            println!("   {}", "─".repeat(204));
            println!("   Addresses that will NOT be saved (missing criteria):",);
        }
    } else if !non_saved_addresses.is_empty() {
        println!(
            "   No addresses meet save criteria ({} required):",
            save_criteria_label(require_canada_post)
        );
    }

    // Display non-saved addresses
    for result in &non_saved_addresses {
        display_address_row(result, false, street_name);
    }

    // Show filtered addresses (already saved) if any
    if !filtered_addresses.is_empty() {
        // Add separator if there are any validation results above
        if !saved_addresses.is_empty() || !non_saved_addresses.is_empty() {
            println!("   {}", "─".repeat(204));
        }
        println!("   Previously saved addresses (filtered from validation):",);
        for addr in filtered_addresses {
            display_filtered_address_row(addr, street_name, require_canada_post);
        }
    }

    // Show summary of why addresses aren't being saved
    if !non_saved_addresses.is_empty() && saved_addresses.is_empty() {
        println!();
        println!("   Save criteria breakdown:");
        for result in &non_saved_addresses {
            let status = get_save_criteria_status(result, require_canada_post);
            println!(
                "   • Civic {} {}: {}",
                result.address.civic_number.to_string().cyan(),
                result.address.civic_number_suffix.as_deref().unwrap_or(""),
                status
            );
        }
    }

    println!();
}

/// Display a single address row in the table
fn display_address_row(result: &AddressValidationResult, will_be_saved: bool, street_name: &str) {
    let save_indicator = if will_be_saved {
        "✅".to_string()
    } else {
        "-".to_string()
    };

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
        "   {:<4} {:<12} {:<8} {:<8} {:<25} {:<20} {:<12} {:<15} {:<45} {:<45}",
        save_indicator,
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

/// Display a single filtered address row (already saved addresses)
fn display_filtered_address_row(
    addr: &shared::types::address_validation::UniqueAddress,
    street_name: &str,
    require_canada_post: bool,
) {
    let save_indicator = "💾".to_string(); // Already saved indicator

    let unit_display = addr
        .unit_number
        .map(|u| u.to_string())
        .unwrap_or_else(|| "-".to_string());

    let suffix_display = addr
        .civic_number_suffix
        .as_ref()
        .map(|s| s.as_str())
        .unwrap_or("-");

    let street_name_display = street_name;

    // Format data sources for display - filtered addresses should have PR+DGEQ+CP
    let mut sources = abbreviate_data_sources(addr.data_sources.iter().cloned());
    if require_canada_post {
        sources.push("CP".to_string());
    }
    let sources_display = format_data_sources_consistent(&sources);

    let postal_code_display = addr.postal_code.as_deref().unwrap_or("-");

    // These addresses were saved, so they had exact PR matches
    let pr_match_type_display = "Exact (Saved)";

    println!(
        "   {:<4} {:<12} {:<8} {:<8} {:<25} {:<20} {:<12} {:<15} {:<45} {:<45}",
        save_indicator,
        addr.civic_number.to_string().cyan(),
        unit_display.blue(),
        suffix_display.magenta(),
        street_name_display.bright_white(),
        sources_display,
        postal_code_display.bright_green(),
        pr_match_type_display.bright_blue(),
        "Previously validated".bright_yellow(),
        "Already saved".bright_green()
    );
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
