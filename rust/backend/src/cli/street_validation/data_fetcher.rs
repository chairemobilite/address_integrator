use anyhow::Result;
use colored::*;
use std::collections::HashMap;

use crate::cli::street_validation::models::AllStreetNames;
use crate::cli::street_validation::utils::normalization::normalize_street_name;
use crate::db::adresses_quebec::queries::fetch_street_names_by_municipality_code as fetch_aq_street_names;
use crate::db::combined::combined_streets_ignored::queries::get_ignored_street_names_by_street_name_by_municipality;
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

    // Fetch ignored street names first (both global and municipality-specific)
    println!("   {} Fetching ignored street names...", "🚫".yellow());
    let ignored_streets = match get_ignored_street_names_by_street_name_by_municipality(Some(
        municipality_code,
    ))
    .await
    {
        Ok(streets) => {
            println!(
                "   {} Found {} ignored street names",
                "✅".green(),
                streets.len().to_string().cyan()
            );
            streets
        }
        Err(e) => {
            println!(
                "   {} Error fetching ignored street names: {}",
                "❌".red(),
                e.to_string().red()
            );
            HashMap::new()
        }
    };

    // Debug output for ignored streets
    println!(
        "DEBUG: Ignored streets loaded from database for municipality {}:",
        municipality_code
    );
    for (street_name, street) in &ignored_streets {
        println!(
            "  - '{}' (municipality_code: {:?})",
            street_name, street.municipality_code
        );
    }

    // Create a set of normalized ignored street names for filtering
    let ignored_street_names: std::collections::HashSet<String> = ignored_streets
        .iter()
        .map(|(street_name, _)| street_name.clone())
        .collect();

    println!("   {} Fetching from Property Registry...", "📋".yellow());
    let property_registry_streets = match fetch_property_registry_street_names(
        municipality_code,
        false,
        None,
    )
    .await
    {
        Ok(streets) => {
            // Store the original length
            let original_count = streets.len();

            // Filter out ignored streets
            let filtered_streets = streets
                .into_iter()
                .filter(|street| {
                    let normalized = normalize_street_name(&street.street_name);
                    !ignored_street_names.contains(&normalized)
                })
                .collect::<Vec<_>>();

            let filtered_count = filtered_streets.len();
            println!(
                    "   {} Found {} street names from Property Registry (after filtering out {} ignored streets)",
                    "✅".green(),
                    filtered_count.to_string().cyan(),
                    (original_count - filtered_count).to_string().yellow()
                );
            filtered_streets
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
            // Store the original length
            let original_count = streets.len();

            // Filter out ignored streets
            let filtered_streets = streets
                .into_iter()
                .filter(|street| {
                    let normalized = normalize_street_name(&street.street_name);
                    !ignored_street_names.contains(&normalized)
                })
                .collect::<Vec<_>>();

            let filtered_count = filtered_streets.len();
            println!(
                "   {} Found {} street names from Quebec Odonyms (after filtering out {} ignored streets)",
                "✅".green(),
                filtered_count.to_string().cyan(),
                (original_count - filtered_count).to_string().yellow()
            );
            filtered_streets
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
            // Store the original length
            let original_count = streets.len();

            // Filter out ignored streets
            let filtered_streets = streets
                .into_iter()
                .filter(|street| {
                    let normalized = normalize_street_name(&street.street_name);
                    !ignored_street_names.contains(&normalized)
                })
                .collect::<Vec<_>>();

            let filtered_count = filtered_streets.len();
            println!(
                "   {} Found {} street names from OpenStreetMap (after filtering out {} ignored streets)",
                "✅".green(),
                filtered_count.to_string().cyan(),
                (original_count - filtered_count).to_string().yellow()
            );
            filtered_streets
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
            // Store the original length
            let original_count = streets.len();

            // Filter out ignored streets
            let filtered_streets = streets
                .into_iter()
                .filter(|street| {
                    let normalized = normalize_street_name(&street.street_name);
                    !ignored_street_names.contains(&normalized)
                })
                .collect::<Vec<_>>();

            let filtered_count = filtered_streets.len();
            println!(
                "   {} Found {} street names from Statistics Canada ODA (after filtering out {} ignored streets)",
                "✅".green(),
                filtered_count.to_string().cyan(),
                (original_count - filtered_count).to_string().yellow()
            );
            filtered_streets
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
            // Store the original length
            let original_count = streets.len();

            // Filter out ignored streets
            let filtered_streets = streets
                .into_iter()
                .filter(|street| {
                    let normalized = normalize_street_name(&street.street_name);
                    !ignored_street_names.contains(&normalized)
                })
                .collect::<Vec<_>>();

            let filtered_count = filtered_streets.len();
            println!(
                "   {} Found {} street names from DGEQ (after filtering out {} ignored streets)",
                "✅".green(),
                filtered_count.to_string().cyan(),
                (original_count - filtered_count).to_string().yellow()
            );
            filtered_streets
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
            // Store the original length
            let original_count = streets.len();

            // Filter out ignored streets
            let filtered_streets = streets
                .into_iter()
                .filter(|street| {
                    let normalized = normalize_street_name(&street.street_name);
                    !ignored_street_names.contains(&normalized)
                })
                .collect::<Vec<_>>();

            let filtered_count = filtered_streets.len();
            println!(
                "   {} Found {} street names from Adresses Quebec (after filtering out {} ignored streets)",
                "✅".green(),
                filtered_count.to_string().cyan(),
                (original_count - filtered_count).to_string().yellow()
            );
            filtered_streets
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
