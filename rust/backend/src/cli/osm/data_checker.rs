use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Confirm};

/// Check if OSM data is empty for the municipality and offer to import if needed
pub async fn check_and_handle_empty_osm_data(municipality_code: i32) -> Result<()> {
    println!();
    println!("{}", "Checking OpenStreetMap data...".cyan());

    // Check if OSM data exists for this municipality
    let (streets_count, _addresses_count) =
        crate::cli::import_osm::check_existing_osm_data(municipality_code).await?;

    if streets_count == 0 {
        println!(
            "   {} OpenStreetMap data is empty for municipality {}",
            "⚠️".yellow(),
            municipality_code.to_string().yellow()
        );
        println!("   To get complete validation results, OSM data should be imported first.");

        let theme = ColorfulTheme::default();
        let should_import = Confirm::with_theme(&theme)
            .with_prompt("Would you like to automatically import OpenStreetMap street data for this municipality?")
            .default(false)
            .interact()?;

        if should_import {
            println!();
            println!("{}", "Importing OpenStreetMap street data...".cyan());

            let import_options = crate::cli::import_osm::ImportOsmOptions {
                relation_id: None,
                municipality_code: Some(municipality_code),
                geojson_polygon_file: None,
                import_streets: true,
                import_addresses: false, // Only import streets as requested
                batch_size: 1000,
                dry_run: false,
                truncate: true, // Clear existing OSM data before import
                skip_db: false,
                output_file: None,
                timeout: 120,
            };

            match crate::cli::import_osm::import_osm(import_options).await {
                Ok(()) => {
                    println!(
                        "   {} OpenStreetMap data imported successfully!",
                        "✓".green()
                    );
                }
                Err(e) => {
                    eprintln!(
                        "   {} Error importing OpenStreetMap data: {}",
                        "❌".red(),
                        e.to_string().red()
                    );
                    println!("   You may need to run the import manually later:");
                    println!(
                        "   cargo run --bin import-osm -- --municipality-code {} --streets",
                        municipality_code
                    );
                }
            }
        } else {
            println!(
                "   {} Skipping OpenStreetMap import. You can run it manually later:",
                "ℹ️".blue()
            );
            println!(
                "   cargo run --bin import-osm -- --municipality-code {} --streets",
                municipality_code
            );
        }
    } else {
        println!(
            "   {} Found {} streets in OpenStreetMap data",
            "✓".green(),
            streets_count
        );
    }

    Ok(())
}
