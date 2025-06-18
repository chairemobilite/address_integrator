use anyhow::Result;
use backend::cli::street_name_validation::run_street_name_validation_cli;
use clap::Parser;
use colored::Colorize;
use dotenv::dotenv;

/// CLI tool for validating street names across different data sources
#[derive(Parser, Debug)]
#[command(
    name = "street-name-validation",
    author = "Your Name",
    version,
    about = "Validate and analyze street names across different data sources"
)]
struct Cli {
    /// Show all streets in prompts (including perfect matches)
    #[arg(short, long)]
    show_all: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv().ok();

    // Parse command line arguments
    let args = Cli::parse();

    // Run the street name validation CLI
    match run_street_name_validation_cli(args.show_all).await {
        Ok(_) => {
            println!(
                "{}",
                "Street name validation completed successfully".green()
            );
        }
        Err(e) => {
            eprintln!("{} {}", "Error:".red(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}
