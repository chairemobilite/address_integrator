use anyhow::Result;
use colored::*;

use crate::cli::street_validation::models::AllStreetNames;
use crate::db::adresses_quebec::queries::fetch_street_names_by_municipality_code as fetch_aq_street_names;
use crate::db::dgeq::queries::fetch_street_names_by_municipality_code as fetch_dgeq_street_names;
use crate::db::openstreetmap::queries::fetch_street_names_by_municipality_code as fetch_osm_street_names;
use crate::db::property_registry::queries::fetch_street_names_by_municipality_code as fetch_property_registry_street_names;
use crate::db::quebec_odonyms::queries::fetch_street_names_by_municipality_code as fetch_odonym_street_names;
use crate::db::stat_can_oda::queries::fetch_street_names_by_municipality_code as fetch_stat_can_oda_street_names;

/// Fetch street names from all data sources for a given municipality
pub async fn fetch_all_street_names_from_sources(municipality_code: i32) -> Result<AllStreetNames> {
    println!();
    println!(
        "{}",
        "🔍 Fetching street names from all sources...".bold().blue()
    );

    println!("   {} Fetching from Property Registry...", "📋".yellow());
    let property_registry_streets =
        match fetch_property_registry_street_names(municipality_code, false, None).await {
            Ok(streets) => {
                println!(
                    "   {} Found {} street names from Property Registry",
                    "✅".green(),
                    streets.len().to_string().cyan()
                );
                streets
            }
            Err(e) => {
                println!(
                    "   {} Error fetching from Property Registry: {}",
                    "❌".red(),
                    e.to_string().red()
                );
                Vec::new()
            }
        };

    println!("   {} Fetching from Quebec Odonyms...", "🏛️".yellow());
    let odonym_streets = match fetch_odonym_street_names(municipality_code).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from Quebec Odonyms",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from Quebec Odonyms: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!("   {} Fetching from OpenStreetMap...", "🗺️".yellow());
    let osm_streets = match fetch_osm_street_names(municipality_code, false).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from OpenStreetMap",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from OpenStreetMap: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!(
        "   {} Fetching from Statistics Canada ODA...",
        "🇨🇦".yellow()
    );
    let stat_can_oda_streets = match fetch_stat_can_oda_street_names(municipality_code, false).await
    {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from Statistics Canada ODA",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from Statistics Canada ODA: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!("   {} Fetching from DGEQ...", "🏛️".yellow());
    let dgeq_streets = match fetch_dgeq_street_names(municipality_code).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from DGEQ",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from DGEQ: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    println!("   {} Fetching from Adresses Quebec...", "🗺️".yellow());
    let aq_streets = match fetch_aq_street_names(municipality_code, false, None).await {
        Ok(streets) => {
            println!(
                "   {} Found {} street names from Adresses Quebec",
                "✅".green(),
                streets.len().to_string().cyan(),
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching from Adresses Quebec: {}",
                "❌".red(),
                e.to_string().red()
            );
            Vec::new()
        }
    };

    Ok(AllStreetNames {
        property_registry: property_registry_streets,
        quebec_odonyms: odonym_streets,
        openstreetmap: osm_streets,
        stat_can_oda: stat_can_oda_streets,
        dgeq: dgeq_streets,
        adresses_quebec: aq_streets,
    })
}
