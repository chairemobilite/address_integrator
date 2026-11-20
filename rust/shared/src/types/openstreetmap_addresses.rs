use super::geojson_point::{deserialize_optional_point, serialize_optional_point};
use geo_types::Point;
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};

/// Database representation of an OpenStreetMap address record
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapAddressRecord {
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,

    // Municipality code
    pub municipality_code: Option<i32>,

    // Entrance tags
    #[serde(rename = "entrance")]
    pub entrance: Option<String>,
    #[serde(rename = "routing:entrance")]
    pub routing_entrance: Option<String>,

    // Standard address tags for Canada/Quebec
    #[serde(rename = "addr:housenumber")]
    pub housenumber: Option<String>,
    #[serde(rename = "addr:unit")]
    pub unit: Option<String>,
    #[serde(rename = "addr:flats")]
    pub flats: Option<String>,
    #[serde(rename = "addr:street")]
    pub street: Option<String>,
    #[serde(rename = "addr:city")]
    pub city: Option<String>,
    #[serde(rename = "addr:borough")]
    pub borough: Option<String>,
    #[serde(rename = "addr:province")]
    pub province: Option<String>,
    #[serde(rename = "addr:country")]
    pub country: Option<String>,
    #[serde(rename = "addr:postcode")]
    pub postcode: Option<String>,

    // Additional address tags
    #[serde(rename = "addr:state")]
    pub state: Option<String>,
    #[serde(rename = "addr:suburb")]
    pub suburb: Option<String>,
    #[serde(rename = "addr:district")]
    pub district: Option<String>,
    #[serde(rename = "addr:full")]
    pub full: Option<String>,
    #[serde(rename = "addr:floor")]
    pub floor: Option<String>,
    #[serde(rename = "addr:door")]
    pub door: Option<String>,
    #[serde(rename = "addr:block")]
    pub block: Option<String>,
    #[serde(rename = "addr:place")]
    pub place: Option<String>,
    #[serde(rename = "addr:hamlet")]
    pub hamlet: Option<String>,
    #[serde(rename = "addr:neighbourhood")]
    pub neighbourhood: Option<String>,
    #[serde(rename = "addr:quarter")]
    pub quarter: Option<String>,
    #[serde(rename = "addr:subdistrict")]
    pub subdistrict: Option<String>,
    #[serde(rename = "addr:plot")]
    pub plot: Option<String>,
    #[serde(rename = "addr:block_number")]
    pub block_number: Option<String>,

    // Add the geog field with proper serialization/deserialization
    #[serde(
        deserialize_with = "deserialize_optional_point",
        serialize_with = "serialize_optional_point",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<Point<f64>>,
}
