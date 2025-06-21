pub mod cli {
    pub mod dgeq;
    pub mod import_dgeq;
    pub mod import_osm;
    pub mod import_quebec_municipalities;
    pub mod import_quebec_odonyms;
    pub mod import_stat_can_oda;
    pub mod parse_street_name;
    pub mod street_name_validation;
    pub mod street_validation;
}

// Use the db module with its submodules defined in mod.rs
pub mod db;
pub mod mappers;
pub mod utils;

// Re-export types for convenience
pub use mappers::*;

pub fn init() {
    // Initialize configuration from .env
    shared::config::init();
}
