// Re-export database types from their respective modules
pub use crate::types::adresses_quebec_routes::DbAdressesQuebecRouteRecordGeogAsTextDb;
pub use crate::types::openstreetmap_streets::{
    OsmLocalizedTagDb, OsmStreetWithIdAndTagsDb, OsmStreetWithIdDb,
};
pub use crate::types::quebec_odonyms::{DbDesofficializedOdonymRecordDb, DbOfficialOdonymRecordDb};
