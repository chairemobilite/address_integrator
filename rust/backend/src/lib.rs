pub mod cli {
    pub mod address_validation;
    pub mod address_validator;
    pub mod dgeq;
    pub mod import_common;
    pub mod import_dgeq;
    pub mod import_osm;
    pub mod import_quebec_odonyms;
    pub mod import_quebec_toponyms;
    pub mod import_rqa;
    pub mod import_stat_can_oda;
    pub mod osm;
    pub mod osm_unit_lists;
    pub mod parse_street;
    pub mod qo_renamed_streets;
    pub mod street_validation;
    pub mod street_validator;
    pub mod survey_address_matcher;
}

pub mod api;
// Use the db module with its submodules defined in mod.rs
pub mod db;
pub mod mappers;
pub mod utils;

#[cfg(test)]
pub(crate) mod test_env;

// Re-export types for convenience
pub use mappers::*;

pub fn init() {
    // Initialize configuration from .env
    shared::config::init();
}
