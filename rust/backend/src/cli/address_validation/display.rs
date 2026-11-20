//! Display utilities for the address validator CLI

use colored::*;
use shared::types::address_validation::save_criteria_label;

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
