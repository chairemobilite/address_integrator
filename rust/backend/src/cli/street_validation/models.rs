use once_cell::sync::Lazy;
use std::collections::HashMap;

use crate::db::dgeq::queries::DgeqStreet;
use crate::db::openstreetmap::queries::OsmStreet;
use crate::db::property_registry::queries::PropertyRegistryStreet;
use crate::db::quebec_odonyms::queries::QuebecOdonymStreet;
use crate::db::rqa::queries::RqaStreet;
use crate::db::rqrr::queries::StreetNameLocation;
use crate::db::stat_can_oda::queries::StatCanOdaStreet;
use shared::types::parsed_street::ParsedStreet;

// Constants for menu options
pub const STREET_VARIANT_MENU_ITEMS: &[&str] = &[
    "(k)   keep as is as a separate street name",
    "(r/#) replace by another street name (# or search replacement name)",
    "(a)   add as alternate name (search main name)",
    "(d)   add as missing discriminator",
    "(i)   ignore for all municipalities",
    "(b)   ignore (street touches boundary but not in municipality)",
    "(m)   ignore only for this municipality",
    "(v)   add to the investigate/validate later list",
    "(e)   edit name",
    "(f)   proposed or under construction (recheck in the future)",
    "(x)   error - needs correction at data source level",
    "(c)   edit a custom street",
];

// Define action constants that match the menu options
pub const ACTION_KEEP: &str = "keep";
pub const ACTION_REPLACE: &str = "replace";
pub const ACTION_ADD_ALTERNATE: &str = "add_alternate";
pub const ACTION_SEARCH: &str = "search";
pub const ACTION_IGNORE_ALL: &str = "ignore_all";
pub const ACTION_IGNORE_MUNICIPALITY: &str = "ignore_municipality";
pub const ACTION_IGNORE_BOUNDARY: &str = "ignore_boundary";
pub const ACTION_VALIDATE_LATER: &str = "validate_later";
pub const ACTION_EDIT: &str = "edit";
pub const ACTION_FUTURE: &str = "future";
pub const ACTION_ERROR: &str = "error";

// Data source name mappings
pub struct DataSourceNames {
    pub lowercase: &'static str,    // struct field names
    pub normal: &'static str,       // HashMap keys
    pub abbreviation: &'static str, // display abbreviations
}

pub const DATA_SOURCES: &[DataSourceNames] = &[
    DataSourceNames {
        lowercase: "property_registry",
        normal: "Property Registry",
        abbreviation: "PR",
    },
    DataSourceNames {
        lowercase: "quebec_odonyms",
        normal: "Quebec Odonyms",
        abbreviation: "QO",
    },
    DataSourceNames {
        lowercase: "openstreetmap",
        normal: "OpenStreetMap",
        abbreviation: "OSM",
    },
    DataSourceNames {
        lowercase: "stat_can_oda",
        normal: "Statistics Canada ODA",
        abbreviation: "ODA",
    },
    DataSourceNames {
        lowercase: "dgeq",
        normal: "DGEQ",
        abbreviation: "DGEQ",
    },
    DataSourceNames {
        lowercase: "rqa",
        normal: "RQA",
        abbreviation: "RQA",
    },
    DataSourceNames {
        lowercase: "rqrr",
        normal: "RQRR",
        abbreviation: "RQRR",
    },
];

// Helper functions to convert between naming conventions
pub fn get_abbreviation_from_lowercase(lowercase: &str) -> Option<&'static str> {
    DATA_SOURCES
        .iter()
        .find(|ds| ds.lowercase == lowercase)
        .map(|ds| ds.abbreviation)
}

pub fn get_abbreviation_from_normal(normal: &str) -> Option<&'static str> {
    DATA_SOURCES
        .iter()
        .find(|ds| ds.normal == normal)
        .map(|ds| ds.abbreviation)
}

pub fn get_normal_from_lowercase(lowercase: &str) -> Option<&'static str> {
    DATA_SOURCES
        .iter()
        .find(|ds| ds.lowercase == lowercase)
        .map(|ds| ds.normal)
}

/// Sources in which a street must have the same normalized name to be added to the combined streets
/// automatically (perfect match); the other sources are only recorded when they have it
pub const REQUIRED_SOURCES: [&str; 3] = ["RQRR", "Property Registry", "OpenStreetMap"];

// Legacy constants (kept for backward compatibility)
pub const DATA_SOURCE_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("Property Registry", "PR"),
        ("Quebec Odonyms", "QO"),
        ("OpenStreetMap", "OSM"),
        ("Statistics Canada ODA", "ODA"),
        ("DGEQ", "DGEQ"),
        ("RQA", "RQA"),
        ("RQRR", "RQRR"),
    ])
});

#[derive(Default)]
pub struct AllStreetsByDataSource {
    // key is normalized street name, value is data source street object
    pub property_registry: HashMap<String, PropertyRegistryStreet>,
    pub quebec_odonyms: HashMap<String, QuebecOdonymStreet>,
    pub openstreetmap: HashMap<String, OsmStreet>,
    pub stat_can_oda: HashMap<String, StatCanOdaStreet>,
    pub dgeq: HashMap<String, DgeqStreet>,
    pub rqa: HashMap<String, RqaStreet>,
    /// RQRR odonyms of the road segment sides, with where to find them on the map
    pub rqrr: HashMap<String, StreetNameLocation>,
}

// Root key: data source name, inner key = normalized street name, value = parsed street name
pub type AllParsedStreetsByDataSource = HashMap<String, HashMap<String, ParsedStreet>>;

/// Sort street names by their specific part (e.g., "Alfred" for both "Chemin Alfred" and "Rue Alfred")
/// Falls back to full normalized name if specific parts are the same or unavailable
pub fn sort_by_specific(
    streets: &[String],
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> Vec<String> {
    let mut sorted_streets = streets.to_vec();

    sorted_streets.sort_by(|a, b| {
        // Get parsed street for first item
        let parsed_a = all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| source_data.get(a));

        // Get parsed street for second item
        let parsed_b = all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| source_data.get(b));

        match (parsed_a, parsed_b) {
            (Some(street_a), Some(street_b)) => {
                // Compare by specific part first, then by full normalized name
                match (&street_a.specific_normalized, &street_b.specific_normalized) {
                    (Some(spec_a), Some(spec_b)) => {
                        let spec_cmp = spec_a.cmp(spec_b);
                        if spec_cmp == std::cmp::Ordering::Equal {
                            // If specific parts are the same, sort by full normalized name
                            a.cmp(b)
                        } else {
                            spec_cmp
                        }
                    }
                    (Some(_), None) => std::cmp::Ordering::Less, // Streets with specific come first
                    (None, Some(_)) => std::cmp::Ordering::Greater, // Streets with specific come first
                    (None, None) => a.cmp(b), // Fall back to full name comparison
                }
            }
            _ => a.cmp(b), // Fall back to full name comparison if parsing info not available
        }
    });

    sorted_streets
}

/// Display street information in the standard format used during validation
/// This is the main display function used for both normal iteration and custom street editing
pub async fn display_street_info(
    normalized: &str,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    _municipality_code: i32,
    municipality_name: &str,
    iteration_info: Option<(usize, usize)>, // (current, total) for iteration display
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::cli::street_validation::helpers::{
        find_original_name_with_priority, get_sources_for_normalized,
    };
    use crate::cli::street_validation::utils::display::{
        display_search_links, display_street_components,
    };
    use colored::*;

    // Get the prioritized original name
    let prioritized_original_name =
        find_original_name_with_priority(normalized, all_parsed_streets_by_data_source);

    // Get the parsed street object from the prioritized source or fallback to first available
    let parsed_street = if let Some(priority_name) = &prioritized_original_name {
        // Find the source that has this prioritized name
        all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| {
                source_data
                    .get(normalized)
                    .filter(|parsed| &parsed.original == priority_name)
            })
            .or_else(|| {
                // Fallback to first available if something goes wrong
                all_parsed_streets_by_data_source
                    .values()
                    .find_map(|source_data| source_data.get(normalized))
            })
            .ok_or("Street not found in parsed data")?
    } else {
        // Fallback to first available
        all_parsed_streets_by_data_source
            .values()
            .find_map(|source_data| source_data.get(normalized))
            .ok_or("Street not found in parsed data")?
    };

    // Get sources for this street
    let sources = get_sources_for_normalized(&normalized, &all_parsed_streets_by_data_source);
    let is_in_all_sources = sources.len() >= 6; // Assuming 6 total data sources

    let sources_abbrev_for_display = sources
        .iter()
        .map(|source| get_abbreviation_from_normal(&source.as_str()).unwrap())
        .collect::<Vec<_>>()
        .join("|");

    // Get address counts for current street if available
    let mut address_count_info = Vec::new();

    // Get coordinates from RQA data if available
    let rqa_coordinates = all_streets_by_data_source
        .rqa
        .get(normalized)
        .and_then(
            |rqa_street| match (rqa_street.latitude, rqa_street.longitude) {
                (Some(lat), Some(lon)) => Some((lat, lon)),
                _ => None,
            },
        );

    // Check RQA address count
    if sources.iter().any(|s| s == "RQA") {
        if let Some(rqa_street) = all_streets_by_data_source.rqa.get(normalized) {
            if let Some(count) = rqa_street.address_count {
                address_count_info.push(format!("RQA:{}", count));
            }
        }
    }

    // TODO: Could extend coordinate support to other data sources:
    // - OpenStreetMap has geometry data that could provide coordinates
    // - Property Registry will have associated nodes with geometry

    // Check DGEQ address count
    if sources.iter().any(|s| s == "DGEQ") {
        if let Some(dgeq_street) = all_streets_by_data_source.dgeq.get(normalized) {
            if let Some(count) = dgeq_street.address_count {
                address_count_info.push(format!("DGEQ:{}", count));
            }
        }
    }

    let address_count_text = if !address_count_info.is_empty() {
        format!(" [{}]", address_count_info.join(","))
    } else {
        String::new()
    };

    // Display street header
    if let Some((current, total)) = iteration_info {
        println!(
            "\n\n\n\n=== Street {}/{}: {} ===\n  Corrected: {}\n  Normalized: {}\n  Sources: {}{}{}",
            current,
            total,
            parsed_street.original.cyan(),
            parsed_street.corrected.green(),
            normalized.magenta().italic(),
            sources_abbrev_for_display,
            address_count_text.cyan(),
            if is_in_all_sources { " (All)" } else { "" }
        );
    } else {
        println!(
            "\n\n=== Street: {} ===\n  Corrected: {}\n  Normalized: {}\n  Sources: {}{}{}",
            parsed_street.original.cyan(),
            parsed_street.corrected.green(),
            normalized.magenta().italic(),
            sources_abbrev_for_display,
            address_count_text.cyan(),
            if is_in_all_sources { " (All)" } else { "" }
        );
    }

    // Display search links// Display search links
    display_search_links(&parsed_street.original, municipality_name, rqa_coordinates);

    // Display street components
    display_street_components(&parsed_street);

    // Show alt_names if available for OpenStreetMap streets
    if let Some(osm_street) = all_streets_by_data_source.openstreetmap.get(normalized) {
        let alt_names = &osm_street.alt_names;
        if !alt_names.is_empty() {
            println!("   OSM alt names: {}", alt_names.join(" / ").yellow());
        }
    }

    println!();

    Ok(())
}

/// Display the menu with current status items underlined
/// This function shows the validation menu with current street status highlighted
pub fn display_menu_with_current_status(
    normalized: &str,
    existing_combined_group: &crate::cli::street_validation::combine_data_manager::CombinedStreetGroup,
    show_keep_current_status: bool,
) {
    use colored::*;
    use std::collections::HashSet;

    // Collect current status information
    let mut current_actions = HashSet::new();

    // Check for validation actions
    if let Some(validations) =
        existing_combined_group.get_validations_simplified_for_old_normalized(normalized)
    {
        for validation in validations {
            current_actions.insert(validation.action.as_str());
        }
    }

    // Check for ignored status
    let mut ignore_type = None;
    if existing_combined_group.is_ignored(normalized) {
        if let Some(street) = existing_combined_group.get_combined_street(normalized) {
            ignore_type = Some(match (&street.municipality_code, &street.ignored_reason) {
                (None, _) => "all", // Global ignore -> maps to "i"
                (Some(_), Some(reason)) if reason.contains("boundary") => "boundary", // -> maps to "b"
                (Some(_), _) => "municipality", // Municipality-specific ignore -> maps to "m"
            });
        }
    }

    // Check for errored status
    let is_errored = existing_combined_group.is_errored(normalized);

    // Check for missing discriminator
    let has_missing_discriminator = existing_combined_group.has_missing_discriminator(normalized);

    // Show the "don't change current status" option first if applicable
    if show_keep_current_status {
        println!("  {}", "(h)   don't change the current status".green());
    }

    // Display menu items, underlining current actions
    for (_, &item) in STREET_VARIANT_MENU_ITEMS.iter().enumerate() {
        let should_underline = match item {
            s if s.contains("(k)") && current_actions.contains("keep") => true,
            s if s.contains("(r/#)") && current_actions.contains("replace") => true,
            s if s.contains("(a)") && current_actions.contains("add_alternate") => true,
            s if s.contains("(d)") && has_missing_discriminator => true,
            s if s.contains("(i)") && ignore_type == Some("all") => true,
            s if s.contains("(b)") && ignore_type == Some("boundary") => true,
            s if s.contains("(m)") && ignore_type == Some("municipality") => true,
            s if s.contains("(v)") && current_actions.contains("validate_later") => true,
            s if s.contains("(e)") && current_actions.contains("edit") => true,
            s if s.contains("(f)") && current_actions.contains("future") => true,
            s if s.contains("(x)") && is_errored => true,
            _ => false,
        };

        if should_underline {
            println!("  {}", item.underline());
        } else {
            println!("  {}", item);
        }
    }
}
