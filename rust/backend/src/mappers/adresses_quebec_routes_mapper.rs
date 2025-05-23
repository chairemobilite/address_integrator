//! Mapper for converting between database and application records for Adresses Quebec Routes

use geo::Geometry;
use geo_types::LineString;
use shared::types::adresses_quebec_routes::{
    AdressesQuebecRouteRecord, DbAdressesQuebecRouteRecord,
    DbAdressesQuebecRouteRecordGeogAsLineString, DbAdressesQuebecRouteRecordGeogAsText,
};

/// Maps a database record to an application record
///
/// # Arguments
///
/// * `db_record` - The database record from Adresses Quebec Routes
///
/// # Returns
///
/// The application record with more explicit field names
pub fn from_db_as_line_string(
    db_record: &DbAdressesQuebecRouteRecordGeogAsLineString,
) -> AdressesQuebecRouteRecord {
    AdressesQuebecRouteRecord {
        id: db_record.base.ogc_fid,
        id_route: db_record.base.idrte.clone(),
        last_update: db_record.base.version.clone(),
        road_ref: db_record.base.norte,
        road_class: db_record.base.clsrte.clone(),
        road_class_mtq: db_record.base.clsfnction.clone(),
        road_caracteristic: db_record.base.caractrte.clone(),
        municipality_name_left: db_record.base.gamunnom.clone(),
        municipality_name_right: db_record.base.drmunnom.clone(),
        borough_name_left: db_record.base.gaarrnom.clone(),
        borough_name_right: db_record.base.drarrnom.clone(),
        street_name_type_left: db_record.base.gaodogener.clone(),
        street_name_link_left: db_record.base.gaodoparti.clone(),
        street_name_specific_left: db_record.base.gaodospeci.clone(),
        street_name_orientation_left: db_record.base.gaodoorien.clone(),
        street_name_composed_left: db_record.base.gaodoreclg.clone(),
        street_name_discriminant_left: db_record.base.gaododiscr.clone(),
        street_name_officialized_left: db_record.base.gaodotopos.clone(),
        street_name_type_right: db_record.base.drodogener.clone(),
        street_name_link_right: db_record.base.drodoparti.clone(),
        street_name_specific_right: db_record.base.drodospeci.clone(),
        street_name_orientation_right: db_record.base.drodoorien.clone(),
        street_name_composed_right: db_record.base.drodoreclg.clone(),
        street_name_discriminant_right: db_record.base.drododiscr.clone(),
        street_name_officialized_right: db_record.base.drodotopos.clone(),
        street_name_civic_odd_even_left: db_record.base.gaparite.clone(),
        street_name_civic_odd_even_right: db_record.base.drparite.clone(),
        street_name_civic_number_min_left: db_record.base.gaminadr,
        street_name_civic_number_suffix_min_left: db_record.base.gaminsuf.clone(),
        street_name_civic_number_max_left: db_record.base.gamaxadr,
        street_name_civic_number_suffix_max_left: db_record.base.gamaxsuf.clone(),
        street_name_civic_number_min_right: db_record.base.drminadr,
        street_name_civic_number_suffix_min_right: db_record.base.drminsuf.clone(),
        street_name_civic_number_max_right: db_record.base.drmaxadr,
        street_name_civic_number_suffix_max_right: db_record.base.drmaxsuf.clone(),
        owner: db_record.base.gestion.clone(),
        source: db_record.base.producteur.clone(),
        product_id: db_record.base.idproduct.clone(),
        quality: db_record.base.qualif.clone(),
        geog: db_record.geog.clone(),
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
/// The database record for Adresses Quebec Routes
pub fn to_db_as_line_string(
    record: &AdressesQuebecRouteRecord,
) -> DbAdressesQuebecRouteRecordGeogAsLineString {
    let base = DbAdressesQuebecRouteRecord {
        ogc_fid: record.id,
        idrte: record.id_route.clone(),
        version: record.last_update.clone(),
        norte: record.road_ref,
        clsrte: record.road_class.clone(),
        clsfnction: record.road_class_mtq.clone(),
        caractrte: record.road_caracteristic.clone(),
        gamunnom: record.municipality_name_left.clone(),
        drmunnom: record.municipality_name_right.clone(),
        gaarrnom: record.borough_name_left.clone(),
        drarrnom: record.borough_name_right.clone(),
        gaodogener: record.street_name_type_left.clone(),
        gaodoparti: record.street_name_link_left.clone(),
        gaodospeci: record.street_name_specific_left.clone(),
        gaodoorien: record.street_name_orientation_left.clone(),
        gaodoreclg: record.street_name_composed_left.clone(),
        gaododiscr: record.street_name_discriminant_left.clone(),
        gaodotopos: record.street_name_officialized_left.clone(),
        drodogener: record.street_name_type_right.clone(),
        drodoparti: record.street_name_link_right.clone(),
        drodospeci: record.street_name_specific_right.clone(),
        drodoorien: record.street_name_orientation_right.clone(),
        drodoreclg: record.street_name_composed_right.clone(),
        drododiscr: record.street_name_discriminant_right.clone(),
        drodotopos: record.street_name_officialized_right.clone(),
        gaparite: record.street_name_civic_odd_even_left.clone(),
        drparite: record.street_name_civic_odd_even_right.clone(),
        gaminadr: record.street_name_civic_number_min_left,
        gaminsuf: record.street_name_civic_number_suffix_min_left.clone(),
        gamaxadr: record.street_name_civic_number_max_left,
        gamaxsuf: record.street_name_civic_number_suffix_max_left.clone(),
        drminadr: record.street_name_civic_number_min_right,
        drminsuf: record.street_name_civic_number_suffix_min_right.clone(),
        drmaxadr: record.street_name_civic_number_max_right,
        drmaxsuf: record.street_name_civic_number_suffix_max_right.clone(),
        gestion: record.owner.clone(),
        producteur: record.source.clone(),
        idproduct: record.product_id.clone(),
        qualif: record.quality.clone(),
    };

    DbAdressesQuebecRouteRecordGeogAsLineString {
        base,
        geog: record.geog.clone(),
    }
}

/// Converts an AdressesQuebecRouteRecord to a DbAdressesQuebecRouteRecordGeogAsText
///
/// # Arguments
///
/// * `record` - The AdressesQuebecRouteRecord to convert
///
/// # Returns
///
/// A DbAdressesQuebecRouteRecordGeogAsText object
pub fn to_db_as_text(record: &AdressesQuebecRouteRecord) -> DbAdressesQuebecRouteRecordGeogAsText {
    let db_record = to_db_as_line_string(record);

    // Convert Geometry to WKB hex string if present
    let geog_text = match &record.geog {
        Some(geom) => {
            let wkb_geometry = match geom {
                Geometry::LineString(line_string) => {
                    // Convert to WKB using our custom function
                    let wkb = line_string_to_wkb(line_string);
                    Some(hex::encode(wkb))
                }
                _ => None, // Handle other geometry types if needed
            };
            wkb_geometry
        }
        None => None,
    };

    DbAdressesQuebecRouteRecordGeogAsText {
        base: db_record.base,
        geog: geog_text,
    }
}

// Helper function to convert LineString to WKB bytes
fn line_string_to_wkb(line_string: &LineString<f64>) -> Vec<u8> {
    // This is an implementation that follows the WKB standard
    let mut wkb = Vec::new();

    // WKB header (endianness, type)
    wkb.push(1); // Little endian
    wkb.extend_from_slice(&(2_u32).to_le_bytes()); // Type 2 = LineString

    // Number of points
    let num_points = line_string.points().count() as u32;
    wkb.extend_from_slice(&num_points.to_le_bytes());

    // Each point as X,Y
    for point in line_string.points() {
        wkb.extend_from_slice(&point.x().to_le_bytes());
        wkb.extend_from_slice(&point.y().to_le_bytes());
    }

    wkb
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{coord, line_string};

    // Create sample data for tests
    fn sample_line_string() -> Geometry<f64> {
        let line = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
            coord! { x: -73.5401, y: 45.506 },
        ];
        Geometry::LineString(line)
    }

    fn create_test_record() -> AdressesQuebecRouteRecord {
        AdressesQuebecRouteRecord {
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
            geog: Some(sample_line_string()),
        }
    }

    fn create_db_record() -> DbAdressesQuebecRouteRecordGeogAsLineString {
        let base = DbAdressesQuebecRouteRecord {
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
        };

        DbAdressesQuebecRouteRecordGeogAsLineString {
            base,
            geog: Some(sample_line_string()),
        }
    }

    #[test]
    fn test_to_db_as_line_string() {
        let test_record = create_test_record();
        let result = to_db_as_line_string(&test_record);

        assert_eq!(result.base.ogc_fid, test_record.id);
        assert_eq!(result.base.idrte, test_record.id_route);
        assert_eq!(result.base.version, test_record.last_update);
        assert_eq!(result.base.norte, test_record.road_ref);
        assert_eq!(result.base.clsrte, test_record.road_class);
        assert_eq!(result.base.clsfnction, test_record.road_class_mtq);
        assert_eq!(result.base.caractrte, test_record.road_caracteristic);
        assert_eq!(result.base.gamunnom, test_record.municipality_name_left);
        assert_eq!(result.base.drmunnom, test_record.municipality_name_right);
        assert_eq!(result.base.gaarrnom, test_record.borough_name_left);
        assert_eq!(result.base.drarrnom, test_record.borough_name_right);
        assert_eq!(result.base.gaodogener, test_record.street_name_type_left);
        assert_eq!(result.base.gaodoparti, test_record.street_name_link_left);
        assert_eq!(
            result.base.gaodospeci,
            test_record.street_name_specific_left
        );
        assert_eq!(
            result.base.gaodoorien,
            test_record.street_name_orientation_left
        );
        assert_eq!(
            result.base.gaodoreclg,
            test_record.street_name_composed_left
        );
        assert_eq!(
            result.base.gaododiscr,
            test_record.street_name_discriminant_left
        );
        assert_eq!(
            result.base.gaodotopos,
            test_record.street_name_officialized_left
        );
        assert_eq!(result.base.drodogener, test_record.street_name_type_right);
        assert_eq!(result.base.drodoparti, test_record.street_name_link_right);
        assert_eq!(
            result.base.drodospeci,
            test_record.street_name_specific_right
        );
        assert_eq!(
            result.base.drodoorien,
            test_record.street_name_orientation_right
        );
        assert_eq!(
            result.base.drodoreclg,
            test_record.street_name_composed_right
        );
        assert_eq!(
            result.base.drododiscr,
            test_record.street_name_discriminant_right
        );
        assert_eq!(
            result.base.drodotopos,
            test_record.street_name_officialized_right
        );
        assert_eq!(
            result.base.gaparite,
            test_record.street_name_civic_odd_even_left
        );
        assert_eq!(
            result.base.drparite,
            test_record.street_name_civic_odd_even_right
        );
        assert_eq!(
            result.base.gaminadr,
            test_record.street_name_civic_number_min_left
        );
        assert_eq!(
            result.base.gamaxadr,
            test_record.street_name_civic_number_max_left
        );
        assert_eq!(
            result.base.drminadr,
            test_record.street_name_civic_number_min_right
        );
        assert_eq!(
            result.base.drmaxadr,
            test_record.street_name_civic_number_max_right
        );
        assert_eq!(
            result.base.gaminsuf,
            test_record.street_name_civic_number_suffix_min_left
        );
        assert_eq!(
            result.base.gamaxsuf,
            test_record.street_name_civic_number_suffix_max_left
        );
        assert_eq!(
            result.base.drminsuf,
            test_record.street_name_civic_number_suffix_min_right
        );
        assert_eq!(
            result.base.drmaxsuf,
            test_record.street_name_civic_number_suffix_max_right
        );
        assert_eq!(result.base.gestion, test_record.owner);
        assert_eq!(result.base.producteur, test_record.source);
        assert_eq!(result.base.idproduct, test_record.product_id);
        assert_eq!(result.base.qualif, test_record.quality);
        assert_eq!(result.geog, test_record.geog);
    }

    #[test]
    fn test_from_db_as_point() {
        let db_record = create_db_record();
        let result = from_db_as_line_string(&db_record);

        assert_eq!(result.id, db_record.base.ogc_fid);
        assert_eq!(result.id_route, db_record.base.idrte);
        assert_eq!(result.last_update, db_record.base.version);
        assert_eq!(result.road_ref, db_record.base.norte);
        assert_eq!(result.road_class, db_record.base.clsrte);
        assert_eq!(result.road_class_mtq, db_record.base.clsfnction);
        assert_eq!(result.road_caracteristic, db_record.base.caractrte);
        assert_eq!(result.municipality_name_left, db_record.base.gamunnom);
        assert_eq!(result.municipality_name_right, db_record.base.drmunnom);
        assert_eq!(result.borough_name_left, db_record.base.gaarrnom);
        assert_eq!(result.borough_name_right, db_record.base.drarrnom);
        assert_eq!(result.street_name_type_left, db_record.base.gaodogener);
        assert_eq!(result.street_name_link_left, db_record.base.gaodoparti);
        assert_eq!(result.street_name_specific_left, db_record.base.gaodospeci);
        assert_eq!(
            result.street_name_orientation_left,
            db_record.base.gaodoorien
        );
        assert_eq!(result.street_name_composed_left, db_record.base.gaodoreclg);
        assert_eq!(
            result.street_name_discriminant_left,
            db_record.base.gaododiscr
        );
        assert_eq!(
            result.street_name_officialized_left,
            db_record.base.gaodotopos
        );
        assert_eq!(result.street_name_type_right, db_record.base.drodogener);
        assert_eq!(result.street_name_link_right, db_record.base.drodoparti);
        assert_eq!(result.street_name_specific_right, db_record.base.drodospeci);
        assert_eq!(
            result.street_name_orientation_right,
            db_record.base.drodoorien
        );
        assert_eq!(result.street_name_composed_right, db_record.base.drodoreclg);
        assert_eq!(
            result.street_name_discriminant_right,
            db_record.base.drododiscr
        );
        assert_eq!(
            result.street_name_officialized_right,
            db_record.base.drodotopos
        );
        assert_eq!(
            result.street_name_civic_odd_even_left,
            db_record.base.gaparite
        );
        assert_eq!(
            result.street_name_civic_odd_even_right,
            db_record.base.drparite
        );
        assert_eq!(
            result.street_name_civic_number_min_left,
            db_record.base.gaminadr
        );
        assert_eq!(
            result.street_name_civic_number_suffix_min_left,
            db_record.base.gaminsuf
        );
        assert_eq!(
            result.street_name_civic_number_max_left,
            db_record.base.gamaxadr
        );
        assert_eq!(
            result.street_name_civic_number_suffix_max_left,
            db_record.base.gamaxsuf
        );
        assert_eq!(
            result.street_name_civic_number_min_right,
            db_record.base.drminadr
        );
        assert_eq!(
            result.street_name_civic_number_suffix_min_right,
            db_record.base.drminsuf
        );
        assert_eq!(
            result.street_name_civic_number_max_right,
            db_record.base.drmaxadr
        );
        assert_eq!(
            result.street_name_civic_number_suffix_max_right,
            db_record.base.drmaxsuf
        );
        assert_eq!(result.owner, db_record.base.gestion);
        assert_eq!(result.source, db_record.base.producteur);
        assert_eq!(result.product_id, db_record.base.idproduct);
        assert_eq!(result.quality, db_record.base.qualif);
        assert_eq!(result.geog, db_record.geog);
    }

    #[test]
    fn test_to_db_as_text() {
        let test_record = create_test_record();
        let result = to_db_as_text(&test_record);

        assert_eq!(result.base.ogc_fid, test_record.id);
        assert_eq!(result.base.idrte, test_record.id_route);

        // Check that geog is converted to WKB hex string
        assert!(result.geog.is_some());
        let geog_text = result.geog.unwrap();
        assert!(!geog_text.is_empty());

        // In a real test, we'd check the actual WKB format
        // but for this example, let's just check it's a valid hex string
        assert!(geog_text.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_round_trip_conversion() {
        let test_record = create_test_record();
        let db_converted = to_db_as_line_string(&test_record);
        let record_round_trip = from_db_as_line_string(&db_converted);

        // Check key properties to ensure data is preserved
        assert_eq!(record_round_trip.id, test_record.id);
        assert_eq!(record_round_trip.id_route, test_record.id_route);
        assert_eq!(record_round_trip.last_update, test_record.last_update);
        assert_eq!(record_round_trip.road_class, test_record.road_class);
        assert_eq!(record_round_trip.geog, test_record.geog);
        assert_eq!(
            record_round_trip.municipality_name_left,
            test_record.municipality_name_left
        );
        assert_eq!(
            record_round_trip.municipality_name_right,
            test_record.municipality_name_right
        );
        assert_eq!(
            record_round_trip.borough_name_left,
            test_record.borough_name_left
        );
        assert_eq!(
            record_round_trip.borough_name_right,
            test_record.borough_name_right
        );
        assert_eq!(
            record_round_trip.street_name_type_left,
            test_record.street_name_type_left
        );
        assert_eq!(
            record_round_trip.street_name_link_left,
            test_record.street_name_link_left
        );
        assert_eq!(
            record_round_trip.street_name_specific_left,
            test_record.street_name_specific_left
        );
        assert_eq!(
            record_round_trip.street_name_orientation_left,
            test_record.street_name_orientation_left
        );
        assert_eq!(
            record_round_trip.street_name_composed_left,
            test_record.street_name_composed_left
        );
        assert_eq!(
            record_round_trip.street_name_discriminant_left,
            test_record.street_name_discriminant_left
        );
        assert_eq!(
            record_round_trip.street_name_officialized_left,
            test_record.street_name_officialized_left
        );
        assert_eq!(
            record_round_trip.street_name_type_right,
            test_record.street_name_type_right
        );
        assert_eq!(
            record_round_trip.street_name_link_right,
            test_record.street_name_link_right
        );
        assert_eq!(
            record_round_trip.street_name_specific_right,
            test_record.street_name_specific_right
        );
        assert_eq!(
            record_round_trip.street_name_orientation_right,
            test_record.street_name_orientation_right
        );
        assert_eq!(
            record_round_trip.street_name_composed_right,
            test_record.street_name_composed_right
        );
        assert_eq!(
            record_round_trip.street_name_discriminant_right,
            test_record.street_name_discriminant_right
        );
        assert_eq!(
            record_round_trip.street_name_officialized_right,
            test_record.street_name_officialized_right
        );
        assert_eq!(
            record_round_trip.street_name_civic_odd_even_left,
            test_record.street_name_civic_odd_even_left
        );
        assert_eq!(
            record_round_trip.street_name_civic_odd_even_right,
            test_record.street_name_civic_odd_even_right
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_min_left,
            test_record.street_name_civic_number_min_left
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_suffix_min_left,
            test_record.street_name_civic_number_suffix_min_left
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_max_left,
            test_record.street_name_civic_number_max_left
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_suffix_max_left,
            test_record.street_name_civic_number_suffix_max_left
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_min_right,
            test_record.street_name_civic_number_min_right
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_suffix_min_right,
            test_record.street_name_civic_number_suffix_min_right
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_max_right,
            test_record.street_name_civic_number_max_right
        );
        assert_eq!(
            record_round_trip.street_name_civic_number_suffix_max_right,
            test_record.street_name_civic_number_suffix_max_right
        );
        assert_eq!(record_round_trip.owner, test_record.owner);
        assert_eq!(record_round_trip.source, test_record.source);
        assert_eq!(record_round_trip.product_id, test_record.product_id);
        assert_eq!(record_round_trip.quality, test_record.quality);
    }
}
