//! Rust type definitions for Adresses Quebec Routes data

use geo::Geometry;
use geo_types::LineString;
use serde::{Deserialize, Serialize};

/// Represents a route record from Adresses Quebec
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdressesQuebecRouteRecord {
    pub id: i32,
    pub id_route: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_update: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road_ref: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road_class_mtq: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road_caracteristic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub municipality_name_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub municipality_name_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borough_name_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borough_name_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_type_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_link_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_specific_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_orientation_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_composed_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_discriminant_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_officialized_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_type_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_link_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_specific_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_orientation_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_composed_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_discriminant_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_officialized_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_odd_even_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_odd_even_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_min_left: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_suffix_min_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_max_left: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_suffix_max_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_min_right: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_suffix_min_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_max_right: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_name_civic_number_suffix_max_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geog: Option<Geometry<f64>>,
}

/// Database representation of a route record from Adresses Quebec
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbAdressesQuebecRouteRecord {
    pub ogc_fid: i32,
    pub idrte: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub norte: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clsrte: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clsfnction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caractrte: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamunnom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drmunnom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaarrnom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drarrnom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaodogener: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaodoparti: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaodospeci: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaodoorien: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaodoreclg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaododiscr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaodotopos: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drodogener: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drodoparti: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drodospeci: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drodoorien: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drodoreclg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drododiscr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drodotopos: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaparite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drparite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaminadr: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaminsuf: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamaxadr: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamaxsuf: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drminadr: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drminsuf: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drmaxadr: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drmaxsuf: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gestion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub producteur: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idproduct: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualif: Option<String>,
}

/// Database record with geography field as LineString
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbAdressesQuebecRouteRecordGeogAsPoint {
    #[serde(flatten)]
    pub base: DbAdressesQuebecRouteRecord,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geog: Option<Geometry<f64>>,
}

/// Database record with geography field as text
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbAdressesQuebecRouteRecordGeogAsText {
    #[serde(flatten)]
    pub base: DbAdressesQuebecRouteRecord,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geog: Option<String>,
}

impl DbAdressesQuebecRouteRecordGeogAsPoint {
    pub fn new(base: DbAdressesQuebecRouteRecord, geog: Option<LineString<f64>>) -> Self {
        let geometry = geog.map(Geometry::LineString);
        Self {
            base,
            geog: geometry,
        }
    }

    pub fn line_string(&self) -> Option<&LineString<f64>> {
        if let Some(Geometry::LineString(line)) = &self.geog {
            Some(line)
        } else {
            None
        }
    }
}

impl DbAdressesQuebecRouteRecordGeogAsText {
    pub fn new(base: DbAdressesQuebecRouteRecord, geog: Option<String>) -> Self {
        Self { base, geog }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{coord, line_string};

    #[test]
    fn test_adresses_quebec_route_record() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
            coord! { x: -73.5401, y: 45.506 },
        ];

        let geometry = Geometry::LineString(sample_line_string);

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
            geog: Some(geometry),
        };

        assert_eq!(record.id, 123);
        assert_eq!(record.id_route, "RTQ2500000123");

        if let Some(Geometry::LineString(line)) = &record.geog {
            assert_eq!(line.points().count(), 3);
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_db_adresses_quebec_route_record() {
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
            drarrnom: Some("Nom à droite".to_string()),
            gaodogener: Some("Rue".to_string()),
            gaodoparti: Some("de".to_string()),
            gaodospeci: Some("Sherbrooke".to_string()),
            gaodoorien: Some("Est".to_string()),
            gaodoreclg: Some("Rue de Sherbrooke Est".to_string()),
            gaododiscr: Some("Principale".to_string()),
            gaodotopos: Some("O".to_string()),
            drodogener: Some("Rue".to_string()),
            drodoparti: Some("de".to_string()),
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
        };

        assert_eq!(db_record.ogc_fid, 123);
        assert_eq!(db_record.idrte, "RTQ2500000123");
    }

    #[test]
    fn test_db_adresses_quebec_route_record_geog_as_point() {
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
            clsfnction: None,
            caractrte: None,
            gamunnom: None,
            drmunnom: None,
            gaarrnom: None,
            drarrnom: None,
            gaodogener: None,
            gaodoparti: None,
            gaodospeci: None,
            gaodoorien: None,
            gaodoreclg: None,
            gaododiscr: None,
            gaodotopos: None,
            drodogener: None,
            drodoparti: None,
            drodospeci: None,
            drodoorien: None,
            drodoreclg: None,
            drododiscr: None,
            drodotopos: None,
            gaparite: None,
            drparite: None,
            gaminadr: None,
            gaminsuf: None,
            gamaxadr: None,
            gamaxsuf: None,
            drminadr: None,
            drminsuf: None,
            drmaxadr: None,
            drmaxsuf: None,
            gestion: None,
            producteur: None,
            idproduct: None,
            qualif: None,
        };

        let db_record_with_geog =
            DbAdressesQuebecRouteRecordGeogAsPoint::new(db_record, Some(sample_line_string));

        assert_eq!(db_record_with_geog.base.ogc_fid, 123);
        assert_eq!(db_record_with_geog.base.idrte, "RTQ2500000123");
        let line_string = db_record_with_geog.line_string();
        assert!(line_string.is_some());
        assert_eq!(line_string.unwrap().points().count(), 3);
    }

    #[test]
    fn test_db_adresses_quebec_route_record_geog_as_text() {
        let db_record = DbAdressesQuebecRouteRecord {
            ogc_fid: 123,
            idrte: "RTQ2500000123".to_string(),
            version: Some("2023-01-15".to_string()),
            norte: Some(132),
            clsrte: Some("Autoroute".to_string()),
            clsfnction: None,
            caractrte: None,
            gamunnom: None,
            drmunnom: None,
            gaarrnom: None,
            drarrnom: None,
            gaodogener: None,
            gaodoparti: None,
            gaodospeci: None,
            gaodoorien: None,
            gaodoreclg: None,
            gaododiscr: None,
            gaodotopos: None,
            drodogener: None,
            drodoparti: None,
            drodospeci: None,
            drodoorien: None,
            drodoreclg: None,
            drododiscr: None,
            drodotopos: None,
            gaparite: None,
            drparite: None,
            gaminadr: None,
            gaminsuf: None,
            gamaxadr: None,
            gamaxsuf: None,
            drminadr: None,
            drminsuf: None,
            drmaxadr: None,
            drmaxsuf: None,
            gestion: None,
            producteur: None,
            idproduct: None,
            qualif: None,
        };

        let geog_text = "LINESTRING(-73.5456 45.5088, -73.5432 45.5076, -73.5401 45.506)";
        let db_record_with_geog =
            DbAdressesQuebecRouteRecordGeogAsText::new(db_record, Some(geog_text.to_string()));

        assert_eq!(db_record_with_geog.base.ogc_fid, 123);
        assert_eq!(db_record_with_geog.base.idrte, "RTQ2500000123");
        assert!(db_record_with_geog
            .geog
            .as_ref()
            .unwrap()
            .contains("LINESTRING"));
    }
}
