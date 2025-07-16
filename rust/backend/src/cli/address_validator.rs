use anyhow::Result;
use colored::*;

/// Main CLI function for address validation
pub async fn run_address_validator_cli(
    stop_at_all_addresses: bool,
    municipality_code: Option<i32>,
) -> Result<()> {
    println!("{}", "\n\n\nAddress Validation CLI".bold().cyan());
    println!("{}", "======================".cyan());
    println!();

    // Get the municipality to validate
    let selected_municipality = if let Some(code) = municipality_code {
        // Use provided municipality code
        match super::street_validation::input::municipality::get_municipality_by_code_input(code)
            .await
        {
            Ok(municipality) => {
                println!(
                    "✅ Using municipality: {} ({})",
                    municipality.name.green(),
                    code.to_string().yellow()
                );
                municipality
            }
            Err(e) => {
                eprintln!(
                    "{} Invalid municipality code {}: {}",
                    "❌".red(),
                    code.to_string().yellow(),
                    e.to_string().red()
                );
                std::process::exit(1);
            }
        }
    } else {
        // Ask for municipality interactively
        match super::street_validation::input::municipality::get_municipality_input().await {
            Ok(municipality) => municipality,
            Err(e) => {
                eprintln!("{} {}", "❌".red(), e.to_string().red());
                std::process::exit(1);
            }
        }
    };

    // Display municipality information
    display_municipality_info(&selected_municipality, stop_at_all_addresses);

    println!();
    println!(
        "{}",
        "Address validation logic will be implemented here...".yellow()
    );
    println!();

    Ok(())
}

/// Display municipality information and validation settings
fn display_municipality_info(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::quebec_municipalities::queries::Municipality;

    #[test]
    fn test_display_municipality_info_with_stop_at_all_addresses() {
        let municipality = Municipality {
            id: 1,
            code_int: Some(66023),
            name: "Montréal".to_string(),
        };

        // This test mainly ensures the function doesn't panic
        // In a real test environment, you might want to capture output
        display_municipality_info(&municipality, true);
    }

    #[test]
    fn test_display_municipality_info_without_stop_at_all_addresses() {
        let municipality = Municipality {
            id: 2,
            code_int: Some(12345),
            name: "Test Municipality".to_string(),
        };

        // This test mainly ensures the function doesn't panic
        display_municipality_info(&municipality, false);
    }

    #[test]
    fn test_display_municipality_info_with_no_code() {
        let municipality = Municipality {
            id: 3,
            code_int: None,
            name: "No Code Municipality".to_string(),
        };

        // This test mainly ensures the function doesn't panic when code_int is None
        display_municipality_info(&municipality, false);
    }

    // Note: Integration tests for run_address_validator_cli should be placed in the
    // /tests directory since they require database connections. Unit tests here
    // should only test functions that don't require external dependencies.
}
