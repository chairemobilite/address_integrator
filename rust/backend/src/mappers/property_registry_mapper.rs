//! Mapper for converting between database and application records for Property Registry

use geo::Geometry;
use geo_types::Point;
use shared::types::property_registry::{
    DbPropertyRegistryRecord, DbPropertyRegistryRecordGeogAsPoint,
    DbPropertyRegistryRecordGeogAsText, PropertyRegistryRecord,
};

/// Maps a database record to an application record
///
/// # Arguments
///
/// * `db_record` - The database record from Property Registry
///
/// # Returns
///
/// The application record with more explicit field names
pub fn from_db_as_point(db_record: &DbPropertyRegistryRecordGeogAsPoint) -> PropertyRegistryRecord {
    PropertyRegistryRecord {
        id_provinc: db_record.base.id_provinc.clone(),
        geog: db_record.geog.clone(),
        is_new: db_record.base.is_new,
        date_entree: db_record.base.date_entree,
        anrole: db_record.base.anrole,
        code_utilisation: db_record.base.code_utilisation,
        code_mun: db_record.base.code_mun.clone(),
        land_width_m: db_record.base.land_width_m,
        land_area_sq_m: db_record.base.land_area_sq_m,
        building_levels: db_record.base.building_levels,
        building_start_date: db_record.base.building_start_date,
        building_start_date_is_estimated: db_record.base.building_start_date_is_estimated,
        building_levels_area_sq_m: db_record.base.building_levels_area_sq_m,
        code_lien_physique: db_record.base.code_lien_physique,
        building_flats: db_record.base.building_flats,
        building_rental_rooms: db_record.base.building_rental_rooms,
        building_non_flats_spaces: db_record.base.building_non_flats_spaces,
        value_land: db_record.base.value_land,
        value_building: db_record.base.value_building,
        value_total: db_record.base.value_total,
        geog_changed_entrance_aligned: db_record.base.geog_changed_entrance_aligned,
        geog_changed_entrance_aligned_distance_m: db_record
            .base
            .geog_changed_entrance_aligned_distance_m,
        value_changed: db_record.base.value_changed,
        postal_code: db_record.base.postal_code.clone(),
        non_contiguous_addresses: db_record.base.non_contiguous_addresses,
        addresses: db_record.base.addresses.clone(),
        addresses_text: db_record.base.addresses_text.clone(),
        code_utilisation_description: db_record.base.code_utilisation_description.clone(),
        count_addresses: db_record.base.count_addresses,
        mat18_building_id: db_record.base.mat18_building_id,
        mat18_local_id: db_record.base.mat18_local_id,
        count_locals_in_building: db_record.base.count_locals_in_building,
        count_flats_in_building: db_record.base.count_flats_in_building,
        geog_approximate: db_record.base.geog_approximate,
        geog_approximate_max_error_distance_m: db_record.base.geog_approximate_max_error_distance_m,
        geog_approximate_note: db_record.base.geog_approximate_note.clone(),
        addresses_count: db_record.base.addresses_count,
        is_in_od_montreal: db_record.base.is_in_od_montreal,
        is_ignored: db_record.base.is_ignored,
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
pub fn to_db_as_point(record: &PropertyRegistryRecord) -> DbPropertyRegistryRecordGeogAsPoint {
    let base = DbPropertyRegistryRecord {
        id_provinc: record.id_provinc.clone(),
        is_new: record.is_new,
        date_entree: record.date_entree,
        anrole: record.anrole,
        code_utilisation: record.code_utilisation,
        code_mun: record.code_mun.clone(),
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
    };

    DbPropertyRegistryRecordGeogAsPoint {
        base,
        geog: record.geog.clone(),
    }
}

/// Converts a PropertyRegistryRecord to a DbPropertyRegistryRecordGeogAsText
///
/// # Arguments
///
/// * `record` - The PropertyRegistryRecord to convert
///
/// # Returns
///
/// A DbPropertyRegistryRecordGeogAsText object with WKB hex string
pub fn to_db_as_text(record: &PropertyRegistryRecord) -> DbPropertyRegistryRecordGeogAsText {
    let db_record = to_db_as_point(record);

    // Convert Geometry to WKB hex string if present
    let geog_text = match &record.geog {
        Some(geom) => {
            let wkb_geometry = match geom {
                Geometry::Point(point) => {
                    // Convert to WKB using the point_to_wkb helper function
                    let wkb = point_to_wkb(point);
                    Some(hex::encode(wkb))
                }
                _ => None, // Handle other geometry types if needed
            };
            wkb_geometry
        }
        None => None,
    };

    DbPropertyRegistryRecordGeogAsText {
        base: db_record.base,
        geog: geog_text,
    }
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
        let point = point!(x: -73.5456, y: 45.5088);
        Geometry::Point(point)
    }

    fn create_test_record() -> PropertyRegistryRecord {
        PropertyRegistryRecord {
            id_provinc: "123456789".to_string(),
            is_new: Some(true),
            date_entree: Some(20230101),
            anrole: Some(2023),
            code_utilisation: Some(1000),
            code_mun: Some("66023".to_string()),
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
            geog: Some(sample_point()),
        }
    }

    fn create_db_record() -> DbPropertyRegistryRecordGeogAsPoint {
        let base = DbPropertyRegistryRecord {
            id_provinc: "123456789".to_string(),
            is_new: Some(true),
            date_entree: Some(20230101),
            anrole: Some(2023),
            code_utilisation: Some(1000),
            code_mun: Some("66023".to_string()),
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
        };

        DbPropertyRegistryRecordGeogAsPoint {
            base,
            geog: Some(sample_point()),
        }
    }

    #[test]
    fn test_to_db_as_point() {
        let test_record = create_test_record();
        let result = to_db_as_point(&test_record);

        assert_eq!(result.base.id_provinc, test_record.id_provinc);
        assert_eq!(result.base.is_new, test_record.is_new);
        assert_eq!(result.base.date_entree, test_record.date_entree);
        assert_eq!(result.base.anrole, test_record.anrole);
        assert_eq!(result.base.code_utilisation, test_record.code_utilisation);
        assert_eq!(result.base.code_mun, test_record.code_mun);
        assert_eq!(result.base.land_width_m, test_record.land_width_m);
        assert_eq!(result.base.land_area_sq_m, test_record.land_area_sq_m);
        assert_eq!(result.base.building_levels, test_record.building_levels);
        assert_eq!(
            result.base.building_start_date,
            test_record.building_start_date
        );
        assert_eq!(
            result.base.building_start_date_is_estimated,
            test_record.building_start_date_is_estimated
        );
        assert_eq!(
            result.base.building_levels_area_sq_m,
            test_record.building_levels_area_sq_m
        );
        assert_eq!(
            result.base.code_lien_physique,
            test_record.code_lien_physique
        );
        assert_eq!(result.base.building_flats, test_record.building_flats);
        assert_eq!(
            result.base.building_rental_rooms,
            test_record.building_rental_rooms
        );
        assert_eq!(
            result.base.building_non_flats_spaces,
            test_record.building_non_flats_spaces
        );
        assert_eq!(result.base.value_land, test_record.value_land);
        assert_eq!(result.base.value_building, test_record.value_building);
        assert_eq!(result.base.value_total, test_record.value_total);
        assert_eq!(result.base.postal_code, test_record.postal_code);
        assert_eq!(result.geog, test_record.geog);
    }

    #[test]
    fn test_from_db_as_point() {
        let db_record = create_db_record();
        let result = from_db_as_point(&db_record);

        assert_eq!(result.id_provinc, db_record.base.id_provinc);
        assert_eq!(result.is_new, db_record.base.is_new);
        assert_eq!(result.date_entree, db_record.base.date_entree);
        assert_eq!(result.anrole, db_record.base.anrole);
        assert_eq!(result.code_utilisation, db_record.base.code_utilisation);
        assert_eq!(result.code_mun, db_record.base.code_mun);
        assert_eq!(result.land_width_m, db_record.base.land_width_m);
        assert_eq!(result.land_area_sq_m, db_record.base.land_area_sq_m);
        assert_eq!(result.building_levels, db_record.base.building_levels);
        assert_eq!(
            result.building_start_date,
            db_record.base.building_start_date
        );
        assert_eq!(
            result.building_start_date_is_estimated,
            db_record.base.building_start_date_is_estimated
        );
        assert_eq!(
            result.building_levels_area_sq_m,
            db_record.base.building_levels_area_sq_m
        );
        assert_eq!(result.code_lien_physique, db_record.base.code_lien_physique);
        assert_eq!(result.building_flats, db_record.base.building_flats);
        assert_eq!(
            result.building_rental_rooms,
            db_record.base.building_rental_rooms
        );
        assert_eq!(
            result.building_non_flats_spaces,
            db_record.base.building_non_flats_spaces
        );
        assert_eq!(result.value_land, db_record.base.value_land);
        assert_eq!(result.value_building, db_record.base.value_building);
        assert_eq!(result.value_total, db_record.base.value_total);
        assert_eq!(result.postal_code, db_record.base.postal_code);
        assert_eq!(result.geog, db_record.geog);
    }

    #[test]
    fn test_to_db_as_text() {
        let test_record = create_test_record();
        let result = to_db_as_text(&test_record);

        assert_eq!(result.base.id_provinc, test_record.id_provinc);
        assert_eq!(result.base.postal_code, test_record.postal_code);

        // Check that geog is converted to WKB hex string
        assert!(result.geog.is_some());
        let geog_text = result.geog.unwrap();
        assert!(!geog_text.is_empty());

        // Check it's a valid hex string
        assert!(geog_text.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_round_trip_conversion() {
        let test_record = create_test_record();
        let db_converted = to_db_as_point(&test_record);
        let record_round_trip = from_db_as_point(&db_converted);

        // Check key properties to ensure data is preserved
        assert_eq!(record_round_trip.id_provinc, test_record.id_provinc);
        assert_eq!(record_round_trip.is_new, test_record.is_new);
        assert_eq!(record_round_trip.date_entree, test_record.date_entree);
        assert_eq!(record_round_trip.anrole, test_record.anrole);
        assert_eq!(
            record_round_trip.code_utilisation,
            test_record.code_utilisation
        );
        assert_eq!(record_round_trip.code_mun, test_record.code_mun);
        assert_eq!(record_round_trip.land_width_m, test_record.land_width_m);
        assert_eq!(record_round_trip.land_area_sq_m, test_record.land_area_sq_m);
        assert_eq!(
            record_round_trip.building_levels,
            test_record.building_levels
        );
        assert_eq!(
            record_round_trip.building_start_date,
            test_record.building_start_date
        );
        assert_eq!(
            record_round_trip.building_start_date_is_estimated,
            test_record.building_start_date_is_estimated
        );
        assert_eq!(
            record_round_trip.building_levels_area_sq_m,
            test_record.building_levels_area_sq_m
        );
        assert_eq!(
            record_round_trip.code_lien_physique,
            test_record.code_lien_physique
        );
        assert_eq!(record_round_trip.building_flats, test_record.building_flats);
        assert_eq!(
            record_round_trip.building_rental_rooms,
            test_record.building_rental_rooms
        );
        assert_eq!(
            record_round_trip.building_non_flats_spaces,
            test_record.building_non_flats_spaces
        );
        assert_eq!(record_round_trip.value_land, test_record.value_land);
        assert_eq!(record_round_trip.value_building, test_record.value_building);
        assert_eq!(record_round_trip.value_total, test_record.value_total);
        assert_eq!(record_round_trip.postal_code, test_record.postal_code);
        assert_eq!(record_round_trip.geog, test_record.geog);
    }
}
