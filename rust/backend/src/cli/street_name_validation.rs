use anyhow::Result;
use colored::*;
// use dialoguer::{theme::ColorfulTheme, Select};

/// Main CLI function for street name validation
pub async fn run_street_name_validation_cli(stop_at_all_streets: bool) -> Result<()> {
    println!("{}", "\n\n\nStreet Name Validation CLI".bold().cyan());
    println!("{}", "==========================".cyan());
    println!();

    // Get the municipality to validate
    let selected_municipality =
        match super::street_validation::input::municipality::get_municipality_input().await {
            Ok(municipality) => municipality,
            Err(e) => {
                eprintln!("{} {}", "❌".red(), e.to_string().red());
                std::process::exit(1);
            }
        };

    // If stop_at_all_streets wasn't provided via command line, ask the user interactively
    // Uncomment if you want to ask the user for stop_at_all_streets flag at launch
    // instead of using the default value from the command line
    // Also uncomment "use dialoguer::{theme::ColorfulTheme, Select};" above
    /* let stop_at_all_streets = if stop_at_all_streets {
        true
    } else {
        let theme = ColorfulTheme::default();
        Select::with_theme(&theme)
            .with_prompt("Show all streets in prompts (including perfect matches)?")
            .items(&["No (default)", "Yes"])
            .default(0)
            .interact()?
            == 1
    };*/

    println!();
    println!("{}", "Selected Municipality:".bold().green());
    println!("   {}: {}", "ID".bold(), selected_municipality.id);
    println!(
        "   {}: {}",
        "Code".bold(),
        selected_municipality.code_int.unwrap().to_string().yellow()
    );
    println!(
        "   {}: {}",
        "Name".bold(),
        selected_municipality.name.cyan()
    );
    if stop_at_all_streets {
        println!(
            "   {}: {}",
            "Mode".bold(),
            "You will be prompted for each street, including already saved streets, perfect matches and ignored streets".magenta()
        );
    } else {
        println!("   {}: {}", "Mode".bold(), "You will be prompted only for streets that are not yet validated/saved as combined street".magenta());
    }

    // Load existing combined street data for this municipality
    // (combined streets, street validations and ignored streets)
    let municipality_code = selected_municipality.code_int.unwrap();
    let existing_combined_street_data =
        match super::street_validation::persistence::load_municipality_street_data(
            municipality_code,
        )
        .await
        {
            Ok(data) => data,
            Err(e) => {
                eprintln!(
                    "{} Error loading existing street data: {}",
                    "⚠️".yellow(),
                    e.to_string().yellow()
                );
                println!("Continuing with empty street data...");
                super::street_validation::persistence::CombinedStreetData::new()
            }
        };

    // Fetch all street names from all sources
    let street_data =
        match super::street_validation::data_fetcher::fetch_all_street_names_from_sources(
            municipality_code,
        )
        .await
        {
            Ok(data) => data,
            Err(e) => {
                eprintln!("{} Error fetching street names: {}", "❌".red(), e);
                std::process::exit(1);
            }
        };

    // Analyse/validate data and display results and stats
    if let Err(e) = super::street_validation::analysis::analyze_and_display_results(
        &street_data,
        municipality_code,
        stop_at_all_streets,
        &existing_combined_street_data,
    )
    .await
    {
        eprintln!("{} Error analyzing street names: {}", "❌".red(), e);
        std::process::exit(1);
    }

    println!();
    println!("Street name analysis completed!");

    Ok(())
}

#[cfg(test)]
mod tests {

    use crate::cli::street_validation::utils::normalization::normalize_street_name;
    use crate::db::quebec_municipalities::queries::Municipality;

    #[test]
    fn test_municipality_display_name() {
        let municipality = Municipality {
            id: 1,
            code_int: Some(12345),
            name: "Montreal".to_string(),
        };
        assert_eq!(municipality.display_name(), "Montreal (12345)");
    }

    #[test]
    fn test_normalize_street_name() {
        assert_eq!(normalize_street_name("Rue  de  la  Paix"), "rue de la paix");
        assert_eq!(
            normalize_street_name("  AVENUE PRINCIPALE  "),
            "avenue principale"
        );
        assert_eq!(
            normalize_street_name("Boulevard Saint-Laurent"),
            "boulevard saint-laurent"
        );
    }
}
