//! Mapper for converting between database and application records for Quebec Odonyms

use shared::types::quebec_odonyms::{
    DbDesofficializedOdonymRecord, DbOfficialOdonymRecord, DesofficializedOdonymCsvRecord,
    OfficialOdonymCsvRecord,
};

/// Converts a CSV record to a database record for official odonyms
///
/// # Arguments
///
/// * `csv_record` - The CSV record from the official odonyms file
///
/// # Returns
///
/// A database record ready to be inserted
pub fn csv_official_to_db(csv_record: &OfficialOdonymCsvRecord) -> DbOfficialOdonymRecord {
    DbOfficialOdonymRecord {
        id: csv_record.id,
        name: csv_record.name.clone(),
        mtq_number: csv_record.mtq_number.clone(),
        entity_type: csv_record.entity_type.clone(),
        code_int: csv_record.code_int,
        municipality: csv_record.municipality.clone(),
        designation: csv_record.designation.clone(),
        code_int_before_merger: csv_record.code_int_before_merger,
        municipality_before_merger: csv_record.municipality_before_merger.clone(),
        designation_before_merger: csv_record.designation_before_merger.clone(),
        decision_date: csv_record.decision_date.clone(),
        publication_date: csv_record.publication_date.clone(),
        linguistic_origin: csv_record.linguistic_origin.clone(),
        specific_part: csv_record.specific_part.clone(),
        generic_part: csv_record.generic_part.clone(),
        gender: csv_record.gender.clone(),
        created_at: None,
        updated_at: None,
    }
}

/// Converts a CSV record to a database record for desofficialized odonyms
///
/// # Arguments
///
/// * `csv_record` - The CSV record from the desofficialized odonyms file
///
/// # Returns
///
/// A database record ready to be inserted
pub fn csv_desofficialized_to_db(
    csv_record: &DesofficializedOdonymCsvRecord,
) -> DbDesofficializedOdonymRecord {
    DbDesofficializedOdonymRecord {
        id: None, // Let the database auto-generate the ID
        original_id: csv_record.original_id,
        former_official_name: csv_record.former_official_name.clone(),
        official_name_id: csv_record.official_name_id,
        official_name: csv_record.official_name.clone(),
        entity_type: csv_record.entity_type.clone(),
        code_int: csv_record.code_int,
        municipality: csv_record.municipality.clone(),
        designation: csv_record.designation.clone(),
        code_int_before_merger: csv_record.code_int_before_merger,
        municipality_before_merger: csv_record.municipality_before_merger.clone(),
        designation_before_merger: csv_record.designation_before_merger.clone(),
        decision_date: csv_record.decision_date.clone(),
        linguistic_origin: csv_record.linguistic_origin.clone(),
        specific_part: csv_record.specific_part.clone(),
        generic_part: csv_record.generic_part.clone(),
        gender: csv_record.gender.clone(),
        created_at: None,
        updated_at: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csv_official_to_db() {
        let csv_record = OfficialOdonymCsvRecord {
            id: 12345,
            name: "Rue Sherbrooke".to_string(),
            mtq_number: Some("MTQ-123".to_string()),
            entity_type: "Voie de communication".to_string(),
            code_int: 12345,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            code_int_before_merger: Some(65535),
            municipality_before_merger: Some("Ville-Marie".to_string()),
            designation_before_merger: Some("Borough".to_string()),
            decision_date: "2022-12-01".to_string(),
            publication_date: "2023-01-15".to_string(),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Sherbrooke".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: Some("F".to_string()),
        };

        let db_record = csv_official_to_db(&csv_record);

        assert_eq!(db_record.id, 12345);
        assert_eq!(db_record.name, "Rue Sherbrooke");
        assert_eq!(db_record.mtq_number, Some("MTQ-123".to_string()));
        assert_eq!(db_record.entity_type, "Voie de communication");
        assert_eq!(db_record.code_int, 12345);
        assert_eq!(db_record.municipality, "Montréal");
        assert_eq!(db_record.decision_date, "2022-12-01");
        assert_eq!(db_record.publication_date, "2023-01-15");
    }

    #[test]
    fn test_csv_desofficialized_to_db() {
        let csv_record = DesofficializedOdonymCsvRecord {
            original_id: 456,
            former_official_name: "Rue Dorchester".to_string(),
            official_name_id: Some(12345),
            official_name: Some("Rue Sherbrooke".to_string()),
            entity_type: "Voie de communication".to_string(),
            code_int: 12345,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            code_int_before_merger: Some(65535),
            municipality_before_merger: Some("Ville-Marie".to_string()),
            designation_before_merger: Some("Borough".to_string()),
            decision_date: "2022-12-01".to_string(),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Dorchester".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: Some("F".to_string()),
        };

        let db_record = csv_desofficialized_to_db(&csv_record);

        assert_eq!(db_record.id, None); // Should be None as it's auto-generated
        assert_eq!(db_record.original_id, 456);
        assert_eq!(db_record.former_official_name, "Rue Dorchester");
        assert_eq!(db_record.official_name_id, Some(12345));
        assert_eq!(db_record.official_name, Some("Rue Sherbrooke".to_string()));
        assert_eq!(db_record.entity_type, "Voie de communication");
        assert_eq!(db_record.code_int, 12345);
        assert_eq!(db_record.municipality, "Montréal");
        assert_eq!(db_record.decision_date, "2022-12-01");
    }
}
