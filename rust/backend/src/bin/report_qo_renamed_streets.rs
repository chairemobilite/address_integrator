use anyhow::Result;
use dotenv::dotenv;

/// Print, as CSV, the combined streets that match a desofficialized Quebec odonym (probably renamed)
#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    backend::cli::qo_renamed_streets::run_qo_renamed_streets_report().await
}
