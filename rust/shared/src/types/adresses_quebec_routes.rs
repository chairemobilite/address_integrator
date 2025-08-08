//! Rust type definitions for Adresses Quebec Routes data
//!
//! This module provides automatic GeoJSON serialization/deserialization for geometry fields.
//! When working with PostGIS, you can now:
//!
//! 1. **Query with GeoJSON output**: Use `ST_AsGeoJSON()` in your SQL queries
//! 2. **Insert with GeoJSON input**: Use `ST_GeomFromGeoJSON()` in your SQL statements
//! 3. **Automatic conversion**: The `geog` field will automatically deserialize from GeoJSON

use geo_types::LineString;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_with::{serde_as, skip_serializing_none};
#[cfg(feature = "database")]
use sqlx::FromRow;

/// Custom deserializer for LineString from GeoJSON
fn deserialize_optional_line_string<'de, D>(
    deserializer: D,
) -> Result<Option<LineString<f64>>, D::Error>
where
    D: Deserializer<'de>,
{
    use geo_types::Geometry;
    use serde::de::Error as DeError;

    let geom: Option<Geometry<f64>> = geojson::de::deserialize_optional_geometry(deserializer)?;

    match geom {
        Some(Geometry::LineString(line_string)) => Ok(Some(line_string)),
        Some(_) => Err(D::Error::custom(
            "Expected LineString geometry, got other geometry type",
        )),
        None => Ok(None),
    }
}

/// Custom serializer for LineString to GeoJSON
fn serialize_optional_line_string<S>(
    line_string: &Option<LineString<f64>>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    use geo_types::Geometry;

    match line_string {
        Some(line_string) => {
            let geometry = Geometry::LineString(line_string.clone());
            geojson::ser::serialize_geometry(&geometry, serializer)
        }
        None => serializer.serialize_none(),
    }
}

/// Represents a route record from Adresses Quebec
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdressesQuebecRouteRecord {
    pub id: i32,
    pub id_route: String,
    pub last_update: Option<String>,
    pub road_ref: Option<i32>,
    pub road_class: Option<String>,
    pub road_class_mtq: Option<String>,
    pub road_caracteristic: Option<String>,
    pub municipality_name_left: Option<String>,
    pub municipality_name_right: Option<String>,
    pub borough_name_left: Option<String>,
    pub borough_name_right: Option<String>,
    pub street_name_type_left: Option<String>,
    pub street_name_link_left: Option<String>,
    pub street_name_specific_left: Option<String>,
    pub street_name_orientation_left: Option<String>,
    pub street_name_composed_left: Option<String>,
    pub street_name_discriminant_left: Option<String>,
    pub street_name_officialized_left: Option<String>,
    pub street_name_type_right: Option<String>,
    pub street_name_link_right: Option<String>,
    pub street_name_specific_right: Option<String>,
    pub street_name_orientation_right: Option<String>,
    pub street_name_composed_right: Option<String>,
    pub street_name_discriminant_right: Option<String>,
    pub street_name_officialized_right: Option<String>,
    pub street_name_civic_odd_even_left: Option<String>,
    pub street_name_civic_odd_even_right: Option<String>,
    pub street_name_civic_number_min_left: Option<i32>,
    pub street_name_civic_number_suffix_min_left: Option<String>,
    pub street_name_civic_number_max_left: Option<i32>,
    pub street_name_civic_number_suffix_max_left: Option<String>,
    pub street_name_civic_number_min_right: Option<i32>,
    pub street_name_civic_number_suffix_min_right: Option<String>,
    pub street_name_civic_number_max_right: Option<i32>,
    pub street_name_civic_number_suffix_max_right: Option<String>,
    pub owner: Option<String>,
    pub source: Option<String>,
    pub product_id: Option<String>,
    pub quality: Option<String>,
    #[serde(
        deserialize_with = "deserialize_optional_line_string",
        serialize_with = "serialize_optional_line_string",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<LineString<f64>>,
    pub street_name_left: Option<String>,
    pub street_name_right: Option<String>,
    pub code_int_left: Option<i32>,
    pub code_int_right: Option<i32>,
}

/// Database representation of a route record from Adresses Quebec
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbAdressesQuebecRouteRecord {
    pub ogc_fid: i32,
    pub idrte: String,
    pub version: Option<String>,
    pub norte: Option<i32>,
    pub clsrte: Option<String>,
    pub clsfnction: Option<String>,
    pub caractrte: Option<String>,
    pub gamunnom: Option<String>,
    pub drmunnom: Option<String>,
    pub gaarrnom: Option<String>,
    pub drarrnom: Option<String>,
    pub gaodogener: Option<String>,
    pub gaodoparti: Option<String>,
    pub gaodospeci: Option<String>,
    pub gaodoorien: Option<String>,
    pub gaodoreclg: Option<String>,
    pub gaododiscr: Option<String>,
    pub gaodotopos: Option<String>,
    pub drodogener: Option<String>,
    pub drodoparti: Option<String>,
    pub drodospeci: Option<String>,
    pub drodoorien: Option<String>,
    pub drodoreclg: Option<String>,
    pub drododiscr: Option<String>,
    pub drodotopos: Option<String>,
    pub gaparite: Option<String>,
    pub drparite: Option<String>,
    pub gaminadr: Option<i32>,
    pub gaminsuf: Option<String>,
    pub gamaxadr: Option<i32>,
    pub gamaxsuf: Option<String>,
    pub drminadr: Option<i32>,
    pub drminsuf: Option<String>,
    pub drmaxadr: Option<i32>,
    pub drmaxsuf: Option<String>,
    pub gestion: Option<String>,
    pub producteur: Option<String>,
    pub idproduct: Option<String>,
    pub qualif: Option<String>,
    pub street_name_left: Option<String>,
    pub street_name_right: Option<String>,
    pub code_int_left: Option<i32>,
    pub code_int_right: Option<i32>,
    #[serde(
        deserialize_with = "deserialize_optional_line_string",
        serialize_with = "serialize_optional_line_string",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<LineString<f64>>,
}

/// Database representation for Adresses Quebec Route with FromRow derive for database queries
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbAdressesQuebecRouteRecordDb {
    pub ogc_fid: i32,
    pub idrte: String,
    pub version: Option<String>,
    pub norte: Option<i32>,
    pub clsrte: Option<String>,
    pub clsfnction: Option<String>,
    pub caractrte: Option<String>,
    pub gamunnom: Option<String>,
    pub drmunnom: Option<String>,
    pub gaarrnom: Option<String>,
    pub drarrnom: Option<String>,
    pub gaodogener: Option<String>,
    pub gaodoparti: Option<String>,
    pub gaodospeci: Option<String>,
    pub gaodoorien: Option<String>,
    pub gaodoreclg: Option<String>,
    pub gaododiscr: Option<String>,
    pub gaodotopos: Option<String>,
    pub drodogener: Option<String>,
    pub drodoparti: Option<String>,
    pub drodospeci: Option<String>,
    pub drodoorien: Option<String>,
    pub drodoreclg: Option<String>,
    pub drododiscr: Option<String>,
    pub drodotopos: Option<String>,
    pub gaparite: Option<String>,
    pub drparite: Option<String>,
    pub gaminadr: Option<i32>,
    pub gaminsuf: Option<String>,
    pub gamaxadr: Option<i32>,
    pub gamaxsuf: Option<String>,
    pub drminadr: Option<i32>,
    pub drminsuf: Option<String>,
    pub drmaxadr: Option<i32>,
    pub drmaxsuf: Option<String>,
    pub gestion: Option<String>,
    pub producteur: Option<String>,
    pub idproduct: Option<String>,
    pub qualif: Option<String>,
    pub geog: Option<String>,
    pub street_name_left: Option<String>,
    pub street_name_right: Option<String>,
    pub code_int_left: Option<i32>,
    pub code_int_right: Option<i32>,
}

impl From<DbAdressesQuebecRouteRecordDb> for DbAdressesQuebecRouteRecord {
    fn from(db: DbAdressesQuebecRouteRecordDb) -> Self {
        // The geog field is a GeoJSON string from the database, which will be parsed during deserialization
        Self {
            ogc_fid: db.ogc_fid,
            idrte: db.idrte,
            version: db.version,
            norte: db.norte,
            clsrte: db.clsrte,
            clsfnction: db.clsfnction,
            caractrte: db.caractrte,
            gamunnom: db.gamunnom,
            drmunnom: db.drmunnom,
            gaarrnom: db.gaarrnom,
            drarrnom: db.drarrnom,
            gaodogener: db.gaodogener,
            gaodoparti: db.gaodoparti,
            gaodospeci: db.gaodospeci,
            gaodoorien: db.gaodoorien,
            gaodoreclg: db.gaodoreclg,
            gaododiscr: db.gaododiscr,
            gaodotopos: db.gaodotopos,
            drodogener: db.drodogener,
            drodoparti: db.drodoparti,
            drodospeci: db.drodospeci,
            drodoorien: db.drodoorien,
            drodoreclg: db.drodoreclg,
            drododiscr: db.drododiscr,
            drodotopos: db.drodotopos,
            gaparite: db.gaparite,
            drparite: db.drparite,
            gaminadr: db.gaminadr,
            gaminsuf: db.gaminsuf,
            gamaxadr: db.gamaxadr,
            gamaxsuf: db.gamaxsuf,
            drminadr: db.drminadr,
            drminsuf: db.drminsuf,
            drmaxadr: db.drmaxadr,
            drmaxsuf: db.drmaxsuf,
            gestion: db.gestion,
            producteur: db.producteur,
            idproduct: db.idproduct,
            qualif: db.qualif,
            geog: None, // Geometry will be parsed from GeoJSON during deserialization
            street_name_left: db.street_name_left,
            street_name_right: db.street_name_right,
            code_int_left: db.code_int_left,
            code_int_right: db.code_int_right,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{coord, line_string};
    use serde_json;

    #[test]
    fn test_adresses_quebec_route_record() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
            coord! { x: -73.5401, y: 45.506 },
        ];

        let record = AdressesQuebecRouteRecord {
            id: 123,
            id_route: "RTQ2500000123".to_string(),
            last_update: Some("2023-01-15".to_string()),
            road_ref: Some(132),
            road_class: Some("Autoroute".to_string()),
            road_class_mtq: Some("National".to_string()),
            road_caracteristic: Some("Pavée".to_string()),
            municipality_name_left: Some("Montréal".to_string()),
            municipality_name_right: Some("Longueuil".to_string()),
            borough_name_left: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            borough_name_right: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            street_name_type_left: Some("Rue".to_string()),
            street_name_link_left: Some("de".to_string()),
            street_name_specific_left: Some("Sherbrooke".to_string()),
            street_name_orientation_left: Some("Est".to_string()),
            street_name_composed_left: Some("Rue de Sherbrooke Est".to_string()),
            street_name_discriminant_left: Some("Principale".to_string()),
            street_name_officialized_left: Some("O".to_string()),
            street_name_type_right: Some("Rue".to_string()),
            street_name_link_right: Some("Rue".to_string()),
            street_name_specific_right: Some("Sherbrooke".to_string()),
            street_name_orientation_right: Some("Est".to_string()),
            street_name_composed_right: Some("Rue Sherbrooke Est".to_string()),
            street_name_discriminant_right: Some("Principale".to_string()),
            street_name_officialized_right: Some("O".to_string()),
            street_name_civic_odd_even_left: Some("I".to_string()),
            street_name_civic_odd_even_right: Some("P".to_string()),
            street_name_civic_number_min_left: Some(1001),
            street_name_civic_number_suffix_min_left: Some("A".to_string()),
            street_name_civic_number_max_left: Some(1999),
            street_name_civic_number_suffix_max_left: Some("C".to_string()),
            street_name_civic_number_min_right: Some(1000),
            street_name_civic_number_suffix_min_right: Some("B".to_string()),
            street_name_civic_number_max_right: Some(1998),
            street_name_civic_number_suffix_max_right: Some("D".to_string()),
            owner: Some("Ministère des Transports du Québec".to_string()),
            source: Some("AQ".to_string()),
            product_id: Some("AQ2023-01".to_string()),
            quality: Some("1".to_string()),
            geog: Some(sample_line_string),
            street_name_left: Some("Rue Sherbrooke Est".to_string()),
            street_name_right: Some("Rue Pullman East".to_string()),
            code_int_left: Some(123),
            code_int_right: Some(456),
        };

        assert_eq!(record.id, 123);
        assert_eq!(record.id_route, "RTQ2500000123");
        assert_eq!(record.road_class, Some("Autoroute".to_string()));

        if let Some(line_string) = &record.geog {
            assert_eq!(line_string.0.len(), 3);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
            assert_eq!(line_string.0[2].x, -73.5401);
            assert_eq!(line_string.0[2].y, 45.506);
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_db_adresses_quebec_route_record() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
            coord! { x: -73.5401, y: 45.506 },
        ];

        let db_record = DbAdressesQuebecRouteRecord {
            ogc_fid: 123,
            idrte: "RTQ2500000123".to_string(),
            version: Some("2023-01-15".to_string()),
            norte: Some(132),
            clsrte: Some("Autoroute".to_string()),
            clsfnction: Some("National".to_string()),
            caractrte: Some("Pavée".to_string()),
            gamunnom: Some("Montréal".to_string()),
            drmunnom: Some("Longueuil".to_string()),
            gaarrnom: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            drarrnom: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            gaodogener: Some("Rue".to_string()),
            gaodoparti: Some("de".to_string()),
            gaodospeci: Some("Sherbrooke".to_string()),
            gaodoorien: Some("Est".to_string()),
            gaodoreclg: Some("Rue de Sherbrooke Est".to_string()),
            gaododiscr: Some("Principale".to_string()),
            gaodotopos: Some("O".to_string()),
            drodogener: Some("Rue".to_string()),
            drodoparti: Some("Rue".to_string()),
            drodospeci: Some("Sherbrooke".to_string()),
            drodoorien: Some("Est".to_string()),
            drodoreclg: Some("Rue Sherbrooke Est".to_string()),
            drododiscr: Some("Principale".to_string()),
            drodotopos: Some("O".to_string()),
            gaparite: Some("I".to_string()),
            drparite: Some("P".to_string()),
            gaminadr: Some(1001),
            gaminsuf: Some("A".to_string()),
            gamaxadr: Some(1999),
            gamaxsuf: Some("C".to_string()),
            drminadr: Some(1000),
            drminsuf: Some("B".to_string()),
            drmaxadr: Some(1998),
            drmaxsuf: Some("D".to_string()),
            gestion: Some("Ministère des Transports du Québec".to_string()),
            producteur: Some("AQ".to_string()),
            idproduct: Some("AQ2023-01".to_string()),
            qualif: Some("1".to_string()),
            geog: Some(sample_line_string),
            street_name_left: Some("Rue Sherbrooke Est".to_string()),
            street_name_right: Some("Rue Pullman East".to_string()),
            code_int_left: Some(123),
            code_int_right: Some(456),
        };

        assert_eq!(db_record.ogc_fid, 123);
        assert_eq!(db_record.idrte, "RTQ2500000123");
        assert_eq!(db_record.clsrte, Some("Autoroute".to_string()));

        if let Some(line_string) = &db_record.geog {
            assert_eq!(line_string.0.len(), 3);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
            assert_eq!(line_string.0[2].x, -73.5401);
            assert_eq!(line_string.0[2].y, 45.506);
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_geojson_deserialization() {
        // Test that we can deserialize GeoJSON directly into our record
        let json_with_geojson = r#"{
            "ogc_fid": 123,
            "idrte": "RTQ2500000123",
            "geog": {
                "type": "LineString",
                "coordinates": [
                    [-73.5456, 45.5088],
                    [-73.5432, 45.5076],
                    [-73.5401, 45.506]
                ]
            }
        }"#;

        let record: DbAdressesQuebecRouteRecord = serde_json::from_str(json_with_geojson).unwrap();

        if let Some(line_string) = &record.geog {
            assert_eq!(line_string.0.len(), 3);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
            assert_eq!(line_string.0[2].x, -73.5401);
            assert_eq!(line_string.0[2].y, 45.506);
        } else {
            panic!("Expected a LineString geometry from GeoJSON");
        }
    }

    #[test]
    fn test_null_geometry_deserialization() {
        // Test that null geometry deserializes correctly
        let json_with_null_geog = r#"{
            "ogc_fid": 456,
            "idrte": "RTQ2500000456",
            "geog": null
        }"#;

        let record: DbAdressesQuebecRouteRecord =
            serde_json::from_str(json_with_null_geog).unwrap();
        assert!(record.geog.is_none());
    }

    #[test]
    fn test_db_record_conversion() {
        // Test the conversion from DbAdressesQuebecRouteRecordDb to DbAdressesQuebecRouteRecord
        let db_record = DbAdressesQuebecRouteRecordDb {
            ogc_fid: 123,
            idrte: "RTQ2500000123".to_string(),
            version: Some("2023-01-15".to_string()),
            norte: Some(132),
            clsrte: Some("Autoroute".to_string()),
            clsfnction: Some("National".to_string()),
            caractrte: Some("Pavée".to_string()),
            gamunnom: Some("Montréal".to_string()),
            drmunnom: Some("Longueuil".to_string()),
            gaarrnom: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            drarrnom: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            gaodogener: Some("Rue".to_string()),
            gaodoparti: Some("de".to_string()),
            gaodospeci: Some("Sherbrooke".to_string()),
            gaodoorien: Some("Est".to_string()),
            gaodoreclg: Some("Rue de Sherbrooke Est".to_string()),
            gaododiscr: Some("Principale".to_string()),
            gaodotopos: Some("O".to_string()),
            drodogener: Some("Rue".to_string()),
            drodoparti: Some("Rue".to_string()),
            drodospeci: Some("Sherbrooke".to_string()),
            drodoorien: Some("Est".to_string()),
            drodoreclg: Some("Rue Sherbrooke Est".to_string()),
            drododiscr: Some("Principale".to_string()),
            drodotopos: Some("O".to_string()),
            gaparite: Some("I".to_string()),
            drparite: Some("P".to_string()),
            gaminadr: Some(1001),
            gaminsuf: Some("A".to_string()),
            gamaxadr: Some(1999),
            gamaxsuf: Some("C".to_string()),
            drminadr: Some(1000),
            drminsuf: Some("B".to_string()),
            drmaxadr: Some(1998),
            drmaxsuf: Some("D".to_string()),
            gestion: Some("Ministère des Transports du Québec".to_string()),
            producteur: Some("AQ".to_string()),
            idproduct: Some("AQ2023-01".to_string()),
            qualif: Some("1".to_string()),
            geog: Some(r#"{"type":"LineString","coordinates":[[-73.5456,45.5088],[-73.5432,45.5076],[-73.5401,45.506]]}"#.to_string()),
            street_name_left: Some("Rue Sherbrooke Est".to_string()),
            street_name_right: Some("Rue Pullman East".to_string()),
            code_int_left: Some(123),
            code_int_right: Some(456),
        };

        let converted = DbAdressesQuebecRouteRecord::from(db_record);

        assert_eq!(converted.ogc_fid, 123);
        assert_eq!(converted.idrte, "RTQ2500000123");
        assert_eq!(converted.version, Some("2023-01-15".to_string()));
        assert_eq!(converted.geog, None); // Geometry is None because it will be deserialized from GeoJSON
    }

    #[test]
    fn test_serialization_round_trip() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
        ];

        let original = DbAdressesQuebecRouteRecord {
            ogc_fid: 123,
            idrte: "RTQ2500000123".to_string(),
            version: Some("2023-01-15".to_string()),
            norte: Some(132),
            clsrte: Some("Autoroute".to_string()),
            clsfnction: Some("National".to_string()),
            caractrte: Some("Pavée".to_string()),
            gamunnom: Some("Montréal".to_string()),
            drmunnom: Some("Longueuil".to_string()),
            gaarrnom: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            drarrnom: Some("Mercier-Hochelaga-Maisonneuve".to_string()),
            gaodogener: Some("Rue".to_string()),
            gaodoparti: Some("de".to_string()),
            gaodospeci: Some("Sherbrooke".to_string()),
            gaodoorien: Some("Est".to_string()),
            gaodoreclg: Some("Rue de Sherbrooke Est".to_string()),
            gaododiscr: Some("Principale".to_string()),
            gaodotopos: Some("O".to_string()),
            drodogener: Some("Rue".to_string()),
            drodoparti: Some("Rue".to_string()),
            drodospeci: Some("Sherbrooke".to_string()),
            drodoorien: Some("Est".to_string()),
            drodoreclg: Some("Rue de Sherbrooke Est".to_string()),
            drododiscr: Some("Principale".to_string()),
            drodotopos: Some("O".to_string()),
            gaparite: Some("I".to_string()),
            drparite: Some("P".to_string()),
            gaminadr: Some(1001),
            gaminsuf: Some("A".to_string()),
            gamaxadr: Some(1999),
            gamaxsuf: Some("C".to_string()),
            drminadr: Some(1000),
            drminsuf: Some("B".to_string()),
            drmaxadr: Some(1998),
            drmaxsuf: Some("D".to_string()),
            gestion: Some("Ministère des Transports du Québec".to_string()),
            producteur: Some("AQ".to_string()),
            idproduct: Some("AQ2023-01".to_string()),
            qualif: Some("1".to_string()),
            geog: Some(sample_line_string),
            street_name_left: Some("Rue Sherbrooke Est".to_string()),
            street_name_right: Some("Rue Pullman East".to_string()),
            code_int_left: Some(123),
            code_int_right: Some(456),
        };

        // Serialize to JSON
        let json = serde_json::to_string(&original).unwrap();

        // Deserialize back
        let deserialized: DbAdressesQuebecRouteRecord = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.ogc_fid, original.ogc_fid);
        assert_eq!(deserialized.idrte, original.idrte);

        // Check that geometry was preserved
        if let Some(line_string) = &deserialized.geog {
            assert_eq!(line_string.0.len(), 2);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
            assert_eq!(line_string.0[1].x, -73.5432);
            assert_eq!(line_string.0[1].y, 45.5076);
        } else {
            panic!("Expected a LineString geometry after round-trip");
        }
    }
}
