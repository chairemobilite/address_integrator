use anyhow::Result;
use clap::Parser;
use dotenv::dotenv;

/// CLI tool for parsing street names
#[derive(Parser, Debug)]
#[command(
    name = "parse-street-name",
    author = "Chaire Mobilité",
    version,
    about = "Parse and display street name components"
)]
struct Cli {
    /// Street name to parse
    #[arg(short, long)]
    street: Option<String>,

    /// Municipality code used by the parser (default: 1)
    #[arg(short, long, default_value_t = 1)]
    municipality_code: i32,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv().ok();

    // Parse command line arguments
    let args = Cli::parse();

    // Run the parse street name CLI directly
    backend::cli::parse_street::run_parse_street_cli(args.street, args.municipality_code).await
}
