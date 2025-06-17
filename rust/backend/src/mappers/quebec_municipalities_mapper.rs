//! Mapper for converting between CSV and database records for Quebec Municipalities

use shared::types::quebec_municipalities::{
    BoroughCsvRecord, DbBoroughRecord, DbMrcRecord, DbMunicipalityRecord, MrcCsvRecord,
    MunicipalityCsvRecord,
};

/// Maps a municipality CSV record to a database record
/// Collects all councillors into a Vec<String> array
pub fn municipality_csv_to_db(csv_record: &MunicipalityCsvRecord) -> DbMunicipalityRecord {
    // Collect all councillors into a vector
    let councillors = collect_municipality_councillors(csv_record);
    let councillors_array = if councillors.is_empty() {
        None
    } else {
        Some(councillors)
    };

    // Try to parse code as integer
    let code_int = csv_record.code.parse::<i32>().ok();

    DbMunicipalityRecord {
        id: None, // Auto-generated
        code: csv_record.code.clone(),
        code_int,
        name: csv_record.name.clone(),
        physical_address_line1: csv_record.physical_address_line1.clone(),
        physical_address_line2: csv_record.physical_address_line2.clone(),
        postal_address_line1: csv_record.postal_address_line1.clone(),
        postal_address_line2: csv_record.postal_address_line2.clone(),
        postal_code: csv_record.postal_code.clone(),
        email: csv_record.email.clone(),
        website: csv_record.website.clone(),
        phone: csv_record.phone.clone(),
        fax: csv_record.fax.clone(),
        designation_code: csv_record.designation_code.clone(),
        designation: csv_record.designation.clone(),
        demonym: csv_record.demonym.clone(),
        administrative_region: csv_record.administrative_region.clone(),
        census_division: csv_record.census_division.clone(),
        mrc: csv_record.mrc.clone(),
        mrc_id: None, // Will be set by import process based on MRC lookup
        regional_administration: csv_record.regional_administration.clone(),
        outside_aboriginal_mrc: csv_record.outside_aboriginal_mrc.clone(),
        constitution_date: csv_record.constitution_date.clone(),
        regime_change_date: csv_record.regime_change_date.clone(),
        area_km2: csv_record.area_km2,
        decreed_population: csv_record.decreed_population,
        next_election_date: csv_record.next_election_date.clone(),
        election_type: csv_record.election_type.clone(),
        election_type_description: csv_record.election_type_description.clone(),
        election_mode: csv_record.election_mode.clone(),
        election_mode_description: csv_record.election_mode_description.clone(),
        territorial_division: csv_record.territorial_division.clone(),
        metropolitan_community: csv_record.metropolitan_community.clone(),
        constituencies: csv_record.constituencies.clone(),
        terrestrial_area: csv_record.terrestrial_area,
        mayor: csv_record.mayor.clone(),
        councillors: councillors_array,
        director_general: csv_record.director_general.clone(),
        public_security_director: csv_record.public_security_director.clone(),
        treasurer: csv_record.treasurer.clone(),
        clerk: csv_record.clerk.clone(),
        secretary_treasurer: csv_record.secretary_treasurer.clone(),
        police_director: csv_record.police_director.clone(),
        fire_director: csv_record.fire_director.clone(),
        recreation_director: csv_record.recreation_director.clone(),
        public_works_director: csv_record.public_works_director.clone(),
        emergency_coordinator: csv_record.emergency_coordinator.clone(),
        urban_planning_manager: csv_record.urban_planning_manager.clone(),
        communications_director: csv_record.communications_director.clone(),
        permits_manager: csv_record.permits_manager.clone(),
        building_inspector: csv_record.building_inspector.clone(),
        geog: None, // Geographic data is imported separately from spatial files (e.g., shapefiles)
        created_at: None, // Set by database
        updated_at: None, // Set by database
    }
}

/// Collects all non-empty councillor names from a municipality CSV record
/// This function handles all CON1-CON20 fields
fn collect_municipality_councillors(csv_record: &MunicipalityCsvRecord) -> Vec<String> {
    let mut councillors = Vec::new();

    // Helper function to add councillor if present and non-empty
    let add_councillor = |councillors: &mut Vec<String>, councillor_opt: &Option<String>| {
        if let Some(ref councillor) = councillor_opt {
            if !councillor.trim().is_empty() {
                councillors.push(councillor.clone());
            }
        }
    };

    // Add all councillors CON1-CON20
    add_councillor(&mut councillors, &csv_record.councillor_01);
    add_councillor(&mut councillors, &csv_record.councillor_02);
    add_councillor(&mut councillors, &csv_record.councillor_03);
    add_councillor(&mut councillors, &csv_record.councillor_04);
    add_councillor(&mut councillors, &csv_record.councillor_05);
    add_councillor(&mut councillors, &csv_record.councillor_06);
    add_councillor(&mut councillors, &csv_record.councillor_07);
    add_councillor(&mut councillors, &csv_record.councillor_08);
    add_councillor(&mut councillors, &csv_record.councillor_09);
    add_councillor(&mut councillors, &csv_record.councillor_10);
    add_councillor(&mut councillors, &csv_record.councillor_11);
    add_councillor(&mut councillors, &csv_record.councillor_12);
    add_councillor(&mut councillors, &csv_record.councillor_13);
    add_councillor(&mut councillors, &csv_record.councillor_14);
    add_councillor(&mut councillors, &csv_record.councillor_15);
    add_councillor(&mut councillors, &csv_record.councillor_16);
    add_councillor(&mut councillors, &csv_record.councillor_17);
    add_councillor(&mut councillors, &csv_record.councillor_18);
    add_councillor(&mut councillors, &csv_record.councillor_19);
    add_councillor(&mut councillors, &csv_record.councillor_20);

    councillors
}

/// Maps an MRC CSV record to a database record
pub fn mrc_csv_to_db(csv_record: &MrcCsvRecord) -> DbMrcRecord {
    DbMrcRecord {
        id: None, // Auto-generated
        code: csv_record.code.clone(),
        name: csv_record.name.clone(),
        physical_address_line1: csv_record.physical_address_line1.clone(),
        physical_address_line2: csv_record.physical_address_line2.clone(),
        postal_address_line1: csv_record.postal_address_line1.clone(),
        postal_address_line2: csv_record.postal_address_line2.clone(),
        postal_code: csv_record.postal_code.clone(),
        phone: csv_record.phone.clone(),
        fax: csv_record.fax.clone(),
        email: csv_record.email.clone(),
        website: csv_record.website.clone(),
        constitution_date: csv_record.constitution_date.clone(),
        population: csv_record.population,
        region: csv_record.region.clone(),
        designation_code: csv_record.designation_code.clone(),
        designation_description: csv_record.designation_description.clone(),
        total_area: csv_record.total_area,
        terrestrial_area: csv_record.terrestrial_area,
        president: csv_record.president.clone(),
        prefect: csv_record.prefect.clone(),
        treasurer: csv_record.treasurer.clone(),
        secretary_treasurer: csv_record.secretary_treasurer.clone(),
        planning_manager: csv_record.planning_manager.clone(),
        urban_planning_manager: csv_record.urban_planning_manager.clone(),
        geog: None, // Geographic data is imported separately from spatial files (e.g., shapefiles)
        created_at: None, // Set by database
        updated_at: None, // Set by database
    }
}

/// Maps an borough CSV record to a database record
/// Collects all councillors into a Vec<String> array
pub fn borough_csv_to_db(csv_record: &BoroughCsvRecord) -> DbBoroughRecord {
    // Collect all councillors into a vector
    let councillors = collect_borough_councillors(csv_record);
    let councillors_array = if councillors.is_empty() {
        None
    } else {
        Some(councillors)
    };

    DbBoroughRecord {
        id: None, // Auto-generated
        code: csv_record.code.clone(),
        name: csv_record.name.clone(),
        municipality_name: csv_record.municipality_name.clone(),
        municipality_code: csv_record.municipality_code.clone(),
        municipality_id: None, // Will be set by import process based on Municipality lookup
        physical_address_line1: csv_record.physical_address_line1.clone(),
        physical_address_line2: csv_record.physical_address_line2.clone(),
        postal_address_line1: csv_record.postal_address_line1.clone(),
        postal_address_line2: csv_record.postal_address_line2.clone(),
        postal_code: csv_record.postal_code.clone(),
        phone: csv_record.phone.clone(),
        fax: csv_record.fax.clone(),
        email: csv_record.email.clone(),
        region: csv_record.region.clone(),
        mrc: csv_record.mrc.clone(),
        outside_aboriginal_mrc: csv_record.outside_aboriginal_mrc.clone(),
        metropolitan_community: csv_record.metropolitan_community.clone(),
        demonym: csv_record.demonym.clone(),
        website: csv_record.website.clone(),
        constitution_date: csv_record.constitution_date.clone(),
        election_date: csv_record.election_date.clone(),
        president: csv_record.president.clone(),
        director: csv_record.director.clone(),
        councillors: councillors_array,
        geog: None, // Geographic data is imported separately from spatial files (e.g., shapefiles)
        created_at: None, // Set by database
        updated_at: None, // Set by database
    }
}

/// Collects all non-empty councillor names from an borough CSV record
/// This function handles CON01-CON20 fields
fn collect_borough_councillors(csv_record: &BoroughCsvRecord) -> Vec<String> {
    let mut councillors = Vec::new();

    // Helper function to add councillor if present and non-empty
    let add_councillor = |councillors: &mut Vec<String>, councillor_opt: &Option<String>| {
        if let Some(ref councillor) = councillor_opt {
            if !councillor.trim().is_empty() {
                councillors.push(councillor.clone());
            }
        }
    };

    // Add all councillors CON01-CON20
    add_councillor(&mut councillors, &csv_record.councillor_01);
    add_councillor(&mut councillors, &csv_record.councillor_02);
    add_councillor(&mut councillors, &csv_record.councillor_03);
    add_councillor(&mut councillors, &csv_record.councillor_04);
    add_councillor(&mut councillors, &csv_record.councillor_05);
    add_councillor(&mut councillors, &csv_record.councillor_06);
    add_councillor(&mut councillors, &csv_record.councillor_07);
    add_councillor(&mut councillors, &csv_record.councillor_08);
    add_councillor(&mut councillors, &csv_record.councillor_09);
    add_councillor(&mut councillors, &csv_record.councillor_10);
    add_councillor(&mut councillors, &csv_record.councillor_11);
    add_councillor(&mut councillors, &csv_record.councillor_12);
    add_councillor(&mut councillors, &csv_record.councillor_13);
    add_councillor(&mut councillors, &csv_record.councillor_14);
    add_councillor(&mut councillors, &csv_record.councillor_15);
    add_councillor(&mut councillors, &csv_record.councillor_16);
    add_councillor(&mut councillors, &csv_record.councillor_17);
    add_councillor(&mut councillors, &csv_record.councillor_18);
    add_councillor(&mut councillors, &csv_record.councillor_19);
    add_councillor(&mut councillors, &csv_record.councillor_20);

    councillors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_municipality_csv_to_db() {
        let csv_record = MunicipalityCsvRecord {
            code: "12345".to_string(),
            name: "Ville-Test-Example".to_string(),
            physical_address_line1: Some("123, rue Test-Example".to_string()),
            physical_address_line2: None,
            postal_address_line1: Some("123, rue Test-Example".to_string()),
            postal_address_line2: None,
            postal_code: Some("T0T0T0".to_string()),
            email: Some("info@test-municipality.example".to_string()),
            website: Some("www.test-municipality.example".to_string()),
            phone: Some("555-TEST-001".to_string()),
            fax: Some("555-TEST-002".to_string()),
            designation_code: Some("V".to_string()),
            designation: Some("Ville".to_string()),
            demonym: Some("Test-Citoyens".to_string()),
            administrative_region: Some("Region-Test-Example (06)".to_string()),
            census_division: Some("Division-Test-Demo (66)".to_string()),
            mrc: Some("MRC-Test-Fictional (661)".to_string()),
            regional_administration: None,
            outside_aboriginal_mrc: None,
            constitution_date: Some("2002-01-01".to_string()),
            regime_change_date: None,
            area_km2: Some(365.13),
            decreed_population: Some(1762949),
            next_election_date: Some("2025-11-02".to_string()),
            election_type: Some("GEN".to_string()),
            election_type_description: Some("Élection générale".to_string()),
            election_mode: Some("SCRU".to_string()),
            election_mode_description: Some("Scrutin".to_string()),
            territorial_division: Some("Agglomération-Test".to_string()),
            metropolitan_community: Some("Community-Test-Example".to_string()),
            constituencies: Some("District-Test-1, District-Test-2".to_string()),
            terrestrial_area: Some(365.13),
            mayor: Some("Patricia Test-Mayor".to_string()),
            councillor_01: Some("Jean Test".to_string()),
            councillor_02: Some("Marie Example".to_string()),
            councillor_03: Some("Pierre Demo".to_string()),
            councillor_04: Some("Anne Sample".to_string()),
            councillor_05: Some("Louis Fictional".to_string()),
            councillor_06: None,
            councillor_07: None,
            councillor_08: None,
            councillor_09: None,
            councillor_10: None,
            councillor_11: None,
            councillor_12: None,
            councillor_13: None,
            councillor_14: None,
            councillor_15: None,
            councillor_16: None,
            councillor_17: None,
            councillor_18: None,
            councillor_19: None,
            councillor_20: None,
            director_general: Some("Robert Testeur".to_string()),
            public_security_director: Some("Claude Exemple".to_string()),
            treasurer: Some("Michel Démo".to_string()),
            clerk: Some("Diane Fictive".to_string()),
            secretary_treasurer: None,
            police_director: Some("François Test".to_string()),
            fire_director: Some("Nicole Demo".to_string()),
            recreation_director: Some("Sylvie Exemple".to_string()),
            public_works_director: Some("André Sample".to_string()),
            emergency_coordinator: Some("Lucie Fictive".to_string()),
            urban_planning_manager: Some("Paul Testeur".to_string()),
            communications_director: Some("Chantal Démo".to_string()),
            permits_manager: Some("Bernard Exemple".to_string()),
            building_inspector: Some("Suzanne Test".to_string()),
            not_used: None,
        };

        let db_record = municipality_csv_to_db(&csv_record);

        assert_eq!(db_record.code, "12345");
        assert_eq!(db_record.name, "Ville-Test-Example");
        assert_eq!(db_record.postal_code, Some("T0T0T0".to_string()));
        assert_eq!(db_record.mayor, Some("Patricia Test-Mayor".to_string()));

        // Check that councillors are properly collected as Vec<String>
        assert!(db_record.councillors.is_some());
        let councillors = db_record.councillors.unwrap();
        assert_eq!(councillors.len(), 5);
        assert!(councillors.contains(&"Jean Test".to_string()));
    }

    #[test]
    fn test_mrc_csv_to_db() {
        let csv_record = MrcCsvRecord {
            code: "01".to_string(),
            name: "MRC-Test-Example".to_string(),
            physical_address_line1: Some("456, avenue Test-Demo".to_string()),
            physical_address_line2: None,
            postal_address_line1: Some("456, avenue Test-Demo".to_string()),
            postal_address_line2: None,
            postal_code: Some("T1T1T1".to_string()),
            phone: Some("555-TEST-MRC".to_string()),
            fax: Some("555-TEST-FAX".to_string()),
            email: Some("info@test-mrc.example".to_string()),
            website: Some("www.test-mrc.example".to_string()),
            constitution_date: Some("1982-01-01".to_string()),
            population: Some(200000),
            region: Some("Region-Test-Demo (01)".to_string()),
            designation_code: Some("MRC".to_string()),
            designation_description: Some("Municipalité régionale de comté".to_string()),
            total_area: Some(22185.46),
            terrestrial_area: Some(22185.46),
            president: Some("Pierre Exemple".to_string()),
            prefect: Some("Pierre Exemple".to_string()),
            treasurer: Some("Marie Test".to_string()),
            secretary_treasurer: Some("Marie Test".to_string()),
            planning_manager: Some("Jean Demo".to_string()),
            urban_planning_manager: Some("Jean Demo".to_string()),
        };

        let db_record = mrc_csv_to_db(&csv_record);

        assert_eq!(db_record.code, "01");
        assert_eq!(db_record.name, "MRC-Test-Example");
        assert_eq!(db_record.postal_code, Some("T1T1T1".to_string()));
        assert_eq!(db_record.president, Some("Pierre Exemple".to_string()));
        assert_eq!(db_record.population, Some(200000));
    }

    #[test]
    fn test_borough_csv_to_db() {
        let csv_record = BoroughCsvRecord {
            code: "1234567890".to_string(),
            name: "Borough-Test-Example".to_string(),
            municipality_name: Some("Ville-Test-Example".to_string()),
            municipality_code: Some("12345".to_string()),
            physical_address_line1: Some("789, boulevard Test-Borough".to_string()),
            physical_address_line2: None,
            postal_address_line1: Some("789, boulevard Test-Borough".to_string()),
            postal_address_line2: None,
            postal_code: Some("T2T2T2".to_string()),
            phone: Some("555-TEST-ARR".to_string()),
            fax: Some("555-TEST-FAX".to_string()),
            email: Some("contact@test-borough.example".to_string()),
            region: Some("Region-Test-Example (06)".to_string()),
            mrc: Some("MRC-Test-Fictional (661)".to_string()),
            outside_aboriginal_mrc: None,
            metropolitan_community: Some("Community-Test-Example".to_string()),
            demonym: Some("Test-Residents".to_string()),
            website: Some("www.test-borough.example".to_string()),
            constitution_date: Some("2002-01-01".to_string()),
            election_date: Some("2025-11-02".to_string()),
            president: Some("Martin Testeur".to_string()),
            director: Some("Sylvie Exemple".to_string()),
            councillor_01: Some("Luc Test".to_string()),
            councillor_02: Some("Sophie Demo".to_string()),
            councillor_03: Some("Michel Exemple".to_string()),
            councillor_04: Some("Claire Sample".to_string()),
            councillor_05: Some("André Fictif".to_string()),
            councillor_06: None,
            councillor_07: None,
            councillor_08: None,
            councillor_09: None,
            councillor_10: None,
            councillor_11: None,
            councillor_12: None,
            councillor_13: None,
            councillor_14: None,
            councillor_15: None,
            councillor_16: None,
            councillor_17: None,
            councillor_18: None,
            councillor_19: None,
            councillor_20: None,
        };

        let db_record = borough_csv_to_db(&csv_record);

        assert_eq!(db_record.code, "1234567890");
        assert_eq!(db_record.name, "Borough-Test-Example");
        assert_eq!(db_record.municipality_code, Some("12345".to_string()));
        assert_eq!(db_record.president, Some("Martin Testeur".to_string()));

        // Check that councillors are properly collected as Vec<String>
        assert!(db_record.councillors.is_some());
        let councillors = db_record.councillors.unwrap();
        assert_eq!(councillors.len(), 5);
        assert!(councillors.contains(&"Luc Test".to_string()));
    }

    #[test]
    fn test_collect_councillors_with_empty_fields() {
        let csv_record = MunicipalityCsvRecord {
            code: "12345".to_string(),
            name: "Test Municipality".to_string(),
            councillor_01: Some("John Doe".to_string()),
            councillor_02: Some("".to_string()),   // Empty
            councillor_03: Some("  ".to_string()), // Whitespace only
            councillor_04: Some("Jane Smith".to_string()),
            councillor_05: None, // None
            councillor_06: None,
            councillor_07: None,
            councillor_08: None,
            councillor_09: None,
            councillor_10: None,
            councillor_11: None,
            councillor_12: None,
            councillor_13: None,
            councillor_14: None,
            councillor_15: None,
            councillor_16: None,
            councillor_17: None,
            councillor_18: None,
            councillor_19: None,
            councillor_20: None,
            physical_address_line1: None,
            physical_address_line2: None,
            postal_address_line1: None,
            postal_address_line2: None,
            postal_code: None,
            email: None,
            website: None,
            phone: None,
            fax: None,
            designation_code: None,
            designation: None,
            demonym: None,
            administrative_region: None,
            census_division: None,
            mrc: None,
            regional_administration: None,
            outside_aboriginal_mrc: None,
            constitution_date: None,
            regime_change_date: None,
            area_km2: None,
            decreed_population: None,
            next_election_date: None,
            election_type: None,
            election_type_description: None,
            election_mode: None,
            election_mode_description: None,
            territorial_division: None,
            metropolitan_community: None,
            constituencies: None,
            terrestrial_area: None,
            mayor: None,
            director_general: None,
            public_security_director: None,
            treasurer: None,
            clerk: None,
            secretary_treasurer: None,
            police_director: None,
            fire_director: None,
            recreation_director: None,
            public_works_director: None,
            emergency_coordinator: None,
            urban_planning_manager: None,
            communications_director: None,
            permits_manager: None,
            building_inspector: None,
            not_used: None,
        };

        let councillors = collect_municipality_councillors(&csv_record);

        // Only non-empty councillors should be collected
        assert_eq!(councillors.len(), 2);
        assert!(councillors.contains(&"John Doe".to_string()));
        assert!(councillors.contains(&"Jane Smith".to_string()));
    }
}
