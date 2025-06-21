use backend::cli::import_quebec_odonyms::{import_quebec_odonyms, ImportQuebecOdonymsOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-quebec-odonyms",
    author = "Chaire Mobilité",
    version,
    about = "Import Quebec odonyms into the database"
)]
struct Cli {
    /// Path to the official odonyms CSV file
    #[arg(short = 'o', long, value_name = "FILE")]
    official_file: String,

    /// Path to the desofficialized odonyms CSV file
    #[arg(short = 'f', long, value_name = "FILE")]
    desofficialized_file: String,

    /// Batch size for database operations
    #[arg(short = 'b', long, default_value = "1000")]
    batch_size: usize,

    /// Run without inserting data into the database
    #[arg(long)]
    dry_run: bool,

    /// Truncate the tables before inserting data
    #[arg(short = 'd', long)]
    truncate: bool,

    /// Skip all database operations - useful for testing file processing
    #[arg(long)]
    skip_db: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Config is automatically initialized when used
    let args = Cli::parse();

    // Validate that both files are provided
    if args.official_file.is_empty() || args.desofficialized_file.is_empty() {
        eprintln!(
            "{}",
            "Error: Both --official-file and --desofficialized-file must be provided.".red()
        );
        std::process::exit(1);
    }

    // Create options struct
    let options = ImportQuebecOdonymsOptions {
        official_file: args.official_file,
        desofficialized_file: args.desofficialized_file,
        batch_size: args.batch_size,
        dry_run: args.dry_run,
        truncate: args.truncate,
        skip_db: args.skip_db,
    };

    // Run the import process
    match import_quebec_odonyms(options).await {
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
            "import-quebec-odonyms",
            "--official-file",
            "official.csv",
            "--desofficialized-file",
            "desofficialized.csv",
            "--batch-size",
            "500",
            "--dry-run",
        ]);

        assert_eq!(cli.official_file, "official.csv");
        assert_eq!(cli.desofficialized_file, "desofficialized.csv");
        assert_eq!(cli.batch_size, 500);
        assert!(cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_defaults() {
        let cli = Cli::parse_from([
            "import-quebec-odonyms",
            "--official-file",
            "official.csv",
            "--desofficialized-file",
            "desofficialized.csv",
        ]);

        assert_eq!(cli.official_file, "official.csv");
        assert_eq!(cli.desofficialized_file, "desofficialized.csv");
        assert_eq!(cli.batch_size, 1000); // Default value
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Import Quebec odonyms into the database"));
    }
}
