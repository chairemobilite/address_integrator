use anyhow::Result;
use backend::cli::address_validator::run_address_validator_cli;
use clap::Parser;
use colored::Colorize;
use dotenv::dotenv;

/// CLI tool for validating addresses across different data sources
#[derive(Parser, Debug)]
#[command(
    name = "address-validator",
    author = "Chaire Mobilité",
    version,
    about = "Validate and analyze addresses across different data sources"
)]
struct Cli {
    /// Wait for user input for each address in prompts (including already saved addresses, perfect matches and ignored addresses)
    #[arg(short, long, default_value = "false")]
    stop_at_all_addresses: bool,

    /// Municipality code to validate (1-5 digits). If not provided, will prompt for municipality selection
    #[arg(short, long)]
    municipality_code: Option<i32>,

    /// Start validation at streets beginning with this letter
    #[arg(long)]
    start_at: Option<char>,

    /// Pause after each street so results can be reviewed (default: true). Use --confirm false to skip.
    #[arg(long)]
    confirm: Option<bool>,

    /// Query the paid Canada Post AddressComplete API. Off by default; postal codes come from RQA and/or DGEQ.
    #[arg(long, default_value_t = false)]
    canada_post: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv().ok();

    // Parse command line arguments
    let args = Cli::parse();

    // Run the address validation CLI
    match run_address_validator_cli(
        args.stop_at_all_addresses,
        args.municipality_code,
        args.start_at,
        args.confirm.unwrap_or(true), // Default to true (ask for confirmation)
        args.canada_post,
    )
    .await
    {
        Ok(_) => {
            println!("{}", "Address validation completed successfully".green());
        }
        Err(e) => {
            eprintln!("{} {}", "Error:".red(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn test_cli_parse_with_all_options() {
        let cli = Cli::parse_from([
            "address-validator",
            "--stop-at-all-addresses",
            "--municipality-code",
            "66023",
            "--start-at",
            "a",
        ]);

        assert!(cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, Some(66023));
        assert_eq!(cli.start_at, Some('a'));
        assert_eq!(cli.confirm, None);
        assert!(!cli.canada_post);
    }

    #[test]
    fn test_cli_parse_with_short_options() {
        let cli = Cli::parse_from(["address-validator", "-s", "-m", "12345"]);

        assert!(cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, Some(12345));
    }

    #[test]
    fn test_cli_parse_defaults() {
        let cli = Cli::parse_from(["address-validator"]);

        assert!(!cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, None);
        assert_eq!(cli.start_at, None);
        assert_eq!(cli.confirm, None);
        assert!(!cli.canada_post);
    }

    #[test]
    fn test_cli_parse_only_municipality_code() {
        let cli = Cli::parse_from(["address-validator", "--municipality-code", "98765"]);

        assert!(!cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, Some(98765));
    }

    #[test]
    fn test_cli_parse_only_stop_at_all_addresses() {
        let cli = Cli::parse_from(["address-validator", "--stop-at-all-addresses"]);

        assert!(cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, None);
    }

    #[test]
    fn test_cli_parse_confirm_false() {
        let cli = Cli::parse_from(["address-validator", "--confirm", "false"]);

        assert!(!cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, None);
        assert_eq!(cli.confirm, Some(false));
    }

    #[test]
    fn test_cli_parse_confirm_true() {
        let cli = Cli::parse_from(["address-validator", "--confirm", "true"]);

        assert!(!cli.stop_at_all_addresses);
        assert_eq!(cli.municipality_code, None);
        assert_eq!(cli.confirm, Some(true));
    }

    #[test]
    fn test_cli_verify() {
        // Test that the CLI definition is valid
        Cli::command().debug_assert();
    }

    #[test]
    fn test_cli_help() {
        let help = Cli::command().render_help();
        let help_text = help.to_string();

        // Check that help contains expected content
        assert!(help_text.contains("address-validator"));
        assert!(help_text.contains("stop-at-all-addresses"));
        assert!(help_text.contains("municipality-code"));
        assert!(help_text.contains("canada-post"));
        assert!(help_text.contains("Validate and analyze addresses"));
    }

    #[test]
    fn test_cli_parse_canada_post() {
        let cli = Cli::parse_from(["address-validator", "--canada-post"]);
        assert!(cli.canada_post);
    }

    #[test]
    fn test_municipality_code_validation() {
        // Test with valid 1-digit code
        let cli = Cli::parse_from(["address-validator", "-m", "1"]);
        assert_eq!(cli.municipality_code, Some(1));

        // Test with valid 5-digit code
        let cli = Cli::parse_from(["address-validator", "-m", "66023"]);
        assert_eq!(cli.municipality_code, Some(66023));
    }
}
