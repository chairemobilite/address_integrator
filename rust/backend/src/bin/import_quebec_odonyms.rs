use backend::cli::import_quebec_odonyms::{import_quebec_odonyms, ImportQuebecOdonymsOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-quebec-odonyms",
    author = "Your Name",
    version,
    about = "Import Quebec odonyms data from CSV files into the database"
)]
struct Cli {
    /// Path to the official odonyms CSV file
    #[arg(short = 'o', long, value_name = "FILE")]
    official_file: String,

    /// Path to the desofficialized odonyms CSV file
    #[arg(short = 'f', long, value_name = "FILE")]
    desofficialized_file: String,

    /// Number of records to insert in a batch
    #[arg(short, long, default_value = "1000")]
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
async fn main() {
    // Load environment variables
    dotenv::dotenv().ok();

    // Parse command line arguments
    let cli = Cli::parse();

    // Create options struct
    let options = ImportQuebecOdonymsOptions {
        official_file: cli.official_file,
        desofficialized_file: cli.desofficialized_file,
        batch_size: cli.batch_size,
        dry_run: cli.dry_run,
        truncate: cli.truncate,
        skip_db: cli.skip_db,
    };

    // Run the import process
    match import_quebec_odonyms(options).await {
        Ok(_) => {
            println!("{}", "Import completed successfully.".green());
        }
        Err(e) => {
            eprintln!("{} {}", "Error during import:".red(), e);
            std::process::exit(1);
        }
    }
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
        assert!(about.contains("Import Quebec odonyms data"));
    }
}
