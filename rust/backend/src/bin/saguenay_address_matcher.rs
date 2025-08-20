//! Saguenay Address Matcher CLI Tool
//!
//! This tool matches addresses from the Saguenay region CSV file with entries
//! in the combined_addresses table, handling address format transformations
//! and municipality name mapping.

use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

/// Command line arguments for the Saguenay address matcher
#[derive(Parser, Debug)]
#[command(name = "saguenay-address-matcher")]
#[command(about = "Match Saguenay region addresses with combined_addresses table")]
pub struct Cli {
    /// Input CSV file path
    #[arg(short, long)]
    pub input: PathBuf,

    /// Output CSV file path
    #[arg(short, long)]
    pub output: PathBuf,

    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Cli::parse();

    if args.verbose {
        // Note: env_logger not available, using simple verbose flag instead
    }

    // Run the matcher
    backend::cli::saguenay_address_matcher::run_saguenay_address_matcher(
        args.input,
        args.output,
        args.verbose,
    )
    .await?;

    Ok(())
}
