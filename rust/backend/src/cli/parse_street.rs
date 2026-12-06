use anyhow::Result;
use colored::Colorize;
use std::io::{self, Write};

use crate::utils::colors::CustomColors;
use crate::utils::street_names::parse_street;
use shared::types::parsed_street::ParsedStreet;

/// Main CLI function for parsing street names
///
/// * `street_name` - First street name to parse, prompted when none
/// * `municipality_code` - Municipality code given to the parser
pub async fn run_parse_street_cli(
    street_name: Option<String>,
    municipality_code: i32,
) -> Result<()> {
    println!("{}", "\n\n\nStreet Name Parser CLI".bold().cyan());
    println!("{}", "====================".cyan());
    println!();
    println!("Enter 'q' at any time to quit");
    println!();

    // Process first street name from command line if provided
    let mut current_street_name = street_name;

    loop {
        // Get street name from argument or prompt
        let street_name = match current_street_name.take() {
            Some(name) => name,
            None => {
                print!("Enter street name to parse: ");
                io::stdout().flush()?;
                let mut input = String::new();
                io::stdin().read_line(&mut input)?;
                let input = input.trim().to_string();

                // Check if user wants to quit
                if input.to_lowercase() == "q" || input.to_lowercase() == "quit" || input.is_empty()
                {
                    println!("{}", "Exiting street name parser.".yellow());
                    return Ok(());
                }

                input
            }
        };

        // Parse the street name
        match parse_street(&street_name, municipality_code) {
            Ok(parsed) => {
                println!();
                println!("{}", "Parsed Street Name Components:".bold().blue());
                println!("{}", "============================".blue());

                // Display the parsed components
                display_street_components(&parsed);
                println!();

                // Display full object details
                println!();
                println!("{}", "Full Parsed Object:".bold().blue());
                println!("{}", "=================".blue());
                println!("Original: {}", parsed.original.yellow());
                println!("Corrected: {}", parsed.corrected.green());
                println!("Normalized: {}", parsed.normalized.green());

                if let Some(generic) = &parsed.generic {
                    println!("Generic: {}", generic.cyan());
                } else {
                    println!("Generic: {}", "-".dimmed());
                }

                if let Some(generic_norm) = &parsed.generic_normalized {
                    println!("Generic Normalized: {}", generic_norm.cyan());
                } else {
                    println!("Generic Normalized: {}", "-".dimmed());
                }

                if let Some(specific) = &parsed.specific {
                    println!("Specific: {}", specific.magenta());
                } else {
                    println!("Specific: {}", "-".dimmed());
                }

                if let Some(specific_norm) = &parsed.specific_normalized {
                    println!("Specific Normalized: {}", specific_norm.magenta());
                } else {
                    println!("Specific Normalized: {}", "-".dimmed());
                }

                if let Some(det) = &parsed.determinant {
                    println!("Determinant: {}", det.blue());
                } else {
                    println!("Determinant: {}", "-".dimmed());
                }

                if let Some(det_norm) = &parsed.determinant_normalized {
                    println!("Determinant Normalized: {}", det_norm.blue());
                } else {
                    println!("Determinant Normalized: {}", "-".dimmed());
                }

                if let Some(orient) = &parsed.orientation {
                    println!("Orientation: {}", orient.yellow());
                } else {
                    println!("Orientation: {}", "-".dimmed());
                }

                if let Some(orient_norm) = &parsed.orientation_normalized {
                    println!("Orientation Normalized: {}", orient_norm.yellow());
                } else {
                    println!("Orientation Normalized: {}", "-".dimmed());
                }

                if let Some(discriminator) = &parsed.discriminator {
                    println!("Discriminator: {}", discriminator.blue());
                } else {
                    println!("Discriminator: {}", "-".dimmed());
                }

                if let Some(discriminator_norm) = &parsed.discriminator_normalized {
                    println!("Discriminator Normalized: {}", discriminator_norm.blue());
                } else {
                    println!("Discriminator Normalized: {}", "-".dimmed());
                }

                if let Some(num) = parsed.number {
                    println!("Number: {}", num.to_string().red());
                } else {
                    println!("Number: {}", "-".dimmed());
                }

                if let Some(suffix) = &parsed.number_suffix {
                    println!("Number Suffix: {}", suffix.red());
                } else {
                    println!("Number Suffix: {}", "-".dimmed());
                }
            }
            Err(e) => {
                eprintln!("{} Failed to parse street name: {}", "❌".red(), e);
            }
        }

        println!("\n{}", "---".dimmed());
        println!();
    }
}

/// Display street components with colored separators
fn display_street_components(parsed_street: &ParsedStreet) {
    // Name with normalized
    println!();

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

    print!(" {} ", "|".dimmed());

    // Discriminator
    if let Some(disc) = &parsed_street.discriminator {
        print!("{}", disc.orange());
    } else {
        print!("{}", "disc".dimmed().italic());
    }

    println!();
}
