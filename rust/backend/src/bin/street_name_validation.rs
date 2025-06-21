use anyhow::Result;
use backend::cli::street_name_validation::run_street_name_validation_cli;
use clap::Parser;
use colored::Colorize;
use dotenv::dotenv;

/// CLI tool for validating street names across different data sources
#[derive(Parser, Debug)]
#[command(
    name = "street-name-validation",
    author = "Chaire Mobilité",
    version,
    about = "Validate and analyze street names across different data sources"
)]
struct Cli {
    /// Wait for user input for each street in prompts (including already saved streets, perfect matches and ignored streets)
    #[arg(short, long, default_value = "false")]
    stop_at_all_streets: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv().ok();

    // Parse command line arguments
    let args = Cli::parse();

    // Run the street name validation CLI
    match run_street_name_validation_cli(args.stop_at_all_streets).await {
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
