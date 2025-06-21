use anyhow::Result;
use colored::*;
use std::collections::HashMap;

use crate::cli::street_validation::models::{
    AllParsedStreetNamesByDataSource, AllStreetNamesByDataSource,
};
use crate::db::adresses_quebec::queries::fetch_street_names_by_municipality_code as fetch_aq_street_names;
use crate::db::dgeq::queries::fetch_street_names_by_municipality_code as fetch_dgeq_street_names;
use crate::db::openstreetmap::queries::fetch_street_names_by_municipality_code as fetch_osm_street_names;
use crate::db::property_registry::queries::fetch_street_names_by_municipality_code as fetch_property_registry_street_names;
use crate::db::quebec_odonyms::queries::fetch_street_names_by_municipality_code as fetch_odonym_street_names;
use crate::db::stat_can_oda::queries::fetch_street_names_by_municipality_code as fetch_stat_can_oda_street_names;
use crate::utils::street_names::parse_street_name;

/// Fetches all street names from all available data sources for a given municipality
pub async fn fetch_all_street_names_from_sources(
    municipality_code: i32,
) -> Result<(AllStreetNamesByDataSource, AllParsedStreetNamesByDataSource)> {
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

    let mut all_street_names = AllStreetNamesByDataSource {
        property_registry: HashMap::new(),
        quebec_odonyms: HashMap::new(),
        openstreetmap: HashMap::new(),
        stat_can_oda: HashMap::new(),
        dgeq: HashMap::new(),
        aq_geo_routes: HashMap::new(),
    };
    let mut all_parsed_street_names_by_data_source: AllParsedStreetNamesByDataSource =
        HashMap::new();

    // Fetch Quebec Odonyms
    match fetch_odonym_street_names(municipality_code).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • Quebec Odonyms: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street_name(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized_name = parsed.normalized.clone();
                            source_parsed_streets.insert(normalized_name.clone(), parsed);
                            all_street_names
                                .quebec_odonyms
                                .insert(normalized_name, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_street_names_by_data_source
                    .insert("Quebec Odonyms".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching Quebec Odonyms: {}", e),
    }

    // Fetch OpenStreetMap
    match fetch_osm_street_names(municipality_code, false).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • OpenStreetMap: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street_name(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized_name = parsed.normalized.clone();
                            source_parsed_streets.insert(normalized_name.clone(), parsed);
                            all_street_names
                                .openstreetmap
                                .insert(normalized_name, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_street_names_by_data_source
                    .insert("OpenStreetMap".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching OpenStreetMap: {}", e),
    }

    // Fetch Statistics Canada ODA
    match fetch_stat_can_oda_street_names(municipality_code, false).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!(
                    "   • Statistics Canada ODA: {} street names",
                    street_names.len()
                );

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street_name(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized_name = parsed.normalized.clone();
                            source_parsed_streets.insert(normalized_name.clone(), parsed);
                            all_street_names
                                .stat_can_oda
                                .insert(normalized_name, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_street_names_by_data_source
                    .insert("Statistics Canada ODA".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching Statistics Canada ODA: {}", e),
    }

    // Fetch DGEQ
    match fetch_dgeq_street_names(municipality_code).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!("   • DGEQ: {} street names", street_names.len());

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street_name(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized_name = parsed.normalized.clone();
                            source_parsed_streets.insert(normalized_name.clone(), parsed);
                            all_street_names.dgeq.insert(normalized_name, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_street_names_by_data_source
                    .insert("DGEQ".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching DGEQ: {}", e),
    }

    // Fetch Adresses Quebec Geo Routes
    match fetch_aq_street_names(municipality_code, false, None).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!(
                    "   • Adresses Quebec Geo Routes: {} street names",
                    street_names.len()
                );

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street_name(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized_name = parsed.normalized.clone();
                            source_parsed_streets.insert(normalized_name.clone(), parsed);
                            all_street_names
                                .aq_geo_routes
                                .insert(normalized_name, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_street_names_by_data_source
                    .insert("AQ Geo Routes".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching Adresses Quebec Geo Routes: {}", e),
    }

    // Fetch Property Registry
    match fetch_property_registry_street_names(municipality_code, false, None).await {
        Ok(street_names) => {
            if !street_names.is_empty() {
                println!(
                    "   • Property Registry: {} street names",
                    street_names.len()
                );

                let mut source_parsed_streets = HashMap::new();
                for street_name in street_names {
                    match parse_street_name(&street_name.street_name, municipality_code) {
                        Ok(parsed) => {
                            let normalized_name = parsed.normalized.clone();
                            source_parsed_streets.insert(normalized_name.clone(), parsed);
                            all_street_names
                                .property_registry
                                .insert(normalized_name, street_name);
                        }
                        Err(e) => {
                            eprintln!(
                                "Error parsing street name '{}': {}",
                                street_name.street_name, e
                            );
                        }
                    }
                }

                all_parsed_street_names_by_data_source
                    .insert("Property Registry".to_string(), source_parsed_streets);
            }
        }
        Err(e) => eprintln!("Error fetching Property Registry: {}", e),
    }

    println!("✅ Finished fetching street names from all sources");

    Ok((all_street_names, all_parsed_street_names_by_data_source))
}
