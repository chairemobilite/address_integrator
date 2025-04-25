use backend::cli::import_stat_can_oda::{import_stat_can_oda, ImportStatCanOdaOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-statcan-oda",
    author = "Your Name",
    version,
    about = "Import Statistics Canada ODA data from CSV files into the database"
)]
struct Cli {
    /// Path to the CSV file
    #[arg(short, long, value_name = "FILE")]
    file: String,

    /// Number of records to insert in a batch
    #[arg(short, long, default_value = "1000")]
    batch_size: usize,

    /// Run without inserting data into the database
    #[arg(long)]
    dry_run: bool,

    /// Truncate the table before inserting data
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
    let options = ImportStatCanOdaOptions {
        file: cli.file,
        batch_size: cli.batch_size,
        dry_run: cli.dry_run,
        truncate: cli.truncate,
        skip_db: cli.skip_db,
    };

    // Run the import process
    match import_stat_can_oda(options).await {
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
            "import-statcan-oda",
            "--file",
            "test.csv",
            "--batch-size",
            "500",
            "--dry-run",
        ]);

        assert_eq!(cli.file, "test.csv");
        assert_eq!(cli.batch_size, 500);
        assert!(cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_defaults() {
        let cli = Cli::parse_from(["import-statcan-oda", "--file", "test.csv"]);

        assert_eq!(cli.file, "test.csv");
        assert_eq!(cli.batch_size, 1000); // Default value
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Import Statistics Canada ODA data"));
    }
}
