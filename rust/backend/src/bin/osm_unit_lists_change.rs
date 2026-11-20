use anyhow::Result;
use clap::Parser;
use dotenv::dotenv;

/// Print, as an osmChange document, the OSM addresses of a municipality whose `addr:flats` lacks the address
/// without unit, with it added
#[derive(Parser, Debug)]
#[command(name = "osm-unit-lists-change", author = "Chaire Mobilité", version)]
struct Cli {
    /// Municipality of the combined addresses
    #[arg(short, long)]
    municipality_code: i32,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    let args = Cli::parse();
    backend::cli::osm_unit_lists::run_osm_unit_lists_change(args.municipality_code).await
}
