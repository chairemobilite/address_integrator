//! Rust type definitions for Property Registry data

use geo_types::Point;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_with::{serde_as, skip_serializing_none};

/// Custom deserializer for Point from GeoJSON
fn deserialize_optional_point<'de, D>(deserializer: D) -> Result<Option<Point<f64>>, D::Error>
where
    D: Deserializer<'de>,
{
    use geo_types::Geometry as GeoGeometry;
    use serde::de::Error as DeError;

    let geom: Option<GeoGeometry<f64>> = geojson::de::deserialize_optional_geometry(deserializer)?;

    match geom {
        Some(GeoGeometry::Point(point)) => Ok(Some(point)),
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
    match point {
        Some(pt) => {
            let geom = geo_types::Geometry::Point(pt.clone());
            geojson::ser::serialize_geometry(&geom, serializer)
        }
        None => serializer.serialize_none(),
    }
}

/// Represents a property registry record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyRegistryRecord {
    pub id_provinc: String,
    #[serde(
        deserialize_with = "deserialize_optional_point",
        serialize_with = "serialize_optional_point",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<Point<f64>>,
    pub is_new: Option<bool>,
    pub date_entree: Option<i32>,
    pub anrole: Option<i32>,
    pub code_utilisation: Option<i32>,
    pub code_mun: Option<String>,
    pub code_int: Option<i32>,
    pub land_width_m: Option<f64>,
    pub land_area_sq_m: Option<f64>,
    pub building_levels: Option<i32>,
    pub building_start_date: Option<i32>,
    pub building_start_date_is_estimated: Option<bool>,
    pub building_levels_area_sq_m: Option<f64>,
    pub code_lien_physique: Option<i32>,
    pub building_flats: Option<i32>,
    pub building_rental_rooms: Option<i32>,
    pub building_non_flats_spaces: Option<i32>,
    pub value_land: Option<f64>,
    pub value_building: Option<f64>,
    pub value_total: Option<f64>,
    pub geog_changed_entrance_aligned: Option<bool>,
    pub geog_changed_entrance_aligned_distance_m: Option<f64>,
    pub value_changed: Option<bool>,
    pub postal_code: Option<String>,
    pub non_contiguous_addresses: Option<bool>,
    pub addresses: Option<Vec<String>>,
    pub addresses_text: Option<String>,
    pub code_utilisation_description: Option<String>,
    pub count_addresses: Option<i32>,
    pub mat18_building_id: Option<i32>,
    pub mat18_local_id: Option<i32>,
    pub count_locals_in_building: Option<i32>,
    pub count_flats_in_building: Option<i32>,
    pub geog_approximate: Option<bool>,
    pub geog_approximate_max_error_distance_m: Option<i32>,
    pub geog_approximate_note: Option<String>,
    pub addresses_count: Option<i32>,
    pub is_in_od_montreal: Option<bool>,
    pub is_ignored: Option<bool>,
}

/// Database representation of a property registry record
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbPropertyRegistryRecord {
    pub id_provinc: String,
    pub is_new: Option<bool>,
    pub date_entree: Option<i32>,
    pub anrole: Option<i32>,
    pub code_utilisation: Option<i32>,
    pub code_mun: Option<String>,
    pub code_int: Option<i32>,
    pub land_width_m: Option<f64>,
    pub land_area_sq_m: Option<f64>,
    pub building_levels: Option<i32>,
    pub building_start_date: Option<i32>,
    pub building_start_date_is_estimated: Option<bool>,
    pub building_levels_area_sq_m: Option<f64>,
    pub code_lien_physique: Option<i32>,
    pub building_flats: Option<i32>,
    pub building_rental_rooms: Option<i32>,
    pub building_non_flats_spaces: Option<i32>,
    pub value_land: Option<f64>,
    pub value_building: Option<f64>,
    pub value_total: Option<f64>,
    pub geog_changed_entrance_aligned: Option<bool>,
    pub geog_changed_entrance_aligned_distance_m: Option<f64>,
    pub value_changed: Option<bool>,
    pub postal_code: Option<String>,
    pub non_contiguous_addresses: Option<bool>,
    pub addresses: Option<Vec<String>>,
    pub addresses_text: Option<String>,
    pub code_utilisation_description: Option<String>,
    pub count_addresses: Option<i32>,
    pub mat18_building_id: Option<i32>,
    pub mat18_local_id: Option<i32>,
    pub count_locals_in_building: Option<i32>,
    pub count_flats_in_building: Option<i32>,
    pub geog_approximate: Option<bool>,
    pub geog_approximate_max_error_distance_m: Option<i32>,
    pub geog_approximate_note: Option<String>,
    pub addresses_count: Option<i32>,
    pub is_in_od_montreal: Option<bool>,
    pub is_ignored: Option<bool>,
    #[serde(
        deserialize_with = "deserialize_optional_point",
        serialize_with = "serialize_optional_point",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<Point<f64>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::point;

    #[test]
    fn test_property_registry_record() {
        let sample_point = point!(x: -73.5456, y: 45.5088);

        let record = PropertyRegistryRecord {
            id_provinc: "123456789".to_string(),
            geog: Some(sample_point),
            is_new: Some(true),
            date_entree: Some(20230101),
            anrole: Some(2023),
            code_utilisation: Some(1000),
            code_mun: Some("12345".to_string()),
            code_int: Some(12345),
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

        assert_eq!(record.id_provinc, "123456789");
        assert_eq!(record.code_mun, Some("12345".to_string()));
        assert_eq!(record.code_int, Some(12345));
        assert_eq!(record.postal_code, Some("H2X1Y2".to_string()));

        if let Some(point) = &record.geog {
            assert_eq!(point.x(), -73.5456);
            assert_eq!(point.y(), 45.5088);
        } else {
            panic!("Expected a Point geometry");
        }
    }

    #[test]
    fn test_db_property_registry_record() {
        let sample_point = point!(x: -73.5456, y: 45.5088);

        let db_record = DbPropertyRegistryRecord {
            id_provinc: "123456789".to_string(),
            is_new: Some(true),
            date_entree: Some(20230101),
            anrole: Some(2023),
            code_utilisation: Some(1000),
            code_mun: Some("12345".to_string()),
            code_int: Some(12345),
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
        };

        assert_eq!(db_record.id_provinc, "123456789");
        assert_eq!(db_record.code_mun, Some("12345".to_string()));
        assert_eq!(db_record.code_int, Some(12345));
        assert_eq!(db_record.postal_code, Some("H2X1Y2".to_string()));

        if let Some(point) = &db_record.geog {
            assert_eq!(point.x(), -73.5456);
            assert_eq!(point.y(), 45.5088);
        } else {
            panic!("Expected a Point geometry");
        }
    }
}
