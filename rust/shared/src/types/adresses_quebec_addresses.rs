//! Rust type definitions for Adresses Quebec addresses data

use geo::Geometry;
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
}

/// Database record with geography field as Point
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbAdressesQuebecAddressRecordGeogAsPoint {
    #[serde(flatten)]
    pub base: DbAdressesQuebecAddressRecord,
    pub geog: Option<Geometry<f64>>,
}

/// Database record with geography field as text
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbAdressesQuebecAddressRecordGeogAsText {
    #[serde(flatten)]
    pub base: DbAdressesQuebecAddressRecord,
    pub geog: Option<String>,
}

impl DbAdressesQuebecAddressRecordGeogAsPoint {
    pub fn new(base: DbAdressesQuebecAddressRecord, geog: Option<Point<f64>>) -> Self {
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

impl DbAdressesQuebecAddressRecordGeogAsText {
    pub fn new(base: DbAdressesQuebecAddressRecord, geog: Option<String>) -> Self {
        Self { base, geog }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::point;

    #[test]
    fn test_db_adresses_quebec_address_record_geog_as_point() {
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
        };

        let db_record_with_geog =
            DbAdressesQuebecAddressRecordGeogAsPoint::new(db_record, Some(sample_point));

        assert_eq!(db_record_with_geog.base.id, 123);
        assert_eq!(
            db_record_with_geog.base.address_id,
            Some("AQ123456".to_string())
        );
        let point = db_record_with_geog.point();
        assert!(point.is_some());
        assert_eq!(point.unwrap().x(), -73.5456);
        assert_eq!(point.unwrap().y(), 45.5088);
    }

    #[test]
    fn test_db_adresses_quebec_address_record_geog_as_text() {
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
        };

        let geog_text = "POINT(-73.5456 45.5088)";
        let db_record_with_geog =
            DbAdressesQuebecAddressRecordGeogAsText::new(db_record, Some(geog_text.to_string()));

        assert_eq!(db_record_with_geog.base.id, 123);
        assert_eq!(
            db_record_with_geog.base.address_id,
            Some("AQ123456".to_string())
        );
        assert_eq!(
            db_record_with_geog.geog,
            Some("POINT(-73.5456 45.5088)".to_string())
        );
    }
}
