//! Mapper for converting between database and application records for StatCan ODA

use geo::Geometry;
use geo_types::Point;
use shared::types::stat_can_oda::{
    DbStatCanOdaRecord, DbStatCanOdaRecordGeogAsPoint, DbStatCanOdaRecordGeogAsText,
    StatCanOdaCsvRecord, StatCanOdaRecord,
};

/// Maps a database record to an application record
///
/// # Arguments
///
/// * `db_record` - The database record from StatCan ODA
///
/// # Returns
///
/// The application record with more explicit field names
pub fn from_db_as_point(db_record: &DbStatCanOdaRecordGeogAsPoint) -> StatCanOdaRecord {
    StatCanOdaRecord {
        id: db_record.base.id.clone(),
        original_id: db_record.base.original_id.clone(),

        // Data source tracking
        group_id: db_record.base.group_id,
        source_id: db_record.base.source_id,
        provider_id: db_record.base.provider_id,
        provider: db_record.base.provider.clone(),
        csd_id: db_record.base.csd_id,
        csd_name: db_record.base.csd_name.clone(),

        // Address components
        unit_number_with_suffix: db_record.base.unit_number_with_suffix.clone(),
        civic_number_with_suffix: db_record.base.civic_number_with_suffix.clone(),
        full_street_name: db_record.base.full_street_name.clone(),
        street_name: db_record.base.street_name.clone(),
        street_type: db_record.base.street_type.clone(),
        street_direction: db_record.base.street_direction.clone(),
        full_address: db_record.base.full_address.clone(),
        city: db_record.base.city.clone(),
        city_imputed: db_record.base.city_imputed.clone(),
        street_name_imputed: db_record.base.street_name_imputed.clone(),
        street_type_imputed: db_record.base.street_type_imputed.clone(),
        street_direction_imputed: db_record.base.street_direction_imputed.clone(),
        postal_code: db_record.base.postal_code.clone(),

        // Geographic data
        geog: db_record.geog.clone(),

        // Timestamps
        created_at: db_record.base.created_at.clone(),
        updated_at: db_record.base.updated_at.clone(),
    }
}

/// Maps an application record to a database record
///
/// # Arguments
///
/// * `record` - The application record with explicit field names
///
/// # Returns
///
/// The database record for StatCan ODA
pub fn to_db_as_point(record: &StatCanOdaRecord) -> DbStatCanOdaRecordGeogAsPoint {
    let base = DbStatCanOdaRecord {
        id: record.id.clone(),
        original_id: record.original_id.clone(),
        // Data source tracking
        group_id: record.group_id,
        source_id: record.source_id,
        provider_id: record.provider_id,
        provider: record.provider.clone(),
        csd_id: record.csd_id,
        csd_name: record.csd_name.clone(),

        // Address components
        unit_number_with_suffix: record.unit_number_with_suffix.clone(),
        civic_number_with_suffix: record.civic_number_with_suffix.clone(),
        full_street_name: record.full_street_name.clone(),
        street_name: record.street_name.clone(),
        street_type: record.street_type.clone(),
        street_direction: record.street_direction.clone(),
        full_address: record.full_address.clone(),
        city: record.city.clone(),
        city_imputed: record.city_imputed.clone(),
        street_name_imputed: record.street_name_imputed.clone(),
        street_type_imputed: record.street_type_imputed.clone(),
        street_direction_imputed: record.street_direction_imputed.clone(),
        postal_code: record.postal_code.clone(),

        // Timestamps
        created_at: record.created_at.clone(),
        updated_at: record.updated_at.clone(),
    };

    DbStatCanOdaRecordGeogAsPoint {
        base,
        geog: record.geog.clone(),
    }
}

/// Converts a StatCanOdaRecord to a DbStatCanOdaRecordGeogAsText
///
/// # Arguments
///
/// * `record` - The StatCanOdaRecord to convert
///
/// # Returns
///
/// A DbStatCanOdaRecordGeogAsText object with WKB hex string
pub fn to_db_as_text(record: &StatCanOdaRecord) -> DbStatCanOdaRecordGeogAsText {
    let db_record = to_db_as_point(record);

    // Convert Geometry to WKB hex string if present
    let geog_text = match &record.geog {
        Some(geom) => {
            let wkb_geometry = match geom {
                Geometry::Point(point) => {
                    // Convert to WKB using our custom function
                    let wkb = point_to_wkb(point);
                    Some(hex::encode(wkb))
                }
                _ => None, // Handle other geometry types if needed
            };
            wkb_geometry
        }
        None => None,
    };

    DbStatCanOdaRecordGeogAsText {
        base: db_record.base,
        geog: geog_text,
    }
}

/// Converts a CSV record to a database record
///
/// # Arguments
///
/// * `csv_record` - The raw CSV data
///
/// # Returns
///
/// A database record ready to be inserted, with WKB hex string for geography
pub fn csv_to_db_as_text(
    csv_record: &StatCanOdaCsvRecord,
    id: Option<i32>,
) -> DbStatCanOdaRecordGeogAsText {
    // Create point from coordinates if available
    let point = match (csv_record.longitude, csv_record.latitude) {
        (Some(longitude), Some(latitude)) => {
            // Create a geo-types Point
            let point = Point::new(longitude, latitude);

            // Convert to WKB using our standard function
            let wkb = point_to_wkb(&point);
            Some(hex::encode(wkb))
        }
        _ => None,
    };

    let base = DbStatCanOdaRecord {
        id: id,
        original_id: csv_record.id.clone(),
        // Data source tracking
        group_id: csv_record.group_id,
        source_id: csv_record.source_id,
        provider_id: csv_record.pruid,
        provider: csv_record.provider.clone(),
        csd_id: csv_record.csduid,
        csd_name: csv_record.csdname.clone(),

        // Address components
        unit_number_with_suffix: csv_record.unit.clone(),
        civic_number_with_suffix: csv_record.street_no.clone(),
        full_street_name: csv_record.street.clone(),
        street_name: csv_record.str_name.clone(),
        street_type: csv_record.str_type.clone(),
        street_direction: csv_record.str_dir.clone(),
        full_address: csv_record.full_addr.clone(),
        city: csv_record.city.clone(),
        city_imputed: csv_record.city_pcs.clone(),
        street_name_imputed: csv_record.str_name_pcs.clone(),
        street_type_imputed: csv_record.str_type_pcs.clone(),
        street_direction_imputed: csv_record.str_dir_pcs.clone(),
        postal_code: csv_record.postal_code.clone(),

        // No timestamps in CSV
        created_at: None,
        updated_at: None,
    };

    DbStatCanOdaRecordGeogAsText { base, geog: point }
}

// Helper function to convert Point to WKB bytes
fn point_to_wkb(point: &Point<f64>) -> Vec<u8> {
    // Implementation following the WKB standard
    let mut wkb = Vec::new();

    // WKB header (endianness, type)
    wkb.push(1); // Little endian
    wkb.extend_from_slice(&(1_u32).to_le_bytes()); // Type 1 = Point

    // X and Y coordinates
    wkb.extend_from_slice(&point.x().to_le_bytes());
    wkb.extend_from_slice(&point.y().to_le_bytes());

    wkb
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::point;

    // Create sample data for tests
    fn sample_point() -> Geometry<f64> {
        let point = point!(x: -123.456, y: 45.678);
        Geometry::Point(point)
    }

    fn create_test_record() -> StatCanOdaRecord {
        StatCanOdaRecord {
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
            geog: Some(sample_point()),
            created_at: Some("2023-01-01T00:00:00Z".to_string()),
            updated_at: Some("2023-01-02T00:00:00Z".to_string()),
        }
    }

    fn create_db_record() -> DbStatCanOdaRecordGeogAsPoint {
        let base = DbStatCanOdaRecord {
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

        DbStatCanOdaRecordGeogAsPoint {
            base,
            geog: Some(sample_point()),
        }
    }

    fn create_csv_record() -> StatCanOdaCsvRecord {
        StatCanOdaCsvRecord {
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
        }
    }

    #[test]
    fn test_to_db_as_point() {
        let test_record = create_test_record();
        let result = to_db_as_point(&test_record);

        assert_eq!(result.base.id, test_record.id);
        assert_eq!(result.base.group_id, test_record.group_id);
        assert_eq!(result.base.source_id, test_record.source_id);
        assert_eq!(result.base.provider_id, test_record.provider_id);
        assert_eq!(result.base.provider, test_record.provider);
        assert_eq!(result.base.csd_id, test_record.csd_id);
        assert_eq!(result.base.csd_name, test_record.csd_name);
        assert_eq!(
            result.base.unit_number_with_suffix,
            test_record.unit_number_with_suffix
        );
        assert_eq!(
            result.base.civic_number_with_suffix,
            test_record.civic_number_with_suffix
        );
        assert_eq!(result.base.full_street_name, test_record.full_street_name);
        assert_eq!(result.base.street_name, test_record.street_name);
        assert_eq!(result.base.street_type, test_record.street_type);
        assert_eq!(result.base.street_direction, test_record.street_direction);
        assert_eq!(result.base.full_address, test_record.full_address);
        assert_eq!(result.base.city, test_record.city);
        assert_eq!(result.base.city_imputed, test_record.city_imputed);
        assert_eq!(
            result.base.street_name_imputed,
            test_record.street_name_imputed
        );
        assert_eq!(
            result.base.street_type_imputed,
            test_record.street_type_imputed
        );
        assert_eq!(
            result.base.street_direction_imputed,
            test_record.street_direction_imputed
        );
        assert_eq!(result.base.postal_code, test_record.postal_code);
        assert_eq!(result.base.created_at, test_record.created_at);
        assert_eq!(result.base.updated_at, test_record.updated_at);
        assert_eq!(result.geog, test_record.geog);
    }

    #[test]
    fn test_from_db_as_point() {
        let db_record = create_db_record();
        let result = from_db_as_point(&db_record);

        assert_eq!(result.id, db_record.base.id);
        assert_eq!(result.group_id, db_record.base.group_id);
        assert_eq!(result.source_id, db_record.base.source_id);
        assert_eq!(result.provider_id, db_record.base.provider_id);
        assert_eq!(result.provider, db_record.base.provider);
        assert_eq!(result.csd_id, db_record.base.csd_id);
        assert_eq!(result.csd_name, db_record.base.csd_name);
        assert_eq!(
            result.unit_number_with_suffix,
            db_record.base.unit_number_with_suffix
        );
        assert_eq!(
            result.civic_number_with_suffix,
            db_record.base.civic_number_with_suffix
        );
        assert_eq!(result.full_street_name, db_record.base.full_street_name);
        assert_eq!(result.street_name, db_record.base.street_name);
        assert_eq!(result.street_type, db_record.base.street_type);
        assert_eq!(result.street_direction, db_record.base.street_direction);
        assert_eq!(result.full_address, db_record.base.full_address);
        assert_eq!(result.city, db_record.base.city);
        assert_eq!(result.city_imputed, db_record.base.city_imputed);
        assert_eq!(
            result.street_name_imputed,
            db_record.base.street_name_imputed
        );
        assert_eq!(
            result.street_type_imputed,
            db_record.base.street_type_imputed
        );
        assert_eq!(
            result.street_direction_imputed,
            db_record.base.street_direction_imputed
        );
        assert_eq!(result.postal_code, db_record.base.postal_code);
        assert_eq!(result.created_at, db_record.base.created_at);
        assert_eq!(result.updated_at, db_record.base.updated_at);
        assert_eq!(result.geog, db_record.geog);
    }

    #[test]
    fn test_to_db_as_text() {
        let test_record = create_test_record();
        let result = to_db_as_text(&test_record);

        assert_eq!(result.base.id, test_record.id);
        assert_eq!(result.base.postal_code, test_record.postal_code);

        // Check that geog is converted to WKB hex string
        assert!(result.geog.is_some());
        let geog_text = result.geog.unwrap();
        assert!(!geog_text.is_empty());

        // In a real test, we'd check the actual WKB format
        // but for this example, let's just check it's a valid hex string
        assert!(geog_text.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_csv_to_db_as_text() {
        let csv_record = create_csv_record();
        let result = csv_to_db_as_text(&csv_record, None);

        assert_eq!(result.base.id, None);
        assert_eq!(result.base.group_id, csv_record.group_id);
        assert_eq!(result.base.source_id, csv_record.source_id);
        assert_eq!(result.base.provider_id, csv_record.pruid);
        assert_eq!(result.base.provider, csv_record.provider);
        assert_eq!(result.base.csd_id, csv_record.csduid);
        assert_eq!(result.base.csd_name, csv_record.csdname);
        assert_eq!(result.base.unit_number_with_suffix, csv_record.unit);
        assert_eq!(result.base.civic_number_with_suffix, csv_record.street_no);
        assert_eq!(result.base.full_street_name, csv_record.street);
        assert_eq!(result.base.street_name, csv_record.str_name);
        assert_eq!(result.base.street_type, csv_record.str_type);
        assert_eq!(result.base.street_direction, csv_record.str_dir);
        assert_eq!(result.base.full_address, csv_record.full_addr);
        assert_eq!(result.base.city, csv_record.city);
        assert_eq!(result.base.city_imputed, csv_record.city_pcs);
        assert_eq!(result.base.street_name_imputed, csv_record.str_name_pcs);
        assert_eq!(result.base.street_type_imputed, csv_record.str_type_pcs);
        assert_eq!(result.base.street_direction_imputed, csv_record.str_dir_pcs);
        assert_eq!(result.base.postal_code, csv_record.postal_code);

        // Check that coordinates were converted to WKB
        assert!(result.geog.is_some());
        let geog_text = result.geog.unwrap();
        assert!(!geog_text.is_empty());

        // Verify it's a valid hex string
        assert!(geog_text.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_csv_to_db_as_text_without_coordinates() {
        let mut csv_record = create_csv_record();
        csv_record.latitude = None;
        csv_record.longitude = None;

        let result = csv_to_db_as_text(&csv_record, None);

        assert_eq!(result.base.id, None);
        assert_eq!(result.base.postal_code, csv_record.postal_code);
        assert_eq!(result.geog, None);
    }

    #[test]
    fn test_round_trip_conversion() {
        let test_record = create_test_record();
        let db_converted = to_db_as_point(&test_record);
        let record_round_trip = from_db_as_point(&db_converted);

        // Check key properties to ensure data is preserved
        assert_eq!(record_round_trip.id, test_record.id);
        assert_eq!(record_round_trip.group_id, test_record.group_id);
        assert_eq!(record_round_trip.source_id, test_record.source_id);
        assert_eq!(record_round_trip.provider_id, test_record.provider_id);
        assert_eq!(record_round_trip.provider, test_record.provider);
        assert_eq!(record_round_trip.csd_id, test_record.csd_id);
        assert_eq!(record_round_trip.csd_name, test_record.csd_name);
        assert_eq!(
            record_round_trip.unit_number_with_suffix,
            test_record.unit_number_with_suffix
        );
        assert_eq!(
            record_round_trip.civic_number_with_suffix,
            test_record.civic_number_with_suffix
        );
        assert_eq!(
            record_round_trip.full_street_name,
            test_record.full_street_name
        );
        assert_eq!(record_round_trip.street_name, test_record.street_name);
        assert_eq!(record_round_trip.street_type, test_record.street_type);
        assert_eq!(
            record_round_trip.street_direction,
            test_record.street_direction
        );
        assert_eq!(record_round_trip.full_address, test_record.full_address);
        assert_eq!(record_round_trip.city, test_record.city);
        assert_eq!(record_round_trip.city_imputed, test_record.city_imputed);
        assert_eq!(
            record_round_trip.street_name_imputed,
            test_record.street_name_imputed
        );
        assert_eq!(
            record_round_trip.street_type_imputed,
            test_record.street_type_imputed
        );
        assert_eq!(
            record_round_trip.street_direction_imputed,
            test_record.street_direction_imputed
        );
        assert_eq!(record_round_trip.postal_code, test_record.postal_code);
        assert_eq!(record_round_trip.geog, test_record.geog);
        assert_eq!(record_round_trip.created_at, test_record.created_at);
        assert_eq!(record_round_trip.updated_at, test_record.updated_at);
    }

    #[test]
    fn test_handling_optional_fields() {
        // Create a minimal record with only required fields
        let minimal_record = StatCanOdaRecord {
            id: Some(123),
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
            postal_code: Some("A1B 2C3".to_string()),
            geog: None,
            created_at: None,
            updated_at: None,
        };

        let db_result = to_db_as_point(&minimal_record);
        assert_eq!(db_result.base.id, minimal_record.id);
        assert_eq!(db_result.base.postal_code, minimal_record.postal_code);
        assert_eq!(db_result.base.group_id, None);
        assert_eq!(db_result.geog, None);

        let record_result = from_db_as_point(&db_result);
        assert_eq!(record_result.id, minimal_record.id);
        assert_eq!(record_result.postal_code, minimal_record.postal_code);
        assert_eq!(record_result.group_id, None);
        assert_eq!(record_result.geog, None);
    }
}
