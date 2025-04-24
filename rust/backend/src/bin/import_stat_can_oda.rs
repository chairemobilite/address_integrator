use backend::cli::import_stat_can_oda::{import_stat_can_oda, ImportStatCanOdaOptions};
use backend::utils::env_utils::get_env_value;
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

    /// Table name to insert data into (default from env or 'canada')
    #[arg(short, long)]
    table: Option<String>,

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

    // Get table name from CLI or environment variable with debug info
    let table = match &cli.table {
        Some(t) => {
            println!("Using table name from CLI argument: {}", t);
            t.clone()
        }
        None => {
            // Try to get from .env.json with our utility
            let table_name = get_env_value("DB_STAT_CAN_ODA_TABLE", "canada");
            println!("Using table name from environment: {}", table_name);
            table_name
        }
    };

    // Create options struct
    let options = ImportStatCanOdaOptions {
        file: cli.file,
        batch_size: cli.batch_size,
        table,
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
    use std::env;

    #[test]
    fn test_cli_parse() {
        let cli = Cli::parse_from([
            "import-statcan-oda",
            "--file",
            "test.csv",
            "--batch-size",
            "500",
            "--table",
            "test_table",
            "--dry-run",
        ]);

        assert_eq!(cli.file, "test.csv");
        assert_eq!(cli.batch_size, 500);
        assert_eq!(cli.table, Some("test_table".to_string()));
        assert!(cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_defaults() {
        let cli = Cli::parse_from(["import-statcan-oda", "--file", "test.csv"]);

        assert_eq!(cli.file, "test.csv");
        assert_eq!(cli.batch_size, 1000); // Default value
        assert_eq!(cli.table, None);
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Import Statistics Canada ODA data"));
    }

    #[test]
    fn test_get_table_name() {
        // Back up environment
        let original_env = env::var("DB_STAT_CAN_ODA_TABLE").ok();

        // Set test environment
        env::set_var("DB_STAT_CAN_ODA_TABLE", "env_table");

        // Test CLI override
        let cli = Cli {
            file: "test.csv".to_string(),
            batch_size: 1000,
            table: Some("cli_table".to_string()),
            dry_run: false,
            truncate: false,
            skip_db: false,
        };

        let options = ImportStatCanOdaOptions {
            file: cli.file,
            batch_size: cli.batch_size,
            table: match &cli.table {
                Some(t) => t.clone(),
                None => get_env_value("DB_STAT_CAN_ODA_TABLE", "canada"),
            },
            dry_run: cli.dry_run,
            truncate: cli.truncate,
            skip_db: cli.skip_db,
        };

        assert_eq!(options.table, "cli_table");

        // Test environment fallback
        let cli = Cli {
            file: "test.csv".to_string(),
            batch_size: 1000,
            table: None,
            dry_run: false,
            truncate: false,
            skip_db: false,
        };

        let options = ImportStatCanOdaOptions {
            file: cli.file,
            batch_size: cli.batch_size,
            table: match &cli.table {
                Some(t) => t.clone(),
                None => get_env_value("DB_STAT_CAN_ODA_TABLE", "canada"),
            },
            dry_run: cli.dry_run,
            truncate: cli.truncate,
            skip_db: cli.skip_db,
        };

        assert_eq!(options.table, "env_table");

        // Restore environment
        match original_env {
            Some(val) => env::set_var("DB_STAT_CAN_ODA_TABLE", val),
            None => env::remove_var("DB_STAT_CAN_ODA_TABLE"),
        }
    }
}
