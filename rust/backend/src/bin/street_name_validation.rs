use anyhow::Result;
use backend::cli::street_name_validation::run_street_name_validation_cli;
use dotenv::dotenv;

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv().ok();

    // Run the street name validation CLI
    run_street_name_validation_cli().await
}
