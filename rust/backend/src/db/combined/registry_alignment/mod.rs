//! Alignment of the points of the property registry units on the doors, from the map of an editor: what it shows, by
//! tile, the units to align, the warnings to check and the addresses to process of a sector, the points to save, and the
//! decisions on the addresses

pub mod addresses;
mod civics;
pub mod decisions;
pub mod details;
mod ignored;
pub mod new_units;
pub mod points;
mod postponed_in_osm;
pub mod sector;
pub mod tile;
pub mod to_process;
pub mod warnings;
