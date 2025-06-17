//! Rust type definitions for Adresses Quebec addresses data

use geo_types::Point;
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};

/// Database representation of an address record from Adresses Quebec
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbAdressesQuebecAddressRecord {
    #[serde(rename = "ogc_fid")]
    pub id: i32,
    #[serde(rename = "idadr")]
    pub address_id: Option<String>,
    #[serde(rename = "version")]
    pub version: Option<String>,
    #[serde(rename = "statut")]
    pub status: Option<String>,
    #[serde(rename = "datemodif")]
    pub modification_date: Option<String>,
    #[serde(rename = "nocivq")]
    pub civic_number: Option<i32>,
    #[serde(rename = "nocivqsuf")]
    pub civic_number_suffix: Option<String>,
    #[serde(rename = "seqodo")]
    pub odonym_sequence: Option<i32>,
    #[serde(rename = "codemun")]
    pub municipality_code: Option<String>,
    #[serde(rename = "codearr")]
    pub borough_code: Option<String>,
    #[serde(rename = "categorie")]
    pub category: Option<String>,
    #[serde(rename = "nolot")]
    pub lot_number: Option<String>,
    #[serde(rename = "nosqnocivq")]
    pub civic_number_sequence: Option<i32>,
    #[serde(rename = "caractadr")]
    pub address_characteristic: Option<String>,
    #[serde(rename = "nbunite")]
    pub unit_count: Option<i32>,
    #[serde(rename = "idrte")]
    pub route_id: Option<String>,
    #[serde(rename = "coterte")]
    pub route_side: Option<String>,
    #[serde(rename = "qualif")]
    pub quality: Option<String>,
    #[serde(rename = "etat")]
    pub state: Option<String>,
    pub geog: Option<Point<f64>>,
}

impl DbAdressesQuebecAddressRecord {
    /// Get the WKT representation of the geometry
    pub fn wkt(&self) -> Option<String> {
        self.geog
            .as_ref()
            .map(|point| format!("POINT({} {})", point.x(), point.y()))
    }

    /// Parse a WKT string into a Point
    pub fn parse_wkt(wkt: &str) -> Option<Point<f64>> {
        if wkt.starts_with("POINT(") && wkt.ends_with(")") {
            let coords_str = &wkt[6..wkt.len() - 1];
            let coords: Vec<&str> = coords_str.split_whitespace().collect();
            if coords.len() == 2 {
                if let (Ok(x), Ok(y)) = (coords[0].parse::<f64>(), coords[1].parse::<f64>()) {
                    return Some(Point::new(x, y));
                }
            }
        }
        None
    }

    /// Create a new record with the given geometry
    pub fn with_geog(mut self, geog: Option<Point<f64>>) -> Self {
        self.geog = geog;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_types::point;

    #[test]
    fn test_db_adresses_quebec_address_record() {
        let sample_point = point!(x: -73.5456, y: 45.5088);

        let db_record = DbAdressesQuebecAddressRecord {
            id: 123,
            address_id: Some("AQ123456".to_string()),
            version: Some("2024.1".to_string()),
            status: Some("ACT".to_string()),
            modification_date: Some("2024-01-15".to_string()),
            civic_number: Some(1234),
            civic_number_suffix: Some("A".to_string()),
            odonym_sequence: Some(5678),
            municipality_code: Some("12345".to_string()),
            borough_code: Some("12345".to_string()),
            category: Some("RES".to_string()),
            lot_number: Some("1234567".to_string()),
            civic_number_sequence: Some(1),
            address_characteristic: Some("PRINCIPAL".to_string()),
            unit_count: Some(2),
            route_id: Some("RTQ2500000123".to_string()),
            route_side: Some("G".to_string()),
            quality: Some("1".to_string()),
            state: Some("ACTIF".to_string()),
            geog: Some(sample_point),
        };

        assert_eq!(db_record.id, 123);
        assert_eq!(db_record.address_id, Some("AQ123456".to_string()));
        assert!(db_record.geog.is_some());
        let point = db_record.geog.as_ref().unwrap();
        assert_eq!(point.x(), -73.5456);
        assert_eq!(point.y(), 45.5088);

        // Test WKT conversion
        let wkt = db_record.wkt();
        assert_eq!(wkt, Some("POINT(-73.5456 45.5088)".to_string()));
    }

    #[test]
    fn test_wkt_parsing() {
        // Test valid WKT
        let wkt_str = "POINT(-73.5456 45.5088)";
        let point = DbAdressesQuebecAddressRecord::parse_wkt(wkt_str);

        assert!(point.is_some());
        let point = point.unwrap();
        assert_eq!(point.x(), -73.5456);
        assert_eq!(point.y(), 45.5088);

        // Test invalid WKT
        let invalid_wkt = "INVALID(-73.5456 45.5088)";
        let invalid_point = DbAdressesQuebecAddressRecord::parse_wkt(invalid_wkt);
        assert!(invalid_point.is_none());
    }

    #[test]
    fn test_with_geog() {
        // Create a base record
        let base_record = DbAdressesQuebecAddressRecord {
            id: 123,
            address_id: Some("AQ123456".to_string()),
            version: Some("2024.1".to_string()),
            status: Some("ACT".to_string()),
            modification_date: Some("2024-01-15".to_string()),
            civic_number: Some(1234),
            civic_number_suffix: Some("A".to_string()),
            odonym_sequence: Some(5678),
            municipality_code: Some("12345".to_string()),
            borough_code: Some("12345".to_string()),
            category: Some("RES".to_string()),
            lot_number: Some("1234567".to_string()),
            civic_number_sequence: Some(1),
            address_characteristic: Some("PRINCIPAL".to_string()),
            unit_count: Some(2),
            route_id: Some("RTQ2500000123".to_string()),
            route_side: Some("G".to_string()),
            quality: Some("1".to_string()),
            state: Some("ACTIF".to_string()),
            geog: None,
        };

        // Test adding geometry from WKT
        let wkt_str = "POINT(-73.5456 45.5088)";
        let point = DbAdressesQuebecAddressRecord::parse_wkt(wkt_str);
        let record_with_geog = base_record.with_geog(point);

        assert_eq!(record_with_geog.id, 123);
        assert_eq!(record_with_geog.address_id, Some("AQ123456".to_string()));
        assert!(record_with_geog.geog.is_some());
        let point = record_with_geog.geog.as_ref().unwrap();
        assert_eq!(point.x(), -73.5456);
        assert_eq!(point.y(), 45.5088);

        // Test WKT output
        let wkt = record_with_geog.wkt();
        assert_eq!(wkt, Some("POINT(-73.5456 45.5088)".to_string()));
    }
}
