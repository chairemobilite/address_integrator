use crate::types::OsmId;
use geo::Geometry;
use geo_types::Point;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_with::{serde_as, skip_serializing_none};

/// Represents an address record from OpenStreetMap
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenStreetMapAddressRecord {
    pub osm_id: OsmId,
    pub geog: Option<Geometry<f64>>,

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
}

/// Custom deserializer for Point from GeoJSON
fn deserialize_optional_point<'de, D>(deserializer: D) -> Result<Option<Point<f64>>, D::Error>
where
    D: Deserializer<'de>,
{
    use geo_types::Geometry;
    use serde::de::Error as DeError;

    let geom: Option<Geometry<f64>> = geojson::de::deserialize_optional_geometry(deserializer)?;

    match geom {
        Some(Geometry::Point(point)) => Ok(Some(point)),
        Some(_) => Err(D::Error::custom(
            "Expected Point geometry, got other geometry type",
        )),
        None => Ok(None),
    }
}

/// Custom serializer for Point to GeoJSON
fn serialize_optional_point<S>(point: &Option<Point<f64>>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    use geo_types::Geometry;

    match point {
        Some(point) => {
            let geometry = Geometry::Point(point.clone());
            geojson::ser::serialize_geometry(&geometry, serializer)
        }
        None => serializer.serialize_none(),
    }
}

/// Database representation of an OpenStreetMap address record
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapAddressRecord {
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,

    // Municipality code
    pub municipality_code: Option<String>,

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

/// Database record with geography field as Point
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapAddressRecordGeogAsPoint {
    #[serde(flatten)]
    pub base: DbOpenStreetMapAddressRecord,
    pub geog: Option<Geometry<f64>>,
}

/// Database record with geography field as text
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapAddressRecordGeogAsText {
    #[serde(flatten)]
    pub base: DbOpenStreetMapAddressRecord,
    pub geog: Option<String>,
}

impl DbOpenStreetMapAddressRecordGeogAsPoint {
    pub fn new(base: DbOpenStreetMapAddressRecord, geog: Option<Point<f64>>) -> Self {
        let geometry = geog.map(Geometry::Point);
        Self {
            base,
            geog: geometry,
        }
    }

    pub fn point(&self) -> Option<&Point<f64>> {
        if let Some(Geometry::Point(point)) = &self.geog {
            Some(point)
        } else {
            None
        }
    }
}

impl DbOpenStreetMapAddressRecordGeogAsText {
    pub fn new(base: DbOpenStreetMapAddressRecord, geog: Option<String>) -> Self {
        Self { base, geog }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{OsmElementType, OsmId};
    use geo::point;

    #[test]
    fn test_openstreetmap_address_record() {
        let sample_point = point!(x: -73.5456, y: 45.5088);
        let geometry = Geometry::Point(sample_point);

        let record = OpenStreetMapAddressRecord {
            osm_id: OsmId::new(OsmElementType::Node, 12345),
            geog: Some(geometry),
            entrance: Some("yes".to_string()),
            routing_entrance: Some("main".to_string()),
            housenumber: Some("123".to_string()),
            unit: Some("4B".to_string()),
            street: Some("Rue Sainte-Catherine".to_string()),
            city: Some("Montreal".to_string()),
            borough: Some("Ville-Marie".to_string()),
            province: Some("Quebec".to_string()),
            country: Some("CA".to_string()),
            postcode: Some("H2X 1Y2".to_string()),
            state: Some("Quebec".to_string()),
            suburb: Some("Downtown".to_string()),
            district: Some("Ville-Marie".to_string()),
            full: Some("123 Rue Sainte-Catherine, Unit 4B, Montreal, QC H2X 1Y2".to_string()),
            floor: Some("4".to_string()),
            door: Some("B".to_string()),
            block: Some("A".to_string()),
            place: Some("Place Ville Marie".to_string()),
            hamlet: None,
            neighbourhood: Some("Golden Square Mile".to_string()),
            quarter: Some("Downtown".to_string()),
            subdistrict: Some("Downtown".to_string()),
            plot: Some("Block A".to_string()),
            block_number: Some("123".to_string()),
            flats: Some("1-10".to_string()),
        };

        assert_eq!(record.osm_id.to_string(), "node/12345");
        assert_eq!(record.housenumber, Some("123".to_string()));
        assert_eq!(record.unit, Some("4B".to_string()));
        assert_eq!(record.street, Some("Rue Sainte-Catherine".to_string()));

        if let Some(Geometry::Point(point)) = &record.geog {
            assert_eq!(point.x(), sample_point.x());
            assert_eq!(point.y(), sample_point.y());
        } else {
            panic!("Expected a Point geometry");
        }
    }
}
