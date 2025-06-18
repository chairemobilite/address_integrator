//! Mapper for converting between database and application records for Property Registry

use shared::types::property_registry::{DbPropertyRegistryRecord, PropertyRegistryRecord};

/// Maps a database record to an application record
///
/// # Arguments
///
/// * `db_record` - The database record from Property Registry
///
/// # Returns
///
/// The application record with more explicit field names
pub fn from_db(db_record: &DbPropertyRegistryRecord) -> PropertyRegistryRecord {
    PropertyRegistryRecord {
        id_provinc: db_record.id_provinc.clone(),
        geog: db_record.geog.clone(),
        is_new: db_record.is_new,
        date_entree: db_record.date_entree,
        anrole: db_record.anrole,
        code_utilisation: db_record.code_utilisation,
        code_mun: db_record.code_mun.clone(),
        code_int: db_record.code_int,
        land_width_m: db_record.land_width_m,
        land_area_sq_m: db_record.land_area_sq_m,
        building_levels: db_record.building_levels,
        building_start_date: db_record.building_start_date,
        building_start_date_is_estimated: db_record.building_start_date_is_estimated,
        building_levels_area_sq_m: db_record.building_levels_area_sq_m,
        code_lien_physique: db_record.code_lien_physique,
        building_flats: db_record.building_flats,
        building_rental_rooms: db_record.building_rental_rooms,
        building_non_flats_spaces: db_record.building_non_flats_spaces,
        value_land: db_record.value_land,
        value_building: db_record.value_building,
        value_total: db_record.value_total,
        geog_changed_entrance_aligned: db_record.geog_changed_entrance_aligned,
        geog_changed_entrance_aligned_distance_m: db_record
            .geog_changed_entrance_aligned_distance_m,
        value_changed: db_record.value_changed,
        postal_code: db_record.postal_code.clone(),
        non_contiguous_addresses: db_record.non_contiguous_addresses,
        addresses: db_record.addresses.clone(),
        addresses_text: db_record.addresses_text.clone(),
        code_utilisation_description: db_record.code_utilisation_description.clone(),
        count_addresses: db_record.count_addresses,
        mat18_building_id: db_record.mat18_building_id,
        mat18_local_id: db_record.mat18_local_id,
        count_locals_in_building: db_record.count_locals_in_building,
        count_flats_in_building: db_record.count_flats_in_building,
        geog_approximate: db_record.geog_approximate,
        geog_approximate_max_error_distance_m: db_record.geog_approximate_max_error_distance_m,
        geog_approximate_note: db_record.geog_approximate_note.clone(),
        addresses_count: db_record.addresses_count,
        is_in_od_montreal: db_record.is_in_od_montreal,
        is_ignored: db_record.is_ignored,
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
/// The database record for Property Registry
pub fn to_db(record: &PropertyRegistryRecord) -> DbPropertyRegistryRecord {
    DbPropertyRegistryRecord {
        id_provinc: record.id_provinc.clone(),
        is_new: record.is_new,
        date_entree: record.date_entree,
        anrole: record.anrole,
        code_utilisation: record.code_utilisation,
        code_mun: record.code_mun.clone(),
        code_int: record.code_int,
        land_width_m: record.land_width_m,
        land_area_sq_m: record.land_area_sq_m,
        building_levels: record.building_levels,
        building_start_date: record.building_start_date,
        building_start_date_is_estimated: record.building_start_date_is_estimated,
        building_levels_area_sq_m: record.building_levels_area_sq_m,
        code_lien_physique: record.code_lien_physique,
        building_flats: record.building_flats,
        building_rental_rooms: record.building_rental_rooms,
        building_non_flats_spaces: record.building_non_flats_spaces,
        value_land: record.value_land,
        value_building: record.value_building,
        value_total: record.value_total,
        geog_changed_entrance_aligned: record.geog_changed_entrance_aligned,
        geog_changed_entrance_aligned_distance_m: record.geog_changed_entrance_aligned_distance_m,
        value_changed: record.value_changed,
        postal_code: record.postal_code.clone(),
        non_contiguous_addresses: record.non_contiguous_addresses,
        addresses: record.addresses.clone(),
        addresses_text: record.addresses_text.clone(),
        code_utilisation_description: record.code_utilisation_description.clone(),
        count_addresses: record.count_addresses,
        mat18_building_id: record.mat18_building_id,
        mat18_local_id: record.mat18_local_id,
        count_locals_in_building: record.count_locals_in_building,
        count_flats_in_building: record.count_flats_in_building,
        geog_approximate: record.geog_approximate,
        geog_approximate_max_error_distance_m: record.geog_approximate_max_error_distance_m,
        geog_approximate_note: record.geog_approximate_note.clone(),
        addresses_count: record.addresses_count,
        is_in_od_montreal: record.is_in_od_montreal,
        is_ignored: record.is_ignored,
        geog: record.geog.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::point;

    // Create sample data for tests
    fn create_test_record() -> PropertyRegistryRecord {
        let sample_point = point!(x: -73.5456, y: 45.5088);

        PropertyRegistryRecord {
            id_provinc: "123456789".to_string(),
            is_new: Some(true),
            date_entree: Some(20230101),
            anrole: Some(2023),
            code_utilisation: Some(1000),
            code_mun: Some("66023".to_string()),
            code_int: Some(66023),
            land_width_m: Some(25.5),
            land_area_sq_m: Some(450.75),
            building_levels: Some(3),
            building_start_date: Some(19990101),
            building_start_date_is_estimated: Some(false),
            building_levels_area_sq_m: Some(1200.0),
            code_lien_physique: Some(1),
            building_flats: Some(2),
            building_rental_rooms: Some(0),
            building_non_flats_spaces: Some(1),
            value_land: Some(250000.0),
            value_building: Some(500000.0),
            value_total: Some(750000.0),
            geog_changed_entrance_aligned: Some(false),
            geog_changed_entrance_aligned_distance_m: Some(0.0),
            value_changed: Some(true),
            postal_code: Some("H2X1Y2".to_string()),
            non_contiguous_addresses: Some(false),
            addresses: Some(vec!["123 Main St".to_string()]),
            addresses_text: Some("123 Main St".to_string()),
            code_utilisation_description: Some("Résidentiel".to_string()),
            count_addresses: Some(1),
            mat18_building_id: Some(987654),
            mat18_local_id: Some(123456),
            count_locals_in_building: Some(3),
            count_flats_in_building: Some(2),
            geog_approximate: Some(false),
            geog_approximate_max_error_distance_m: Some(100),
            geog_approximate_note: Some("Note".to_string()),
            addresses_count: Some(1),
            is_in_od_montreal: Some(true),
            is_ignored: Some(false),
            geog: Some(sample_point),
        }
    }

    fn create_db_record() -> DbPropertyRegistryRecord {
        let sample_point = point!(x: -73.5456, y: 45.5088);

        DbPropertyRegistryRecord {
            id_provinc: "123456789".to_string(),
            is_new: Some(true),
            date_entree: Some(20230101),
            anrole: Some(2023),
            code_utilisation: Some(1000),
            code_mun: Some("66023".to_string()),
            code_int: Some(66023),
            land_width_m: Some(25.5),
            land_area_sq_m: Some(450.75),
            building_levels: Some(3),
            building_start_date: Some(19990101),
            building_start_date_is_estimated: Some(false),
            building_levels_area_sq_m: Some(1200.0),
            code_lien_physique: Some(1),
            building_flats: Some(2),
            building_rental_rooms: Some(0),
            building_non_flats_spaces: Some(1),
            value_land: Some(250000.0),
            value_building: Some(500000.0),
            value_total: Some(750000.0),
            geog_changed_entrance_aligned: Some(false),
            geog_changed_entrance_aligned_distance_m: Some(0.0),
            value_changed: Some(true),
            postal_code: Some("H2X1Y2".to_string()),
            non_contiguous_addresses: Some(false),
            addresses: Some(vec!["123 Main St".to_string()]),
            addresses_text: Some("123 Main St".to_string()),
            code_utilisation_description: Some("Résidentiel".to_string()),
            count_addresses: Some(1),
            mat18_building_id: Some(987654),
            mat18_local_id: Some(123456),
            count_locals_in_building: Some(3),
            count_flats_in_building: Some(2),
            geog_approximate: Some(false),
            geog_approximate_max_error_distance_m: Some(100),
            geog_approximate_note: Some("Note".to_string()),
            addresses_count: Some(1),
            is_in_od_montreal: Some(true),
            is_ignored: Some(false),
            geog: Some(sample_point),
        }
    }

    #[test]
    fn test_to_db() {
        let test_record = create_test_record();
        let result = to_db(&test_record);

        assert_eq!(result.id_provinc, "123456789");
        assert_eq!(result.code_mun, Some("66023".to_string()));
        assert_eq!(result.code_int, Some(66023));
        assert_eq!(result.postal_code, Some("H2X1Y2".to_string()));

        if let Some(point) = &result.geog {
            assert_eq!(point.x(), -73.5456);
            assert_eq!(point.y(), 45.5088);
        } else {
            panic!("Expected a Point geometry");
        }
    }

    #[test]
    fn test_from_db() {
        let db_record = create_db_record();
        let result = from_db(&db_record);

        assert_eq!(result.id_provinc, "123456789");
        assert_eq!(result.code_mun, Some("66023".to_string()));
        assert_eq!(result.code_int, Some(66023));
        assert_eq!(result.postal_code, Some("H2X1Y2".to_string()));

        if let Some(point) = &result.geog {
            assert_eq!(point.x(), -73.5456);
            assert_eq!(point.y(), 45.5088);
        } else {
            panic!("Expected a Point geometry");
        }
    }

    #[test]
    fn test_round_trip_conversion() {
        let test_record = create_test_record();
        let db_converted = to_db(&test_record);
        let record_round_trip = from_db(&db_converted);

        assert_eq!(record_round_trip.id_provinc, test_record.id_provinc);
        assert_eq!(record_round_trip.code_mun, test_record.code_mun);
        assert_eq!(record_round_trip.postal_code, test_record.postal_code);

        if let (Some(point1), Some(point2)) = (&record_round_trip.geog, &test_record.geog) {
            assert_eq!(point1.x(), point2.x());
            assert_eq!(point1.y(), point2.y());
        } else {
            panic!("Expected Point geometries");
        }
    }
}
