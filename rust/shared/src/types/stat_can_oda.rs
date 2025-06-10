//! Rust type definitions for Statistics Canada Open Database of Addresses data
//!
//! This module provides automatic GeoJSON serialization/deserialization for geometry fields.
//! When working with PostGIS, you can now:
//!
//! 1. **Query with GeoJSON output**: Use `ST_AsGeoJSON()` in your SQL queries
//! 2. **Insert with GeoJSON input**: Use `ST_GeomFromGeoJSON()` in your SQL statements
//! 3. **Automatic conversion**: The `geog` field will automatically deserialize from GeoJSON
//!
//! Example PostGIS query:
//! ```sql
//! SELECT
//!     id, original_id, postal_code,
//!     ST_AsGeoJSON(geog) as geog
//! FROM stat_can_oda_addresses
//! WHERE ST_DWithin(geog, ST_Point(-73.5456, 45.5088), 1000);
//! ```
//!
//! The result can be directly deserialized into `StatCanOdaRecord` structs.

use geo_types::Point;
use serde::{Deserialize, Deserializer, Serialize};
use serde_with::{serde_as, skip_serializing_none};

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

    // Geographic data - automatically deserialized from GeoJSON
    #[serde(
        deserialize_with = "deserialize_optional_point",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<Point<f64>>,

    // Timestamps
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use geo::point;

    #[test]
    fn test_stat_can_oda_record() {
        let sample_point = point!(x: -123.456, y: 45.678);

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
            geog: Some(sample_point),
            created_at: Some("2023-01-01T00:00:00Z".to_string()),
            updated_at: Some("2023-01-02T00:00:00Z".to_string()),
        };

        assert_eq!(record.id, Some(123));
        assert_eq!(record.original_id, "test-original-id");
        assert_eq!(record.group_id, Some(1));

        if let Some(point) = &record.geog {
            assert_eq!(point.x(), -123.456);
            assert_eq!(point.y(), 45.678);
        } else {
            panic!("Expected a Point geometry");
        }
    }

    #[test]
    fn test_geojson_deserialization() {
        // Test that we can deserialize GeoJSON directly into our record
        let json_with_geojson = r#"{
            "id": 123,
            "original_id": "test-id",
            "geog": {
                "type": "Point",
                "coordinates": [-73.5456, 45.5088]
            }
        }"#;

        let record: StatCanOdaRecord = serde_json::from_str(json_with_geojson).unwrap();

        if let Some(point) = &record.geog {
            assert_eq!(point.x(), -73.5456);
            assert_eq!(point.y(), 45.5088);
        } else {
            panic!("Expected a Point geometry from GeoJSON");
        }
    }

    #[test]
    fn test_null_geometry_deserialization() {
        // Test that null geometry deserializes correctly
        let json_with_null_geog = r#"{
            "id": 456,
            "original_id": "test-id-null",
            "geog": null
        }"#;

        let record: StatCanOdaRecord = serde_json::from_str(json_with_null_geog).unwrap();
        assert!(record.geog.is_none());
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
}
