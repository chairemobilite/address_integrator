use backend::cli::import_quebec_toponyms::{parse_records, replace_desofficialized_toponyms};
use clap::Parser;
use std::fs::File;

#[derive(Parser, Debug)]
#[command(
    name = "import-quebec-toponyms",
    author = "Chaire Mobilité",
    version,
    about = "Replace the Toponymie Québec desofficialized toponyms table by the CSV file"
)]
struct Cli {
    /// Path to the desofficialized toponyms CSV file (Données Québec)
    #[arg(short = 'f', long, value_name = "FILE")]
    desofficialized_file: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    let records = parse_records(File::open(&args.desofficialized_file)?)?;
    let inserted = replace_desofficialized_toponyms(&records).await?;
    println!("✅ {inserted} desofficialized toponyms imported");
    Ok(())
}
