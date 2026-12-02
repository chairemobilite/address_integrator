use anyhow::Result;
use colored::*;
use std::collections::HashMap;

use crate::cli::street_validation::discriminated_streets::spread_to_discriminated;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::pr_name_matching::match_pr_names;
use crate::db::dgeq::queries::fetch_streets_by_municipality_code as fetch_dgeq_streets;
use crate::db::openstreetmap::queries::{
    fetch_streets_by_municipality_code as fetch_osm_streets, OsmStreet,
};
use crate::db::property_registry::queries::fetch_streets_by_municipality_code as fetch_property_registry_streets;
use crate::db::quebec_odonyms::queries::fetch_streets_by_municipality_code as fetch_odonym_streets;
use crate::db::rqa::queries::fetch_streets_by_municipality_code as fetch_rqa_streets;
use crate::db::rqrr::queries::{get_place_names_in_osm, get_street_names as fetch_rqrr_streets};
use crate::db::stat_can_oda::queries::fetch_streets_by_municipality_code as fetch_stat_can_oda_streets;
use crate::utils::street_names::parse_street;

/// OSM street names of the municipality, with the names of its RQRR places having an OSM place at their
/// segment (see `get_place_names_in_osm`) and no OSM street of this name, whose alternate names are kept
async fn fetch_osm_streets_and_places(municipality_code: i32) -> anyhow::Result<Vec<OsmStreet>> {
    let mut streets = fetch_osm_streets(municipality_code, false).await?;
    let places: Vec<String> = get_place_names_in_osm(municipality_code)
        .await?
        .into_iter()
        .filter(|name| !streets.iter().any(|street| street.street_name == *name))
        .collect();
    streets.extend(places.into_iter().map(|street_name| OsmStreet {
        municipality_code,
        street_name,
        alt_names: Vec::new(),
        osm_ids: None,
    }));
    Ok(streets)
}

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

    let mut all_streets = AllStreetsByDataSource::default();
    let mut all_parsed_streets_by_data_source: AllParsedStreetsByDataSource = HashMap::new();
    let all_parsed = &mut all_parsed_streets_by_data_source;

    add_source_streets(
        "Quebec Odonyms",
        fetch_odonym_streets(municipality_code).await,
        |street| &street.street_name,
        municipality_code,
        &mut all_streets.quebec_odonyms,
        all_parsed,
    );
    add_source_streets(
        "OpenStreetMap",
        fetch_osm_streets_and_places(municipality_code).await,
        |street| &street.street_name,
        municipality_code,
        &mut all_streets.openstreetmap,
        all_parsed,
    );
    add_source_streets(
        "Statistics Canada ODA",
        fetch_stat_can_oda_streets(municipality_code, false).await,
        |street| &street.street_name,
        municipality_code,
        &mut all_streets.stat_can_oda,
        all_parsed,
    );
    add_source_streets(
        "DGEQ",
        fetch_dgeq_streets(municipality_code).await,
        |street| &street.street_name,
        municipality_code,
        &mut all_streets.dgeq,
        all_parsed,
    );
    add_source_streets(
        "RQA",
        fetch_rqa_streets(municipality_code, false, None).await,
        |street| &street.street_name,
        municipality_code,
        &mut all_streets.rqa,
        all_parsed,
    );
    add_source_streets(
        "RQRR",
        fetch_rqrr_streets(municipality_code).await,
        |location| &location.name,
        municipality_code,
        &mut all_streets.rqrr,
        all_parsed,
    );
    add_source_streets(
        "Property Registry",
        fetch_property_registry_streets(municipality_code, false, None).await,
        |street| &street.street_name,
        municipality_code,
        &mut all_streets.property_registry,
        all_parsed,
    );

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

/// Parse the streets fetched from a source into `streets` and, when the source has streets, into
/// `all_parsed_streets_by_data_source` under `source_name`, both keyed by normalized name. Fetch and
/// parse errors are printed, the streets with an empty normalized name are skipped.
///
/// * `source_name` - Name of the source, key of `all_parsed_streets_by_data_source`
/// * `fetched` - Streets of the source, or the fetch error
/// * `name` - Street name of a street of the source
/// * `municipality_code` - Municipality of the streets, for the parsing
/// * `streets` - Streets of the source by normalized name
/// * `all_parsed_streets_by_data_source` - Parsed streets by source, then by normalized name
fn add_source_streets<T, E: std::fmt::Display>(
    source_name: &str,
    fetched: Result<Vec<T>, E>,
    name: fn(&T) -> &String,
    municipality_code: i32,
    streets: &mut HashMap<String, T>,
    all_parsed_streets_by_data_source: &mut AllParsedStreetsByDataSource,
) {
    let source_streets = match fetched {
        Ok(source_streets) => source_streets,
        Err(e) => {
            eprintln!("Error fetching {}: {}", source_name, e);
            return;
        }
    };
    if source_streets.is_empty() {
        return;
    }
    println!(
        "   • {}: {} street names",
        source_name,
        source_streets.len()
    );

    let mut source_parsed_streets = HashMap::new();
    for street in source_streets {
        match parse_street(name(&street), municipality_code) {
            // Skip empty or whitespace-only street names
            Ok(parsed) if parsed.normalized.trim().is_empty() => {}
            Ok(parsed) => {
                streets.insert(parsed.normalized.clone(), street);
                source_parsed_streets.insert(parsed.normalized.clone(), parsed);
            }
            Err(e) => eprintln!("Error parsing street name '{}': {}", name(&street), e),
        }
    }
    all_parsed_streets_by_data_source.insert(source_name.to_string(), source_parsed_streets);
}
