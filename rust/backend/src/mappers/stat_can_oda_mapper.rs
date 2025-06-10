//! Mapper for converting between database and application records for StatCan ODA

use geo_types::Point;
use shared::types::stat_can_oda::{StatCanOdaCsvRecord, StatCanOdaRecord};

/// Converts a CSV record to a StatCanOdaRecord with Point geometry
///
/// # Arguments
///
/// * `csv_record` - The raw CSV data
/// * `id` - Optional database ID for the record
///
/// # Returns
///
/// A StatCanOdaRecord ready to be inserted
pub fn csv_to_db_as_text(csv_record: &StatCanOdaCsvRecord, id: Option<i32>) -> StatCanOdaRecord {
    // Create point geometry from coordinates if available
    let geog = match (csv_record.longitude, csv_record.latitude) {
        (Some(longitude), Some(latitude)) => {
            // Create a geo-types Point
            let point = Point::new(longitude, latitude);
            Some(point)
        }
        _ => None,
    };

    StatCanOdaRecord {
        id,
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

        // Geographic data
        geog,

        // No timestamps in CSV
        created_at: None,
        updated_at: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_csv_to_db_as_text() {
        let csv_record = create_csv_record();
        let result = csv_to_db_as_text(&csv_record, None);

        assert_eq!(result.id, None);
        assert_eq!(result.group_id, csv_record.group_id);
        assert_eq!(result.source_id, csv_record.source_id);
        assert_eq!(result.provider_id, csv_record.pruid);
        assert_eq!(result.provider, csv_record.provider);
        assert_eq!(result.csd_id, csv_record.csduid);
        assert_eq!(result.csd_name, csv_record.csdname);
        assert_eq!(result.unit_number_with_suffix, csv_record.unit);
        assert_eq!(result.civic_number_with_suffix, csv_record.street_no);
        assert_eq!(result.full_street_name, csv_record.street);
        assert_eq!(result.street_name, csv_record.str_name);
        assert_eq!(result.street_type, csv_record.str_type);
        assert_eq!(result.street_direction, csv_record.str_dir);
        assert_eq!(result.full_address, csv_record.full_addr);
        assert_eq!(result.city, csv_record.city);
        assert_eq!(result.city_imputed, csv_record.city_pcs);
        assert_eq!(result.street_name_imputed, csv_record.str_name_pcs);
        assert_eq!(result.street_type_imputed, csv_record.str_type_pcs);
        assert_eq!(result.street_direction_imputed, csv_record.str_dir_pcs);
        assert_eq!(result.postal_code, csv_record.postal_code);

        // Check that coordinates were converted to Point
        assert!(result.geog.is_some());
        if let Some(point) = &result.geog {
            assert_eq!(point.x(), -123.456);
            assert_eq!(point.y(), 45.678);
        }
    }

    #[test]
    fn test_csv_to_db_as_text_without_coordinates() {
        let mut csv_record = create_csv_record();
        csv_record.latitude = None;
        csv_record.longitude = None;

        let result = csv_to_db_as_text(&csv_record, None);

        assert_eq!(result.id, None);
        assert_eq!(result.postal_code, csv_record.postal_code);
        assert_eq!(result.geog, None);
    }

    #[test]
    fn test_handling_optional_fields() {
        // Create a minimal record with only required fields
        let minimal_csv_record = StatCanOdaCsvRecord {
            id: "test-original-id".to_string(),
            group_id: None,
            source_id: None,
            pruid: None,
            provider: None,
            csduid: None,
            csdname: None,
            unit: None,
            street_no: None,
            street: None,
            str_name: None,
            str_type: None,
            str_dir: None,
            full_addr: None,
            city: None,
            city_pcs: None,
            str_name_pcs: None,
            str_type_pcs: None,
            str_dir_pcs: None,
            postal_code: Some("A1B 2C3".to_string()),
            latitude: None,
            longitude: None,
        };

        let result = csv_to_db_as_text(&minimal_csv_record, Some(123));
        assert_eq!(result.id, Some(123));
        assert_eq!(result.original_id, "test-original-id");
        assert_eq!(result.postal_code, Some("A1B 2C3".to_string()));
        assert_eq!(result.group_id, None);
        assert_eq!(result.geog, None);
    }
}
