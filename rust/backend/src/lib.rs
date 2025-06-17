pub mod cli {
    pub mod dgeq;
    pub mod import_dgeq;
    pub mod import_osm;
    pub mod import_quebec_municipalities;
    pub mod import_quebec_odonyms;
    pub mod import_stat_can_oda;
    pub mod street_name_validation;
}

pub mod db {
    pub mod adresses_quebec {
        pub mod connection;
        pub mod queries;
    }
    pub mod stat_can_oda {
        pub mod connection;
        pub mod queries;
    }
    pub mod quebec_odonyms {
        pub mod connection;
        pub mod queries;
    }
    pub mod quebec_municipalities {
        pub mod connection;
        pub mod mappers;
        pub mod queries;
    }
    pub mod dgeq {
        pub mod connection;
        pub mod queries;
    }
    pub mod openstreetmap {
        pub mod connection;
        pub mod queries;
    }
    pub mod property_registry {
        pub mod connection;
        pub mod queries;
    }
}

pub mod mappers;
pub mod utils;

// Re-export types for convenience
pub use mappers::*;

pub fn init() {
    // Initialize configuration from .env
    shared::config::init();
}
