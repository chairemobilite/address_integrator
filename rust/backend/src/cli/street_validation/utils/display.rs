use anyhow::Result;
use colored::*;

use crate::cli::street_validation::models::AllStreetNames;
use crate::cli::street_validation::persistence::CombinedStreetData;
use shared::types::combined_streets::ParsedStreetName;

/// Display street components with colored separators
pub fn display_street_components(parsed_street: &ParsedStreetName) {
    // Name with normalized
    if parsed_street.original != parsed_street.corrected {
        print!("{}", parsed_street.original.yellow().bold());
        print!("{}", parsed_street.corrected.blue().bold());
    } else {
        print!("{}", parsed_street.corrected.blue().bold());
    }
    print!("{}", " -> ".dimmed());
    print!("{}", parsed_street.normalized.italic());

    // Parts not normalized

    // Generic (street type)
    if let Some(gen) = &parsed_street.generic {
        print!("{}", gen.cyan());
    } else {
        print!("{}", "gen".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Determinant
    if let Some(det) = &parsed_street.determinant {
        print!("{}", det.magenta());
    } else {
        print!("{}", "det".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Specific (main part)
    if let Some(spec) = &parsed_street.specific {
        print!("{}", spec.green());
    } else {
        print!("{}", "spec".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number
    if let Some(num) = &parsed_street.number {
        print!("{}", num.to_string().yellow());
    } else {
        print!("{}", "#".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number suffix
    if let Some(suffix) = &parsed_street.number_suffix {
        print!("{}", suffix.red().italic());
    } else {
        print!("{}", "# suff".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Orientation
    if let Some(orient) = &parsed_street.orientation {
        print!("{}", orient.blue());
    } else {
        print!("{}", "orient".dimmed().italic());
    }

    // Normalized
    print!(" norm: {}", parsed_street.normalized.dimmed().italic());

    // Parts normalized

    // Generic (street type)
    if let Some(gen) = &parsed_street.generic_normalized {
        print!("{}", gen.cyan());
    } else {
        print!("{}", "gen".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Determinant
    if let Some(det) = &parsed_street.determinant_normalized {
        print!("{}", det.magenta());
    } else {
        print!("{}", "det".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Specific (main part)
    if let Some(spec) = &parsed_street.specific_normalized {
        print!("{}", spec.green());
    } else {
        print!("{}", "spec".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number
    if let Some(num) = &parsed_street.number {
        print!("{}", num.to_string().yellow());
    } else {
        print!("{}", "#".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Number suffix
    if let Some(suffix) = &parsed_street.number_suffix {
        print!("{}", suffix.red().italic());
    } else {
        print!("{}", "# suff".dimmed().italic());
    }

    print!(" {} ", "|".dimmed());

    // Orientation
    if let Some(orient) = &parsed_street.orientation_normalized {
        print!("{}", orient.blue());
    } else {
        print!("{}", "orient".dimmed().italic());
    }
}

pub fn display_pre_validation_stats(
    street_data: &AllStreetNames,
    existing_combined_street_data: &CombinedStreetData,
) -> Result<()> {
    println!();
    println!("{}", "Street Name Analysis & Statistics".bold().blue());
    println!("{}", "====================================".blue());

    // Display existing data statistics
    println!("{}", "Existing Combined Street Data:".bold().blue());
    println!(
        "   • Combined Streets: {}",
        existing_combined_street_data.combined_streets.len()
    );
    println!(
        "   • Combined Street Validations: {}",
        existing_combined_street_data.street_validations.len()
    );
    println!(
        "   • Ignored Street Names: {}",
        existing_combined_street_data.ignored_streets.len()
    );

    if street_data.quebec_odonyms.is_empty()
        && street_data.openstreetmap.is_empty()
        && street_data.stat_can_oda.is_empty()
        && street_data.dgeq.is_empty()
        && street_data.adresses_quebec.is_empty()
        && street_data.property_registry.is_empty()
    {
        return Err(anyhow::anyhow!(
            "No street names found from any source for this municipality"
        ));
    }

    Ok(())
}
