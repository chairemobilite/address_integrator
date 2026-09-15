use backend::cli::import_rqa::{import_rqa, ImportRqaOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-rqa",
    author = "Chaire Mobilité",
    version,
    about = "Import the Référentiel québécois des adresses (RQA) GPKG into PostGIS"
)]
struct Cli {
    /// Path to an RQA .gpkg file, or a .zip containing one
    #[arg(short, long, value_name = "FILE", required = true)]
    file: String,

    /// GPKG layer name
    #[arg(long, default_value = "RQA")]
    layer: String,

    /// Run without writing to the database
    #[arg(long)]
    dry_run: bool,

    /// Truncate the addresses table before inserting
    #[arg(short = 'd', long)]
    truncate: bool,

    /// Skip all database operations
    #[arg(long)]
    skip_db: bool,

    /// Confirm truncate without prompting (required when not a TTY)
    #[arg(short = 'y', long)]
    yes: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args = Cli::parse();
    let options = ImportRqaOptions {
        file: args.file,
        layer: args.layer,
        dry_run: args.dry_run,
        truncate: args.truncate,
        skip_db: args.skip_db,
        yes: args.yes,
    };

    match import_rqa(options).await {
        Ok(_) => {
            println!("{}", "Import completed successfully".green());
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
    fn test_cli_parse() {
        let cli = Cli::parse_from([
            "import-rqa",
            "--file",
            "RQA.gpkg",
            "--truncate",
            "--yes",
            "--dry-run",
        ]);
        assert_eq!(cli.file, "RQA.gpkg");
        assert_eq!(cli.layer, "RQA");
        assert!(cli.truncate);
        assert!(cli.yes);
        assert!(cli.dry_run);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Référentiel québécois des adresses"));
    }
}
