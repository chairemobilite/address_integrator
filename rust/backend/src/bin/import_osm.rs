use backend::cli::import_osm::{import_osm, ImportOsmOptions};
use clap::Parser;
use colored::Colorize;

#[derive(Parser, Debug)]
#[clap(author, version, about = "Import OpenStreetMap data into the database", long_about = None)]
struct Cli {
    /// The relation ID to import
    #[clap(long, value_name = "RELATION_ID")]
    relation_id: Option<String>,

    /// Municipality code (e.g., Quebec municipality code)
    #[clap(long, value_name = "CODE")]
    municipality_code: Option<i32>,

    /// GeoJSON polygon file path
    #[clap(long, value_name = "FILE")]
    geojson_polygon_file: Option<String>,

    /// Import streets data
    #[clap(long)]
    streets: bool,

    /// Import addresses data
    #[clap(long)]
    addresses: bool,

    /// Import the buildings, with their entrance nodes (needs --municipality-code)
    #[clap(long)]
    buildings: bool,

    /// Number of records to insert at once
    #[clap(long, default_value = "1000")]
    batch_size: usize,

    /// Dry run (don't modify database)
    #[clap(long)]
    dry_run: bool,

    /// Truncate tables before import
    #[clap(long)]
    truncate: bool,

    /// Skip database operations entirely
    #[clap(long)]
    skip_db: bool,

    /// Output file path (for saving query responses)
    #[clap(long, value_name = "FILE")]
    output_file: Option<String>,

    /// Request timeout in seconds
    #[clap(long, default_value = "120")]
    timeout: u64,

    /// Confirm the deletion of existing data without prompting (required when not a TTY)
    #[arg(short = 'y', long)]
    yes: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Config is automatically initialized when used
    let args = Cli::parse();

    // At least one import type must be specified
    if !args.streets && !args.addresses && !args.buildings {
        eprintln!(
            "{}",
            "Error: You must specify at least one of --streets, --addresses or --buildings".red()
        );
        std::process::exit(1);
    }

    // At least one of relation_id, municipality_code, or geojson_polygon_file must be specified
    if args.relation_id.is_none()
        && args.municipality_code.is_none()
        && args.geojson_polygon_file.is_none()
    {
        eprintln!(
            "{}",
            "Error: You must specify one of --relation-id, --municipality-code, or --geojson-polygon-file"
                .red()
        );
        std::process::exit(1);
    }

    let import_options = ImportOsmOptions {
        relation_id: args.relation_id,
        municipality_code: args.municipality_code,
        geojson_polygon_file: args.geojson_polygon_file,
        import_streets: args.streets,
        import_addresses: args.addresses,
        import_buildings: args.buildings,
        batch_size: args.batch_size,
        dry_run: args.dry_run,
        truncate: args.truncate,
        skip_db: args.skip_db,
        output_file: args.output_file,
        timeout: args.timeout,
        yes: args.yes,
    };

    import_osm(import_options).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn test_cli_parse_relation_id() {
        let cli = Cli::parse_from([
            "import-osm",
            "--relation-id",
            "12345",
            "--batch-size",
            "500",
            "--streets",
        ]);

        assert_eq!(cli.relation_id, Some("12345".to_string()));
        assert_eq!(cli.batch_size, 500);
        assert!(cli.streets);
        assert!(!cli.addresses);
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert!(!cli.skip_db);
        assert_eq!(cli.geojson_polygon_file, None);
    }

    #[test]
    fn test_cli_rejects_invalid_municipality_code() {
        assert!(Cli::try_parse_from(["import-osm", "--municipality-code", "abc"]).is_err());
    }

    #[test]
    fn test_cli_parse_municipality_code() {
        let cli = Cli::parse_from([
            "import-osm",
            "--municipality-code",
            "12345",
            "--streets",
            "--addresses",
        ]);

        assert_eq!(cli.municipality_code, Some(12345));
        assert!(cli.streets);
        assert!(cli.addresses);
        assert_eq!(cli.geojson_polygon_file, None);
    }

    #[test]
    fn test_cli_parse_geojson_polygon() {
        let cli = Cli::parse_from([
            "import-osm",
            "--geojson-polygon-file",
            "path/to/polygon.geojson",
            "--streets",
            "--addresses",
        ]);

        assert_eq!(
            cli.geojson_polygon_file,
            Some("path/to/polygon.geojson".to_string())
        );
        assert!(cli.streets);
        assert!(cli.addresses);
        assert_eq!(cli.municipality_code, None);
        assert_eq!(cli.relation_id, None);
    }

    #[test]
    fn test_cli_defaults() {
        let cli = Cli::parse_from(["import-osm", "--relation-id", "12345"]);

        assert_eq!(cli.batch_size, 1000); // Default value
        assert!(!cli.streets); // But import_streets will be true by default logic in main
        assert!(!cli.addresses);
        assert!(!cli.dry_run);
        assert!(!cli.truncate);
        assert_eq!(cli.geojson_polygon_file, None);
    }

    #[test]
    fn test_cli_help() {
        let about = Cli::command().get_about().unwrap().to_string();
        assert!(about.contains("Import OpenStreetMap data"));
    }
}
