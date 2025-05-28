//! Rust type definitions for Adresses Quebec Routes data

use geo::Geometry;
use geo_types::LineString;
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};
#[cfg(feature = "database")]
use sqlx::FromRow;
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
    pub geog: Option<Geometry<f64>>,
}

/// Database representation of a route record from Adresses Quebec
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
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
}

/// Database record with geography field as LineString
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbAdressesQuebecRouteRecordGeogAsLineString {
    #[serde(flatten)]
    pub base: DbAdressesQuebecRouteRecord,
    pub geog: Option<Geometry<f64>>,
}

/// Database record with geography field as text
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbAdressesQuebecRouteRecordGeogAsText {
    #[serde(flatten)]
    pub base: DbAdressesQuebecRouteRecord,
    pub geog: Option<String>,
}

impl DbAdressesQuebecRouteRecordGeogAsLineString {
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
            DbAdressesQuebecRouteRecordGeogAsLineString::new(db_record, Some(sample_line_string));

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

/// Database wrapper for DbAdressesQuebecRouteRecordGeogAsText with FromRow derive
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbAdressesQuebecRouteRecordGeogAsTextDb {
    pub ogc_fid: i32,
    pub idrte: Option<String>,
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
}

// Conversion functions from database types to shared types

impl From<DbAdressesQuebecRouteRecordGeogAsTextDb> for DbAdressesQuebecRouteRecordGeogAsText {
    fn from(db: DbAdressesQuebecRouteRecordGeogAsTextDb) -> Self {
        DbAdressesQuebecRouteRecordGeogAsText {
            base: DbAdressesQuebecRouteRecord {
                ogc_fid: db.ogc_fid,
                idrte: db.idrte.unwrap_or_default(),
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
            },
            geog: db.geog,
        }
    }
}
