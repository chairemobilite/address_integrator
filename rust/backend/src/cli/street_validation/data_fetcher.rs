use anyhow::Result;
use colored::*;
use std::collections::HashMap;

use crate::cli::street_validation::discriminated_streets::spread_to_discriminated;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::pr_name_matching::match_pr_names;
use crate::db::dgeq::queries::fetch_streets_by_municipality_code as fetch_dgeq_streets;
use crate::db::openstreetmap::queries::fetch_streets_by_municipality_code as fetch_osm_streets;
use crate::db::property_registry::queries::fetch_streets_by_municipality_code as fetch_property_registry_streets;
use crate::db::quebec_odonyms::queries::fetch_streets_by_municipality_code as fetch_odonym_streets;
use crate::db::rqa::queries::fetch_streets_by_municipality_code as fetch_rqa_streets;
use crate::db::rqrr::queries::get_street_names as fetch_rqrr_streets;
use crate::db::stat_can_oda::queries::fetch_streets_by_municipality_code as fetch_stat_can_oda_streets;
use crate::utils::street_names::parse_street;

/// Fetches all street names from all available data sources for a given municipality
pub async fn fetch_all_streets_from_sources(
    municipality_code: i32,
) -> Result<(AllStreetsByDataSource, AllParsedStreetsByDataSource)> {
    println!();
    println!(
        "{}",
        format!(
            "Fetching street names for municipality {}",
            municipality_code
        )
        .bold()
        .cyan()
    );

    let mut all_streets = AllStreetsByDataSource {
        property_registry: HashMap::new(),
        quebec_odonyms: HashMap::new(),
        openstreetmap: HashMap::new(),
        stat_can_oda: HashMap::new(),
        dgeq: HashMap::new(),
        rqa: HashMap::new(),
        rqrr: HashMap::new(),
    };
    let mut all_parsed_streets_by_data_source: AllParsedStreetsByDataSource = HashMap::new();

    // Fetch Quebec Odonyms
    match fetch_odonym_streets(municipality_code).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • Quebec Odonyms: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();

                            // Skip empty or whitespace-only street names
                            if normalized.trim().is_empty() {
                                continue;
                            }

                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets.quebec_odonyms.insert(normalized, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_streets_by_data_source
                    .insert("Quebec Odonyms".to_string(), source_parsed_streets.clone());
            }
        }
        Err(e) => eprintln!("Error fetching Quebec Odonyms: {}", e),
    }

    // Fetch OpenStreetMap
    match fetch_osm_streets(municipality_code, false).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • OpenStreetMap: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();

                            // Skip empty or whitespace-only street names
                            if normalized.trim().is_empty() {
                                continue;
                            }

                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets.openstreetmap.insert(normalized, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_streets_by_data_source
                    .insert("OpenStreetMap".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching OpenStreetMap: {}", e),
    }

    // Fetch Statistics Canada ODA
    match fetch_stat_can_oda_streets(municipality_code, false).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!(
                    "   • Statistics Canada ODA: {} street names",
                    street_names.len()
                );

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();

                            // Skip empty or whitespace-only street names
                            if normalized.trim().is_empty() {
                                continue;
                            }

                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets.stat_can_oda.insert(normalized, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_streets_by_data_source
                    .insert("Statistics Canada ODA".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching Statistics Canada ODA: {}", e),
    }

    // Fetch DGEQ
    match fetch_dgeq_streets(municipality_code).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • DGEQ: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();

                            // Skip empty or whitespace-only street names
                            if normalized.trim().is_empty() {
                                continue;
                            }

                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets.dgeq.insert(normalized, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_streets_by_data_source.insert("DGEQ".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching DGEQ: {}", e),
    }

    // Fetch RQA
    match fetch_rqa_streets(municipality_code, false, None).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • RQA: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();

                            // Skip empty or whitespace-only street names
                            if normalized.trim().is_empty() {
                                continue;
                            }

                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets.rqa.insert(normalized, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_streets_by_data_source.insert("RQA".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching RQA: {}", e),
    }

    // Fetch RQRR
    match fetch_rqrr_streets(municipality_code).await {
        Ok(locations) => {
            if !locations.is_empty() {
                println!("   • RQRR: {} street names", locations.len());

                let mut source_parsed_streets = HashMap::new();
                for location in locations {
                    match parse_street(&location.name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();
                            if normalized.trim().is_empty() {
                                continue;
                            }
                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets.rqrr.insert(normalized, location);
                        }
                        Err(e) => {
                            eprintln!("Error parsing street name '{}': {}", location.name, e);
                        }
                    }
                }

                all_parsed_streets_by_data_source.insert("RQRR".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching RQRR: {}", e),
    }

    // Fetch Property Registry
    match fetch_property_registry_streets(municipality_code, false, None).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!(
                    "   • Property Registry: {} street names",
                    street_names.len()
                );

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized = parsed.normalized.clone();

                            // Skip empty or whitespace-only street names
                            if normalized.trim().is_empty() {
                                continue;
                            }

                            source_parsed_streets.insert(normalized.clone(), parsed);
                            all_streets
                                .property_registry
                                .insert(normalized, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_streets_by_data_source
                    .insert("Property Registry".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching Property Registry: {}", e),
    }

    match_pr_names(
        municipality_code,
        &mut all_streets,
        &mut all_parsed_streets_by_data_source,
    )
    .await?;
    spread_to_discriminated(&mut all_streets, &mut all_parsed_streets_by_data_source);
    println!("✅ Finished fetching street names from all sources");

    Ok((all_streets, all_parsed_streets_by_data_source))
}
