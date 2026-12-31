use anyhow::{Context, Result};
use backend::api::{parse_allowed_origins, router};
use backend::cli::update_rqa::log_new_published_file;
use clap::Parser;
use dotenv::dotenv;
use shared::config;

/// Socket.IO server for the validation web interface
#[derive(Parser)]
struct Arguments {
    /// Port to listen on, the API_PORT environment variable or 3001 by default
    #[arg(long)]
    port: Option<u16>,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    tracing_subscriber::fmt::init();
    let port = match Arguments::parse().port {
        Some(port) => port.to_string(),
        None => config::get_env_value("API_PORT", "3001"),
    };
    let allowed_origins = parse_allowed_origins(&config::get_env_value("API_ALLOWED_ORIGINS", ""))
        .context("API_ALLOWED_ORIGINS")?;
    let address = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&address).await?;
    tracing::info!("API listening on http://{address}");
    // The server does not wait for the site of the MRNF
    tokio::spawn(log_new_published_file());
    axum::serve(listener, router(allowed_origins)).await?;
    Ok(())
}
