use anyhow::Result;
use backend::db::combined::registry_alignment::new_units::{place_new_units, NewUnitsReport};
use backend::db::property_registry::connection::is_reference;
use clap::Parser;
use dotenv::dotenv;

#[derive(Parser, Debug)]
#[command(
    name = "place-new-units",
    author = "Chaire Mobilité",
    version,
    about = "Place the new units of the property registry on their OSM address, with the RQA point placed there by hand before the registry had them"
)]
struct Cli {
    /// Only print what would be done
    #[arg(long)]
    dry_run: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    let Cli { dry_run } = Cli::parse();
    let NewUnitsReport {
        placed,
        left,
        waiting,
    } = place_new_units(is_reference(), dry_run).await?;
    let action = if dry_run { "To place" } else { "Placed" };
    println!("{action}: {}", placed.len());
    for address in placed {
        println!("  {address}");
    }
    println!("To place by hand in iD: {}", left.len());
    for (address, reason) in left {
        println!("  {address}: {reason}");
    }
    println!("Without unit in their lot yet: {}", waiting.len());
    Ok(())
}
