use anyhow::Result;
use backend::db::streets::queries::{fetch_combined_street_data, search_streets_by_name};
use backend::utils::select_municipality_interactive;
use clap::{Arg, Command};
use colored::*;
use serde_json;
use shared::types::CombinedStreetData;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    let matches = Command::new("fetch-streets")
        .about("Fetch street data from multiple sources (OSM, Quebec Odonyms, Adresses Quebec)")
        .arg(
            Arg::new("municipality")
                .short('m')
                .long("municipality")
                .value_name("NAME")
                .help("Filter by municipality name")
        )
        .arg(
            Arg::new("municipality-code")
                .short('c')
                .long("municipality-code")
                .value_name("CODE")
                .help("Filter by municipality code (for Quebec Odonyms)")
        )
        .arg(
            Arg::new("search")
                .short('s')
                .long("search")
                .value_name("STREET_NAME")
                .help("Search for streets by name")
        )
        .arg(
            Arg::new("limit")
                .short('l')
                .long("limit")
                .value_name("NUMBER")
                .help("Limit the number of results")
                .default_value("100")
        )
        .arg(
            Arg::new("output")
                .short('o')
                .long("output")
                .value_name("FORMAT")
                .help("Output format: json, summary, detailed")
                .default_value("summary")
        )
        .arg(
            Arg::new("source")
                .long("source")
                .value_name("SOURCE")
                .help("Fetch from specific source: osm, quebec-official, quebec-desofficialized, adresses-quebec, all")
                .default_value("all")
        )
        .get_matches();

    let municipality_name_arg = matches.get_one::<String>("municipality");
    let municipality_code_arg = matches
        .get_one::<String>("municipality-code")
        .and_then(|s| s.parse::<i32>().ok());
    let search_term = matches.get_one::<String>("search");
    let limit = matches
        .get_one::<String>("limit")
        .and_then(|s| s.parse::<i64>().ok());
    let output_format = matches.get_one::<String>("output").unwrap();

    // Determine municipality to use - either from args or interactive selection
    let (municipality_name_owned, municipality_code) =
        if municipality_name_arg.is_some() || municipality_code_arg.is_some() {
            // Use command line arguments
            (municipality_name_arg.cloned(), municipality_code_arg)
        } else {
            // Use interactive selection
            match select_municipality_interactive().await? {
                Some(selected_municipality) => {
                    let name = selected_municipality.name.clone();
                    let code = selected_municipality
                        .code
                        .and_then(|c| c.parse::<i32>().ok());
                    (Some(name), code)
                }
                None => {
                    println!("❌ No municipality selected. Exiting.");
                    std::process::exit(0);
                }
            }
        };

    let municipality_name = municipality_name_owned.as_deref();

    println!(
        "{}",
        "🔍 Fetching street data from multiple sources..."
            .cyan()
            .bold()
    );

    if let Some(name) = municipality_name {
        println!("🏘️  Municipality: {}", name.yellow());
    }
    if let Some(code) = municipality_code {
        println!("🔢 Municipality Code: {}", code.to_string().yellow());
    }

    let result = if let Some(search) = search_term {
        println!("🔎 Searching for streets containing: {}", search.yellow());
        search_streets_by_name(search, municipality_name, municipality_code, limit).await
    } else {
        println!("📊 Fetching all street data...");
        fetch_combined_street_data(municipality_name, municipality_code, limit).await
    };

    match result {
        Ok(data) => match output_format.as_str() {
            "json" => print_json_output(&data)?,
            "detailed" => print_detailed_output(&data),
            _ => print_summary_output(&data),
        },
        Err(e) => {
            eprintln!("{} {}", "❌ Error:".red().bold(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}

fn print_summary_output(data: &CombinedStreetData) {
    println!("\n{}", "📈 SUMMARY".green().bold());
    println!("═══════════════════════════════════════");

    println!(
        "🗺️  OpenStreetMap Streets: {}",
        data.osm_streets.len().to_string().cyan()
    );
    println!(
        "🏷️  OSM Localized Tags: {}",
        data.osm_localized_tags.len().to_string().cyan()
    );
    println!(
        "🏛️  Quebec Official Odonyms: {}",
        data.quebec_official_odonyms.len().to_string().cyan()
    );
    println!(
        "📜 Quebec Desofficialized Odonyms: {}",
        data.quebec_desofficialized_odonyms.len().to_string().cyan()
    );
    println!(
        "🛣️  Adresses Quebec Routes: {}",
        data.adresses_quebec_routes.len().to_string().cyan()
    );

    if !data.osm_streets.is_empty() {
        println!("\n{}", "🗺️ OPENSTREETMAP STREETS (Sample)".blue().bold());
        println!("─────────────────────────────────────");
        for (i, street) in data.osm_streets.iter().take(5).enumerate() {
            println!(
                "{}. {} ({})",
                (i + 1).to_string().yellow(),
                street
                    .street
                    .base
                    .name
                    .as_deref()
                    .unwrap_or("Unnamed")
                    .white(),
                street
                    .street
                    .base
                    .highway
                    .as_deref()
                    .unwrap_or("unknown")
                    .dimmed()
            );
        }
        if data.osm_streets.len() > 5 {
            println!(
                "   ... and {} more",
                (data.osm_streets.len() - 5).to_string().dimmed()
            );
        }
    }

    if !data.quebec_official_odonyms.is_empty() {
        println!("\n{}", "🏛️ QUEBEC OFFICIAL ODONYMS (Sample)".blue().bold());
        println!("─────────────────────────────────────");
        for (i, odonym) in data.quebec_official_odonyms.iter().take(5).enumerate() {
            println!(
                "{}. {} ({})",
                (i + 1).to_string().yellow(),
                if odonym.name.is_empty() {
                    "Unnamed"
                } else {
                    &odonym.name
                }
                .white(),
                if odonym.municipality.is_empty() {
                    "Unknown municipality"
                } else {
                    &odonym.municipality
                }
                .dimmed()
            );
        }
        if data.quebec_official_odonyms.len() > 5 {
            println!(
                "   ... and {} more",
                (data.quebec_official_odonyms.len() - 5)
                    .to_string()
                    .dimmed()
            );
        }
    }

    if !data.adresses_quebec_routes.is_empty() {
        println!("\n{}", "🛣️ ADRESSES QUEBEC ROUTES (Sample)".blue().bold());
        println!("─────────────────────────────────────");
        for (i, route) in data.adresses_quebec_routes.iter().take(5).enumerate() {
            let street_name = format!(
                "{} {}",
                route.base.gaodogener.as_deref().unwrap_or(""),
                route.base.gaodospeci.as_deref().unwrap_or("")
            )
            .trim()
            .to_string();
            let street_name = if street_name.is_empty() {
                "Unnamed".to_string()
            } else {
                street_name
            };

            println!(
                "{}. {} ({})",
                (i + 1).to_string().yellow(),
                street_name.white(),
                route
                    .base
                    .gamunnom
                    .as_deref()
                    .unwrap_or("Unknown municipality")
                    .dimmed()
            );
        }
        if data.adresses_quebec_routes.len() > 5 {
            println!(
                "   ... and {} more",
                (data.adresses_quebec_routes.len() - 5).to_string().dimmed()
            );
        }
    }
}

fn print_detailed_output(data: &CombinedStreetData) {
    println!("\n{}", "📋 DETAILED OUTPUT".green().bold());
    println!("═══════════════════════════════════════");

    if !data.osm_streets.is_empty() {
        println!("\n{}", "🗺️ OPENSTREETMAP STREETS".blue().bold());
        for street in &data.osm_streets {
            println!("─────────────────────────────────────");
            println!("ID: {}", street.id.to_string().cyan());
            println!("OSM ID: {}", street.street.base.osm_id.yellow());
            println!(
                "Name: {}",
                street.street.base.name.as_deref().unwrap_or("N/A").white()
            );
            println!(
                "Highway: {}",
                street
                    .street
                    .base
                    .highway
                    .as_deref()
                    .unwrap_or("N/A")
                    .white()
            );
            if let Some(official_name) = &street.street.base.official_name {
                println!("Official Name: {}", official_name.green());
            }
            if let Some(alt_name) = &street.street.base.alt_name {
                println!("Alternative Name: {}", alt_name.dimmed());
            }

            // Show localized tags if available
            if let Some(tags) = data.osm_localized_tags.get(&street.id) {
                if !tags.is_empty() {
                    println!("Localized Tags:");
                    for tag in tags {
                        println!(
                            "  {} ({}): {}",
                            tag.tag.cyan(),
                            tag.language.yellow(),
                            tag.value.white()
                        );
                    }
                }
            }
        }
    }

    if !data.quebec_official_odonyms.is_empty() {
        println!("\n{}", "🏛️ QUEBEC OFFICIAL ODONYMS".blue().bold());
        for odonym in &data.quebec_official_odonyms {
            println!("─────────────────────────────────────");
            println!("ID: {}", odonym.id.to_string().cyan());
            println!(
                "Name: {}",
                if odonym.name.is_empty() {
                    "N/A"
                } else {
                    &odonym.name
                }
                .white()
            );
            println!(
                "Municipality: {}",
                if odonym.municipality.is_empty() {
                    "N/A"
                } else {
                    &odonym.municipality
                }
                .white()
            );
            println!(
                "Geographic Code: {}",
                odonym.geographic_code.to_string().yellow()
            );
            if let Some(generic) = &odonym.generic_part {
                println!("Generic Part: {}", generic.green());
            }
            if let Some(specific) = &odonym.specific_part {
                println!("Specific Part: {}", specific.green());
            }
        }
    }

    if !data.adresses_quebec_routes.is_empty() {
        println!("\n{}", "🛣️ ADRESSES QUEBEC ROUTES".blue().bold());
        for route in &data.adresses_quebec_routes {
            println!("─────────────────────────────────────");
            println!("ID: {}", route.base.ogc_fid.to_string().cyan());
            if !route.base.idrte.is_empty() {
                println!("Route ID: {}", route.base.idrte.yellow());
            }

            let street_name = format!(
                "{} {}",
                route.base.gaodogener.as_deref().unwrap_or(""),
                route.base.gaodospeci.as_deref().unwrap_or("")
            )
            .trim()
            .to_string();
            if !street_name.is_empty() {
                println!("Street Name: {}", street_name.white());
            }

            if let Some(municipality) = &route.base.gamunnom {
                println!("Municipality: {}", municipality.white());
            }
            if let Some(class) = &route.base.clsrte {
                println!("Road Class: {}", class.green());
            }
        }
    }
}

fn print_json_output(data: &CombinedStreetData) -> Result<()> {
    let json = serde_json::to_string_pretty(data)?;
    println!("{}", json);
    Ok(())
}
