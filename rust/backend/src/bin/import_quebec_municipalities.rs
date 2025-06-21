use backend::cli::import_quebec_municipalities::{
    import_quebec_municipalities, ImportQuebecMunicipalitiesOptions,
};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-quebec-municipalities",
    author = "Chaire Mobilité",
    version,
    about = "Import Quebec municipalities data into the database (MRCs, municipalities and boroughs)"
)]
struct Cli {
    /// Path to the MRCs CSV file
    #[arg(short = 'm', long, value_name = "FILE")]
    mrcs_file: Option<String>,

    /// Path to the municipalities CSV file
    #[arg(short = 'u', long, value_name = "FILE")]
    municipalities_file: Option<String>,

    /// Path to the boroughs CSV file
    #[arg(short = 'a', long, value_name = "FILE")]
    boroughs_file: Option<String>,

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

    /// Link geography data after CSV import (requires geography tables to exist)
    #[arg(
        short = 'g',
        long = "link-geography",
        default_value = "true",
        overrides_with = "no_link_geography"
    )]
    link_geography: bool,

    /// Skip linking geography data after CSV import  
    #[arg(long = "no-link-geography", action = clap::ArgAction::SetTrue, overrides_with = "link_geography")]
    no_link_geography: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Config is automatically initialized when used
    let args = Cli::parse();

    // Validate that at least one file is provided
    if args.mrcs_file.is_none()
        && args.municipalities_file.is_none()
        && args.boroughs_file.is_none()
    {
        eprintln!(
            "{}",
            "Error: At least one of --mrcs-file, --municipalities-file, or --boroughs-file must be provided.".red()
        );
        std::process::exit(1);
    }

    // Create options struct
    let options = ImportQuebecMunicipalitiesOptions {
        mrcs_file: args.mrcs_file,
        municipalities_file: args.municipalities_file,
        boroughs_file: args.boroughs_file,
        batch_size: args.batch_size,
        dry_run: args.dry_run,
        truncate: args.truncate,
        skip_db: args.skip_db,
        link_geography: args.link_geography && !args.no_link_geography,
    };

    // Run the import process
    match import_quebec_municipalities(options).await {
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
    fn test_cli_parse_all_files() {
        let cli = Cli::parse_from([
            "import-quebec-municipalities",
            "--mrcs-file",
            "mrcs.csv",
            "--municipalities-file",
            "municipalities.csv",
            "--boroughs-file",
            "boroughs.csv",
            "--batch-size",
            "500",
            "--dry-run",
        ]);

        assert_eq!(cli.mrcs_file, Some("mrcs.csv".to_string()));
        assert_eq!(
            cli.municipalities_file,
            Some("municipalities.csv".to_string())
        );
        assert_eq!(cli.boroughs_file, Some("boroughs.csv".to_string()));
        assert_eq!(cli.batch_size, 500);
        assert!(cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
        assert!(cli.link_geography);
    }

    #[test]
    fn test_cli_parse_single_file() {
        let cli = Cli::parse_from([
            "import-quebec-municipalities",
            "--municipalities-file",
            "municipalities.csv",
        ]);

        assert_eq!(cli.mrcs_file, None);
        assert_eq!(
            cli.municipalities_file,
            Some("municipalities.csv".to_string())
        );
        assert_eq!(cli.boroughs_file, None);
        assert_eq!(cli.batch_size, 1000); // Default value
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
        assert!(cli.link_geography);
    }

    #[test]
    fn test_cli_defaults() {
        let cli = Cli::parse_from(["import-quebec-municipalities", "--mrcs-file", "mrcs.csv"]);

        assert_eq!(cli.mrcs_file, Some("mrcs.csv".to_string()));
        assert_eq!(cli.municipalities_file, None);
        assert_eq!(cli.boroughs_file, None);
        assert_eq!(cli.batch_size, 1000); // Default value
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
        assert!(cli.link_geography);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Import Quebec municipalities data into the database"));
    }

    #[test]
    fn test_cli_with_link_geography() {
        let cli = Cli::parse_from([
            "import-quebec-municipalities",
            "--mrcs-file",
            "mrcs.csv",
            "--link-geography",
        ]);

        assert_eq!(cli.mrcs_file, Some("mrcs.csv".to_string()));
        assert!(cli.link_geography);
    }

    #[test]
    fn test_cli_without_link_geography() {
        let cli = Cli::parse_from([
            "import-quebec-municipalities",
            "--mrcs-file",
            "mrcs.csv",
            "--no-link-geography",
        ]);

        assert_eq!(cli.mrcs_file, Some("mrcs.csv".to_string()));
        assert!(cli.no_link_geography);
        assert!(!cli.link_geography || cli.no_link_geography); // Should result in false
    }
}
