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

/// Sources in which a street must have the same normalized name to be added to the combined streets
/// automatically (perfect match); the other sources are only recorded when they have it
pub const REQUIRED_SOURCES: [&str; 3] = ["RQRR", PROPERTY_REGISTRY_SOURCE, "OpenStreetMap"];
/// Name of the property registry source, not required for a place (see `in_required_sources`)
pub const PROPERTY_REGISTRY_SOURCE: &str = "Property Registry";

// Legacy constants (kept for backward compatibility)
pub static DATA_SOURCE_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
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
