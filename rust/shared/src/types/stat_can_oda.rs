//! Rust type definitions for Statistics Canada Open Database of Addresses data

use geo::Geometry;
use geo_types::Point;
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};

/// Represents a record from Statistics Canada Open Database of Addresses
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatCanOdaRecord {
    pub id: Option<i32>,
    pub original_id: String,

    // Data source tracking
    pub group_id: Option<i32>,
    pub source_id: Option<i32>,
    pub provider_id: Option<i32>,
    pub provider: Option<String>,
    pub csd_id: Option<i32>,
    pub csd_name: Option<String>,

    // Address components
    pub unit_number_with_suffix: Option<String>,
    pub civic_number_with_suffix: Option<String>,
    pub full_street_name: Option<String>,
    pub street_name: Option<String>,
    pub street_type: Option<String>,
    pub street_direction: Option<String>,
    pub full_address: Option<String>,
    pub city: Option<String>,
    pub city_imputed: Option<String>,
    pub street_name_imputed: Option<String>,
    pub street_type_imputed: Option<String>,
    pub street_direction_imputed: Option<String>,
    pub postal_code: Option<String>,

    // Geographic data
    pub geog: Option<Geometry<f64>>,

    // Timestamps
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Database representation of a record from Statistics Canada Open Database of Addresses
#[skip_serializing_none]
#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbStatCanOdaRecord {
    pub id: Option<i32>,
    pub original_id: String,

    // Data source tracking
    pub group_id: Option<i32>,
    pub source_id: Option<i32>,
    pub provider_id: Option<i32>,
    pub provider: Option<String>,
    pub csd_id: Option<i32>,
    pub csd_name: Option<String>,

    // Address components
    pub unit_number_with_suffix: Option<String>,
    pub civic_number_with_suffix: Option<String>,
    pub full_street_name: Option<String>,
    pub street_name: Option<String>,
    pub street_type: Option<String>,
    pub street_direction: Option<String>,
    pub full_address: Option<String>,
    pub city: Option<String>,
    pub city_imputed: Option<String>,
    pub street_name_imputed: Option<String>,
    pub street_type_imputed: Option<String>,
    pub street_direction_imputed: Option<String>,
    pub postal_code: Option<String>,

    // Timestamps
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Database record with geography field as Point
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbStatCanOdaRecordGeogAsPoint {
    #[serde(flatten)]
    pub base: DbStatCanOdaRecord,
    pub geog: Option<Geometry<f64>>,
}

/// Database record with geography field as text
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbStatCanOdaRecordGeogAsText {
    #[serde(flatten)]
    pub base: DbStatCanOdaRecord,
    pub geog: Option<String>,
}

/// CSV record representation for importing data
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatCanOdaCsvRecord {
    pub id: String,
    pub group_id: Option<i32>,
    pub source_id: Option<i32>,
    pub pruid: Option<i32>,
    pub provider: Option<String>,
    pub csduid: Option<i32>,
    pub csdname: Option<String>,
    pub unit: Option<String>,
    pub street_no: Option<String>,
    pub street: Option<String>,
    pub str_name: Option<String>,
    pub str_type: Option<String>,
    pub str_dir: Option<String>,
    pub full_addr: Option<String>,
    pub city: Option<String>,
    pub city_pcs: Option<String>,
    pub str_name_pcs: Option<String>,
    pub str_type_pcs: Option<String>,
    pub str_dir_pcs: Option<String>,
    pub postal_code: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

impl DbStatCanOdaRecordGeogAsPoint {
    pub fn new(base: DbStatCanOdaRecord, geog: Option<Point<f64>>) -> Self {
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

impl DbStatCanOdaRecordGeogAsText {
    pub fn new(base: DbStatCanOdaRecord, geog: Option<String>) -> Self {
        Self { base, geog }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::point;

    #[test]
    fn test_stat_can_oda_record() {
        let sample_point = point!(x: -123.456, y: 45.678);
        let geometry = Geometry::Point(sample_point);

        let record = StatCanOdaRecord {
            id: Some(123),
            original_id: "test-original-id".to_string(),
            group_id: Some(1),
            source_id: Some(2),
            provider_id: Some(3),
            provider: Some("Test Provider".to_string()),
            csd_id: Some(4),
            csd_name: Some("Test CSD".to_string()),
            unit_number_with_suffix: Some("101".to_string()),
            civic_number_with_suffix: Some("123A".to_string()),
            full_street_name: Some("Main Street".to_string()),
            street_name: Some("Main".to_string()),
            street_type: Some("Street".to_string()),
            street_direction: Some("N".to_string()),
            full_address: Some("123A Main Street N".to_string()),
            city: Some("Test City".to_string()),
            city_imputed: Some("Test City Imputed".to_string()),
            street_name_imputed: Some("Main Imputed".to_string()),
            street_type_imputed: Some("Street Imputed".to_string()),
            street_direction_imputed: Some("N Imputed".to_string()),
            postal_code: Some("A1B 2C3".to_string()),
            geog: Some(geometry),
            created_at: Some("2023-01-01T00:00:00Z".to_string()),
            updated_at: Some("2023-01-02T00:00:00Z".to_string()),
        };

        assert_eq!(record.id, Some(123));
        assert_eq!(record.original_id, "test-original-id");
        assert_eq!(record.group_id, Some(1));

        if let Some(Geometry::Point(point)) = &record.geog {
            assert_eq!(point.x(), -123.456);
            assert_eq!(point.y(), 45.678);
        } else {
            panic!("Expected a Point geometry");
        }
    }

    #[test]
    fn test_stat_can_oda_csv_record() {
        let record = StatCanOdaCsvRecord {
            id: "test-original-id".to_string(),
            group_id: Some(1),
            source_id: Some(2),
            pruid: Some(3),
            provider: Some("Test Provider".to_string()),
            csduid: Some(4),
            csdname: Some("Test CSD".to_string()),
            unit: Some("101".to_string()),
            street_no: Some("123A".to_string()),
            street: Some("Main Street".to_string()),
            str_name: Some("Main".to_string()),
            str_type: Some("Street".to_string()),
            str_dir: Some("N".to_string()),
            full_addr: Some("123A Main Street N".to_string()),
            city: Some("Test City".to_string()),
            city_pcs: Some("Test City Imputed".to_string()),
            str_name_pcs: Some("Main Imputed".to_string()),
            str_type_pcs: Some("Street Imputed".to_string()),
            str_dir_pcs: Some("N Imputed".to_string()),
            postal_code: Some("A1B 2C3".to_string()),
            latitude: Some(45.678),
            longitude: Some(-123.456),
        };

        assert_eq!(record.id, "test-original-id");
        assert_eq!(record.group_id, Some(1));
        assert_eq!(record.source_id, Some(2));
        assert_eq!(record.pruid, Some(3));
        assert_eq!(record.provider, Some("Test Provider".to_string()));
        assert_eq!(record.csduid, Some(4));
        assert_eq!(record.csdname, Some("Test CSD".to_string()));
        assert_eq!(record.unit, Some("101".to_string()));
        assert_eq!(record.street_no, Some("123A".to_string()));
        assert_eq!(record.street, Some("Main Street".to_string()));
        assert_eq!(record.latitude, Some(45.678));
        assert_eq!(record.longitude, Some(-123.456));
        assert_eq!(record.city, Some("Test City".to_string()));
        assert_eq!(record.city_pcs, Some("Test City Imputed".to_string()));
        assert_eq!(record.str_name_pcs, Some("Main Imputed".to_string()));
        assert_eq!(record.str_type_pcs, Some("Street Imputed".to_string()));
        assert_eq!(record.str_dir_pcs, Some("N Imputed".to_string()));
        assert_eq!(record.postal_code, Some("A1B 2C3".to_string()));
        assert_eq!(record.full_addr, Some("123A Main Street N".to_string()));
    }

    #[test]
    fn test_db_stat_can_oda_record_geog_as_point() {
        let sample_point = point!(x: -123.456, y: 45.678);

        let db_record = DbStatCanOdaRecord {
            id: Some(123),
            original_id: "test-original-id".to_string(),
            group_id: Some(1),
            source_id: Some(2),
            provider_id: Some(3),
            provider: Some("Test Provider".to_string()),
            csd_id: Some(4),
            csd_name: Some("Test CSD".to_string()),
            unit_number_with_suffix: Some("101".to_string()),
            civic_number_with_suffix: Some("123A".to_string()),
            full_street_name: Some("Main Street".to_string()),
            street_name: Some("Main".to_string()),
            street_type: Some("Street".to_string()),
            street_direction: Some("N".to_string()),
            full_address: Some("123A Main Street N".to_string()),
            city: Some("Test City".to_string()),
            city_imputed: Some("Test City Imputed".to_string()),
            street_name_imputed: Some("Main Imputed".to_string()),
            street_type_imputed: Some("Street Imputed".to_string()),
            street_direction_imputed: Some("N Imputed".to_string()),
            postal_code: Some("A1B 2C3".to_string()),
            created_at: Some("2023-01-01T00:00:00Z".to_string()),
            updated_at: Some("2023-01-02T00:00:00Z".to_string()),
        };

        let db_record_with_geog = DbStatCanOdaRecordGeogAsPoint::new(db_record, Some(sample_point));

        assert_eq!(db_record_with_geog.base.id, Some(123));
        assert_eq!(
            db_record_with_geog.base.original_id,
            "test-original-id".to_string()
        );
        let point = db_record_with_geog.point();
        assert!(point.is_some());
        assert_eq!(point.unwrap().x(), -123.456);
        assert_eq!(point.unwrap().y(), 45.678);
    }

    #[test]
    fn test_db_stat_can_oda_record_geog_as_text() {
        let db_record = DbStatCanOdaRecord {
            id: None,
            original_id: "test-original-id".to_string(),
            group_id: None,
            source_id: None,
            provider_id: None,
            provider: None,
            csd_id: None,
            csd_name: None,
            unit_number_with_suffix: None,
            civic_number_with_suffix: None,
            full_street_name: None,
            street_name: None,
            street_type: None,
            street_direction: None,
            full_address: None,
            city: None,
            city_imputed: None,
            street_name_imputed: None,
            street_type_imputed: None,
            street_direction_imputed: None,
            postal_code: None,
            created_at: None,
            updated_at: None,
        };

        let db_record_with_geog = DbStatCanOdaRecordGeogAsText::new(db_record, None);

        assert_eq!(db_record_with_geog.base.id, None);
        assert_eq!(
            db_record_with_geog.base.original_id,
            "test-original-id".to_string()
        );
        assert_eq!(db_record_with_geog.geog, None);
    }
}
