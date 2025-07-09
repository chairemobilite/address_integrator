use once_cell::sync::Lazy;
use std::collections::HashMap;

use crate::db::adresses_quebec::queries::AdressesQuebecStreet;
use crate::db::dgeq::queries::DgeqStreet;
use crate::db::openstreetmap::queries::OsmStreet;
use crate::db::property_registry::queries::PropertyRegistryStreet;
use crate::db::quebec_odonyms::queries::QuebecOdonymStreet;
use crate::db::stat_can_oda::queries::StatCanOdaStreet;
use shared::types::parsed_street::ParsedStreet;

// Constants for menu options
pub const STREET_VARIANT_MENU_ITEMS: &[&str] = &[
    "(k)   keep as is as a separate street name",
    "(r/#) replace by similar name found in other sources",
    "(a)   add as alternate name",
    "(s)   search for another street name",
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

pub struct AllStreetsByDataSource {
    // key is normalized street name, value is data source street object
    pub property_registry: HashMap<String, PropertyRegistryStreet>,
    pub quebec_odonyms: HashMap<String, QuebecOdonymStreet>,
    pub openstreetmap: HashMap<String, OsmStreet>,
    pub stat_can_oda: HashMap<String, StatCanOdaStreet>,
    pub dgeq: HashMap<String, DgeqStreet>,
    pub aq_geo_routes: HashMap<String, AdressesQuebecStreet>,
}

// Root key: data source name, inner key = normalized street name, value = parsed street name
pub type AllParsedStreetsByDataSource = HashMap<String, HashMap<String, ParsedStreet>>;
