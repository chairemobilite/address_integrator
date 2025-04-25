pub mod cli {
    pub mod import_quebec_odonyms;
    pub mod import_stat_can_oda;
}

pub mod db {
    pub mod stat_can_oda {
        pub mod connection;
    }
    pub mod quebec_odonyms {
        pub mod connection;
    }
}

pub mod mappers;

// Re-export types for convenience
pub use mappers::*;

// Add the new utils module
pub mod utils;
