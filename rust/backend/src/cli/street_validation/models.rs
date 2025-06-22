use once_cell::sync::Lazy;
use std::collections::HashMap;

use crate::db::adresses_quebec::queries::AdressesQuebecStreetName;
use crate::db::dgeq::queries::DgeqStreetName;
use crate::db::openstreetmap::queries::OsmStreetName;
use crate::db::property_registry::queries::PropertyRegistryStreetName;
use crate::db::quebec_odonyms::queries::QuebecOdonymStreetName;
use crate::db::stat_can_oda::queries::StatCanOdaStreetName;
use shared::types::combined_streets::ParsedStreetName;

// Constants for menu options
pub const STREET_VARIANT_MENU_ITEMS: &[&str] = &[
    "(k)   keep as is as a separate street name",
    "(r/#) replace by similar name found in other sources",
    "(a)   add as alternate name",
    "(i)   ignore for all municipalities",
    "(m)   ignore only for this municipality",
    "(v)   add to the investigate/validate later list",
    "(e)   edit name",
];

// Define action constants that match the menu options
pub const ACTION_KEEP: &str = "keep";
pub const ACTION_REPLACE: &str = "replace";
pub const ACTION_ADD_ALTERNATE: &str = "add_alternate";
pub const ACTION_IGNORE_ALL: &str = "ignore_all";
pub const ACTION_IGNORE_MUNICIPALITY: &str = "ignore_municipality";
pub const ACTION_VALIDATE_LATER: &str = "validate_later";
pub const ACTION_EDIT: &str = "edit";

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
        lowercase: "aq_geo_routes",
        normal: "AQ Geo Routes",
        abbreviation: "AQ",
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

// Legacy constants (kept for backward compatibility)
pub const DATA_SOURCE_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("Property Registry", "PR"),
        ("Quebec Odonyms", "QO"),
        ("OpenStreetMap", "OSM"),
        ("Statistics Canada ODA", "ODA"),
        ("DGEQ", "DGEQ"),
        ("AQ Geo Routes", "AQ"),
    ])
});

pub struct AllStreetNamesByDataSource {
    // key is normalized street name, value is data source street object
    pub property_registry: HashMap<String, PropertyRegistryStreetName>,
    pub quebec_odonyms: HashMap<String, QuebecOdonymStreetName>,
    pub openstreetmap: HashMap<String, OsmStreetName>,
    pub stat_can_oda: HashMap<String, StatCanOdaStreetName>,
    pub dgeq: HashMap<String, DgeqStreetName>,
    pub aq_geo_routes: HashMap<String, AdressesQuebecStreetName>,
}

// Root key: data source name, inner key = normalized street name, value = parsed street name
pub type AllParsedStreetNamesByDataSource = HashMap<String, HashMap<String, ParsedStreetName>>;
