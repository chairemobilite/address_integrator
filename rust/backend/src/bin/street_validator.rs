use anyhow::Result;
use backend::cli::street_validator::run_street_validator_cli;
use clap::Parser;
use colored::Colorize;
use dotenv::dotenv;

/// CLI tool for validating street names across different data sources
#[derive(Parser, Debug)]
#[command(
    name = "street-validator",
    author = "Chaire Mobilité",
    version,
    about = "Validate and analyze street names across different data sources"
)]
struct Cli {
    /// Wait for user input for each street in prompts (including already saved streets, perfect matches and ignored streets)
    #[arg(short, long, default_value = "false")]
    stop_at_all_streets: bool,

    /// Municipality code to validate (1-5 digits). If not provided, will prompt for municipality selection
    #[arg(short, long)]
    municipality_code: Option<i32>,

    /// Start validation at streets beginning with this letter (only works with --stop-at-all-streets)
    #[arg(long)]
    start_at: Option<char>,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv().ok();

    // Parse command line arguments
    let args = Cli::parse();

    // Run the street name validation CLI
    match run_street_validator_cli(
        args.stop_at_all_streets,
        args.municipality_code,
        args.start_at,
    )
    .await
    {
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
