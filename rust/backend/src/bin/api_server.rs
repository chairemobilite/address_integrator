use anyhow::Result;
use dotenv::dotenv;
use shared::config;

/// Socket.IO server for the validation web interface (port from API_PORT, default 3001)
#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    tracing_subscriber::fmt::init();
    let address = format!("127.0.0.1:{}", config::get_env_value("API_PORT", "3001"));
    let listener = tokio::net::TcpListener::bind(&address).await?;
    tracing::info!("API listening on http://{address}");
    axum::serve(listener, backend::api::router()).await?;
    Ok(())
}
