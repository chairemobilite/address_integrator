use crate::db::adresses_quebec::queries::AdressesQuebecStreetName;
use crate::db::dgeq::queries::DgeqStreetName;
use crate::db::openstreetmap::queries::OsmStreetName;
use crate::db::property_registry::queries::PropertyRegistryStreetName;
use crate::db::quebec_odonyms::queries::QuebecOdonymStreetName;
use crate::db::stat_can_oda::queries::StatCanOdaStreetName;

// Constants for menu options
pub const STREET_VARIANT_MENU_ITEMS: &[&str] = &[
    "keep as is as a separate street name (k)",
    "replace by similar name found in other sources (r)",
    "add as alternate name (a)",
    "ignore for all municipalities (i)",
    "ignore only for this municipality (m)",
    "add to the investigate/validate later list (v)",
    "edit name (e)",
];

// Define action constants that match the menu options
pub const ACTION_KEEP: &str = "keep";
pub const ACTION_REPLACE: &str = "replace";
pub const ACTION_ADD_ALTERNATE: &str = "add_alternate";
pub const ACTION_IGNORE_ALL: &str = "ignore_all";
pub const ACTION_IGNORE_MUNICIPALITY: &str = "ignore_municipality";
pub const ACTION_VALIDATE_LATER: &str = "validate_later";
pub const ACTION_EDIT: &str = "edit";

pub struct AllStreetNames {
    pub property_registry: Vec<PropertyRegistryStreetName>,
    pub quebec_odonyms: Vec<QuebecOdonymStreetName>,
    pub openstreetmap: Vec<OsmStreetName>,
    pub stat_can_oda: Vec<StatCanOdaStreetName>,
    pub dgeq: Vec<DgeqStreetName>,
    pub adresses_quebec: Vec<AdressesQuebecStreetName>,
}
