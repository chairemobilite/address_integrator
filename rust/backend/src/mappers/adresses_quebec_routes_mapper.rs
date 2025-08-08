//! Mapper for converting between database and application records for Adresses Quebec Routes

use shared::types::adresses_quebec_routes::{
    AdressesQuebecRouteRecord, DbAdressesQuebecRouteRecord,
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
pub fn from_db(db_record: &DbAdressesQuebecRouteRecord) -> AdressesQuebecRouteRecord {
    AdressesQuebecRouteRecord {
        id: db_record.ogc_fid,
        id_route: db_record.idrte.clone(),
        last_update: db_record.version.clone(),
        road_ref: db_record.norte,
        road_class: db_record.clsrte.clone(),
        road_class_mtq: db_record.clsfnction.clone(),
        road_caracteristic: db_record.caractrte.clone(),
        municipality_name_left: db_record.gamunnom.clone(),
        municipality_name_right: db_record.drmunnom.clone(),
        borough_name_left: db_record.gaarrnom.clone(),
        borough_name_right: db_record.drarrnom.clone(),
        street_name_type_left: db_record.gaodogener.clone(),
        street_name_link_left: db_record.gaodoparti.clone(),
        street_name_specific_left: db_record.gaodospeci.clone(),
        street_name_orientation_left: db_record.gaodoorien.clone(),
        street_name_composed_left: db_record.gaodoreclg.clone(),
        street_name_discriminant_left: db_record.gaododiscr.clone(),
        street_name_officialized_left: db_record.gaodotopos.clone(),
        street_name_type_right: db_record.drodogener.clone(),
        street_name_link_right: db_record.drodoparti.clone(),
        street_name_specific_right: db_record.drodospeci.clone(),
        street_name_orientation_right: db_record.drodoorien.clone(),
        street_name_composed_right: db_record.drodoreclg.clone(),
        street_name_discriminant_right: db_record.drododiscr.clone(),
        street_name_officialized_right: db_record.drodotopos.clone(),
        street_name_civic_odd_even_left: db_record.gaparite.clone(),
        street_name_civic_odd_even_right: db_record.drparite.clone(),
        street_name_civic_number_min_left: db_record.gaminadr,
        street_name_civic_number_suffix_min_left: db_record.gaminsuf.clone(),
        street_name_civic_number_max_left: db_record.gamaxadr,
        street_name_civic_number_suffix_max_left: db_record.gamaxsuf.clone(),
        street_name_civic_number_min_right: db_record.drminadr,
        street_name_civic_number_suffix_min_right: db_record.drminsuf.clone(),
        street_name_civic_number_max_right: db_record.drmaxadr,
        street_name_civic_number_suffix_max_right: db_record.drmaxsuf.clone(),
        owner: db_record.gestion.clone(),
        source: db_record.producteur.clone(),
        product_id: db_record.idproduct.clone(),
        quality: db_record.qualif.clone(),
        geog: db_record.geog.clone(),
        street_name_left: db_record.street_name_left.clone(),
        street_name_right: db_record.street_name_right.clone(),
        code_int_left: db_record.code_int_left,
        code_int_right: db_record.code_int_right,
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
pub fn to_db(record: &AdressesQuebecRouteRecord) -> DbAdressesQuebecRouteRecord {
    DbAdressesQuebecRouteRecord {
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
        geog: record.geog.clone(),
        street_name_left: record.street_name_left.clone(),
        street_name_right: record.street_name_right.clone(),
        code_int_left: record.code_int_left,
        code_int_right: record.code_int_right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{coord, line_string};
    use geo_types::LineString;

    // Create sample data for tests
    fn sample_line_string() -> LineString<f64> {
        line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
            coord! { x: -73.5401, y: 45.506 },
        ]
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
            borough_name_right: Some("Vieux-Longueuil".to_string()),
            street_name_type_left: Some("Rue".to_string()),
            street_name_link_left: Some("de".to_string()),
            street_name_specific_left: Some("Sherbrooke".to_string()),
            street_name_orientation_left: Some("Est".to_string()),
            street_name_composed_left: Some("Rue de Sherbrooke Est".to_string()),
            street_name_discriminant_left: Some("Principale".to_string()),
            street_name_officialized_left: Some("O".to_string()),
            street_name_type_right: Some("Rue".to_string()),
            street_name_link_right: Some("de".to_string()),
            street_name_specific_right: Some("Sherbrooke".to_string()),
            street_name_orientation_right: Some("Est".to_string()),
            street_name_composed_right: Some("Rue de Sherbrooke Est".to_string()),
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
            street_name_left: Some("Rue Sherbrooke Est".to_string()),
            street_name_right: Some("Rue Pullman East".to_string()),
            code_int_left: Some(123),
            code_int_right: Some(456),
        }
    }

    fn create_db_record() -> DbAdressesQuebecRouteRecord {
        DbAdressesQuebecRouteRecord {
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
            drarrnom: Some("Vieux-Longueuil".to_string()),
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
            geog: Some(sample_line_string()),
            street_name_left: Some("Rue Sherbrooke Est".to_string()),
            street_name_right: Some("Rue Pullman East".to_string()),
            code_int_left: Some(123),
            code_int_right: Some(456),
        }
    }

    #[test]
    fn test_to_db() {
        let test_record = create_test_record();
        let db_record = to_db(&test_record);

        assert_eq!(db_record.ogc_fid, test_record.id);
        assert_eq!(db_record.idrte, test_record.id_route);
        assert_eq!(db_record.version, test_record.last_update);
        assert_eq!(db_record.norte, test_record.road_ref);
        assert_eq!(db_record.clsrte, test_record.road_class);
        assert_eq!(db_record.clsfnction, test_record.road_class_mtq);
        assert_eq!(db_record.caractrte, test_record.road_caracteristic);
        assert_eq!(db_record.gamunnom, test_record.municipality_name_left);
        assert_eq!(db_record.drmunnom, test_record.municipality_name_right);
        assert_eq!(db_record.gaarrnom, test_record.borough_name_left);
        assert_eq!(db_record.drarrnom, test_record.borough_name_right);
        assert_eq!(db_record.gaodogener, test_record.street_name_type_left);
        assert_eq!(db_record.gaodoparti, test_record.street_name_link_left);
        assert_eq!(db_record.gaodospeci, test_record.street_name_specific_left);
        assert_eq!(
            db_record.gaodoorien,
            test_record.street_name_orientation_left
        );
        assert_eq!(db_record.gaodoreclg, test_record.street_name_composed_left);
        assert_eq!(
            db_record.gaododiscr,
            test_record.street_name_discriminant_left
        );
        assert_eq!(
            db_record.gaodotopos,
            test_record.street_name_officialized_left
        );
        assert_eq!(db_record.drodogener, test_record.street_name_type_right);
        assert_eq!(db_record.drodoparti, test_record.street_name_link_right);
        assert_eq!(db_record.drodospeci, test_record.street_name_specific_right);
        assert_eq!(
            db_record.drodoorien,
            test_record.street_name_orientation_right
        );
        assert_eq!(db_record.drodoreclg, test_record.street_name_composed_right);
        assert_eq!(
            db_record.drododiscr,
            test_record.street_name_discriminant_right
        );
        assert_eq!(
            db_record.drodotopos,
            test_record.street_name_officialized_right
        );
        assert_eq!(
            db_record.gaparite,
            test_record.street_name_civic_odd_even_left
        );
        assert_eq!(
            db_record.drparite,
            test_record.street_name_civic_odd_even_right
        );
        assert_eq!(
            db_record.gaminadr,
            test_record.street_name_civic_number_min_left
        );
        assert_eq!(
            db_record.gaminsuf,
            test_record.street_name_civic_number_suffix_min_left
        );
        assert_eq!(
            db_record.gamaxadr,
            test_record.street_name_civic_number_max_left
        );
        assert_eq!(
            db_record.gamaxsuf,
            test_record.street_name_civic_number_suffix_max_left
        );
        assert_eq!(
            db_record.drminadr,
            test_record.street_name_civic_number_min_right
        );
        assert_eq!(
            db_record.drminsuf,
            test_record.street_name_civic_number_suffix_min_right
        );
        assert_eq!(
            db_record.drmaxadr,
            test_record.street_name_civic_number_max_right
        );
        assert_eq!(
            db_record.drmaxsuf,
            test_record.street_name_civic_number_suffix_max_right
        );
        assert_eq!(db_record.gestion, test_record.owner);
        assert_eq!(db_record.producteur, test_record.source);
        assert_eq!(db_record.idproduct, test_record.product_id);
        assert_eq!(db_record.qualif, test_record.quality);
        assert_eq!(db_record.geog, test_record.geog);
        assert_eq!(db_record.street_name_left, test_record.street_name_left);
        assert_eq!(db_record.street_name_right, test_record.street_name_right);
        assert_eq!(db_record.code_int_left, test_record.code_int_left);
        assert_eq!(db_record.code_int_right, test_record.code_int_right);
    }

    #[test]
    fn test_from_db() {
        let db_record = create_db_record();
        let result = from_db(&db_record);

        assert_eq!(result.id, db_record.ogc_fid);
        assert_eq!(result.id_route, db_record.idrte);
        assert_eq!(result.last_update, db_record.version);
        assert_eq!(result.road_ref, db_record.norte);
        assert_eq!(result.road_class, db_record.clsrte);
        assert_eq!(result.road_class_mtq, db_record.clsfnction);
        assert_eq!(result.road_caracteristic, db_record.caractrte);
        assert_eq!(result.municipality_name_left, db_record.gamunnom);
        assert_eq!(result.municipality_name_right, db_record.drmunnom);
        assert_eq!(result.borough_name_left, db_record.gaarrnom);
        assert_eq!(result.borough_name_right, db_record.drarrnom);
        assert_eq!(result.street_name_type_left, db_record.gaodogener);
        assert_eq!(result.street_name_link_left, db_record.gaodoparti);
        assert_eq!(result.street_name_specific_left, db_record.gaodospeci);
        assert_eq!(result.street_name_orientation_left, db_record.gaodoorien);
        assert_eq!(result.street_name_composed_left, db_record.gaodoreclg);
        assert_eq!(result.street_name_discriminant_left, db_record.gaododiscr);
        assert_eq!(result.street_name_officialized_left, db_record.gaodotopos);
        assert_eq!(result.street_name_type_right, db_record.drodogener);
        assert_eq!(result.street_name_link_right, db_record.drodoparti);
        assert_eq!(result.street_name_specific_right, db_record.drodospeci);
        assert_eq!(result.street_name_orientation_right, db_record.drodoorien);
        assert_eq!(result.street_name_composed_right, db_record.drodoreclg);
        assert_eq!(result.street_name_discriminant_right, db_record.drododiscr);
        assert_eq!(result.street_name_officialized_right, db_record.drodotopos);
        assert_eq!(result.street_name_civic_odd_even_left, db_record.gaparite);
        assert_eq!(result.street_name_civic_odd_even_right, db_record.drparite);
        assert_eq!(result.street_name_civic_number_min_left, db_record.gaminadr);
        assert_eq!(
            result.street_name_civic_number_suffix_min_left,
            db_record.gaminsuf
        );
        assert_eq!(result.street_name_civic_number_max_left, db_record.gamaxadr);
        assert_eq!(
            result.street_name_civic_number_suffix_max_left,
            db_record.gamaxsuf
        );
        assert_eq!(
            result.street_name_civic_number_min_right,
            db_record.drminadr
        );
        assert_eq!(
            result.street_name_civic_number_suffix_min_right,
            db_record.drminsuf
        );
        assert_eq!(
            result.street_name_civic_number_max_right,
            db_record.drmaxadr
        );
        assert_eq!(
            result.street_name_civic_number_suffix_max_right,
            db_record.drmaxsuf
        );
        assert_eq!(result.owner, db_record.gestion);
        assert_eq!(result.source, db_record.producteur);
        assert_eq!(result.product_id, db_record.idproduct);
        assert_eq!(result.quality, db_record.qualif);
        assert_eq!(result.geog, db_record.geog);
        assert_eq!(result.street_name_left, db_record.street_name_left);
        assert_eq!(result.street_name_right, db_record.street_name_right);
        assert_eq!(result.code_int_left, db_record.code_int_left);
        assert_eq!(result.code_int_right, db_record.code_int_right);
    }

    #[test]
    fn test_round_trip_conversion() {
        let original = create_test_record();
        let db_record = to_db(&original);
        let result = from_db(&db_record);

        assert_eq!(result.id, original.id);
        assert_eq!(result.id_route, original.id_route);
        assert_eq!(result.geog, original.geog);
        // Additional assertions for other fields can be added as needed
    }
}
