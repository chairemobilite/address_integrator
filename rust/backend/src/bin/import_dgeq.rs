use backend::cli::import_dgeq::{import_dgeq, ImportDgeqOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[command(
    name = "import-dgeq",
    author = "Chaire Mobilité",
    version,
    about = "Import DGEQ (Directeur général des élections du Québec) data from CSV files into the database"
)]
struct Cli {
    /// Path to the municipalities CSV file
    #[arg(short = 'm', long, value_name = "FILE")]
    municipalities_file: String,

    /// Path to the odonyms CSV file
    #[arg(short = 'o', long, value_name = "FILE")]
    odonyms_file: String,

    /// Path to the odonym components CSV file
    #[arg(short = 'c', long, value_name = "FILE")]
    odonym_components_file: String,

    /// Path to the addresses CSV file
    #[arg(short = 'a', long, value_name = "FILE")]
    addresses_file: String,

    /// Path to the element codes CSV file
    #[arg(short = 'e', long, value_name = "FILE")]
    element_codes_file: String,

    /// Path to the element code values CSV file
    #[arg(short = 'v', long, value_name = "FILE")]
    element_code_values_file: String,

    /// Path to the postal codes CSV file
    #[arg(short = 'p', long, value_name = "FILE")]
    postal_codes_file: String,

    /// Path to the MRCs CSV file
    #[arg(short = 'r', long, value_name = "FILE")]
    mrcs_file: String,

    /// Path to the administrative regions CSV file
    #[arg(short = 'g', long, value_name = "FILE")]
    administrative_regions_file: String,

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
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Config is automatically initialized when used
    let args = Cli::parse();

    // Create options struct
    let options = ImportDgeqOptions {
        municipalities_file: args.municipalities_file,
        odonyms_file: args.odonyms_file,
        odonym_components_file: args.odonym_components_file,
        addresses_file: args.addresses_file,
        element_codes_file: args.element_codes_file,
        element_code_values_file: args.element_code_values_file,
        postal_codes_file: args.postal_codes_file,
        mrcs_file: args.mrcs_file,
        administrative_regions_file: args.administrative_regions_file,
        batch_size: args.batch_size,
        dry_run: args.dry_run,
        truncate: args.truncate,
        skip_db: args.skip_db,
    };

    // Run the import process
    match import_dgeq(options).await {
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
            "import-dgeq",
            "--municipalities-file",
            "municipalities.csv",
            "--odonyms-file",
            "odonyms.csv",
            "--odonym-components-file",
            "components.csv",
            "--addresses-file",
            "addresses.csv",
            "--element-codes-file",
            "element_codes.csv",
            "--element-code-values-file",
            "element_code_values.csv",
            "--postal-codes-file",
            "postal_codes.csv",
            "--mrcs-file",
            "mrcs.csv",
            "--administrative-regions-file",
            "regions.csv",
            "--batch-size",
            "500",
            "--dry-run",
        ]);

        assert_eq!(cli.municipalities_file, "municipalities.csv");
        assert_eq!(cli.odonyms_file, "odonyms.csv");
        assert_eq!(cli.odonym_components_file, "components.csv");
        assert_eq!(cli.addresses_file, "addresses.csv");
        assert_eq!(cli.element_codes_file, "element_codes.csv");
        assert_eq!(cli.element_code_values_file, "element_code_values.csv");
        assert_eq!(cli.postal_codes_file, "postal_codes.csv");
        assert_eq!(cli.mrcs_file, "mrcs.csv");
        assert_eq!(cli.administrative_regions_file, "regions.csv");
        assert_eq!(cli.batch_size, 500);
        assert!(cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_defaults() {
        let cli = Cli::parse_from([
            "import-dgeq",
            "--municipalities-file",
            "municipalities.csv",
            "--odonyms-file",
            "odonyms.csv",
            "--odonym-components-file",
            "components.csv",
            "--addresses-file",
            "addresses.csv",
            "--element-codes-file",
            "element_codes.csv",
            "--element-code-values-file",
            "element_code_values.csv",
            "--postal-codes-file",
            "postal_codes.csv",
            "--mrcs-file",
            "mrcs.csv",
            "--administrative-regions-file",
            "regions.csv",
        ]);

        assert_eq!(cli.batch_size, 1000); // Default value
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Import DGEQ (Directeur général des élections du Québec) data"));
    }
}
