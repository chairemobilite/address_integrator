use backend::cli::import_stat_can_oda::{import_stat_can_oda, ImportStatCanOdaOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-statcan-oda",
    author = "Chaire Mobilité",
    version,
    about = "Import Statistics Canada ODA data into the database"
)]
struct Cli {
    /// CSV file to import
    #[arg(short, long, value_name = "FILE", required = true)]
    file: String,

    /// Batch size for database operations
    #[arg(short = 'b', long, default_value = "1000")]
    batch_size: usize,

    /// Run without inserting data into the database
    #[arg(long)]
    dry_run: bool,

    /// Truncate the tables before inserting data
    #[arg(short = 'd', long)]
    truncate: bool,

    /// Skip all database operations - useful for testing
    #[arg(long)]
    skip_db: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Config is automatically initialized when used
    let args = Cli::parse();

    // Create options struct
    let options = ImportStatCanOdaOptions {
        file: args.file,
        batch_size: args.batch_size,
        dry_run: args.dry_run,
        truncate: args.truncate,
        skip_db: args.skip_db,
    };

    // Call the function to import data
    match import_stat_can_oda(options).await {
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
