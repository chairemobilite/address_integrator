//! Mapper for converting between database and application records for Quebec Odonyms

use shared::types::quebec_odonyms::{
    BaseOdonymFields, DbDesofficializedOdonymRecord, DbOfficialOdonymRecord,
    DesofficializedOdonymCsvRecord, DesofficializedOdonymRecord, OfficialOdonymCsvRecord,
    OfficialOdonymRecord,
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
        geographic_code: csv_record.geographic_code,
        municipality: csv_record.municipality.clone(),
        designation: csv_record.designation.clone(),
        geographic_code_before_merger: csv_record.geographic_code_before_merger,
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
        geographic_code: csv_record.geographic_code,
        municipality: csv_record.municipality.clone(),
        designation: csv_record.designation.clone(),
        geographic_code_before_merger: csv_record.geographic_code_before_merger,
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

/// Maps a database record to an application record for official odonyms
///
/// # Arguments
///
/// * `db_record` - The database record for an official odonym
///
/// # Returns
///
/// An application record with more structured fields
pub fn from_db_official(db_record: &DbOfficialOdonymRecord) -> OfficialOdonymRecord {
    OfficialOdonymRecord {
        id: db_record.id,
        name: db_record.name.clone(),
        mtq_number: db_record.mtq_number.clone(),
        publication_date: db_record.publication_date.clone(),
        base: BaseOdonymFields {
            entity_type: db_record.entity_type.clone(),
            geographic_code: db_record.geographic_code,
            municipality: db_record.municipality.clone(),
            designation: db_record.designation.clone(),
            geographic_code_before_merger: db_record.geographic_code_before_merger,
            municipality_before_merger: db_record.municipality_before_merger.clone(),
            designation_before_merger: db_record.designation_before_merger.clone(),
            decision_date: db_record.decision_date.clone(),
            linguistic_origin: db_record.linguistic_origin.clone(),
            specific_part: db_record.specific_part.clone(),
            generic_part: db_record.generic_part.clone(),
            gender: db_record.gender.clone(),
        },
    }
}

/// Maps a database record to an application record for desofficialized odonyms
///
/// # Arguments
///
/// * `db_record` - The database record for a desofficialized odonym
///
/// # Returns
///
/// An application record with more structured fields
pub fn from_db_desofficialized(
    db_record: &DbDesofficializedOdonymRecord,
) -> DesofficializedOdonymRecord {
    DesofficializedOdonymRecord {
        id: db_record.id,
        original_id: db_record.original_id,
        former_official_name: db_record.former_official_name.clone(),
        official_name_id: db_record.official_name_id,
        official_name: db_record.official_name.clone(),
        base: BaseOdonymFields {
            entity_type: db_record.entity_type.clone(),
            geographic_code: db_record.geographic_code,
            municipality: db_record.municipality.clone(),
            designation: db_record.designation.clone(),
            geographic_code_before_merger: db_record.geographic_code_before_merger,
            municipality_before_merger: db_record.municipality_before_merger.clone(),
            designation_before_merger: db_record.designation_before_merger.clone(),
            decision_date: db_record.decision_date.clone(),
            linguistic_origin: db_record.linguistic_origin.clone(),
            specific_part: db_record.specific_part.clone(),
            generic_part: db_record.generic_part.clone(),
            gender: db_record.gender.clone(),
        },
    }
}

/// Maps an application record to a database record for official odonyms
///
/// # Arguments
///
/// * `record` - The application record with structured fields
///
/// # Returns
///
/// A database record ready for storage
pub fn official_to_db(record: &OfficialOdonymRecord) -> DbOfficialOdonymRecord {
    DbOfficialOdonymRecord {
        id: record.id,
        name: record.name.clone(),
        mtq_number: record.mtq_number.clone(),
        entity_type: record.base.entity_type.clone(),
        geographic_code: record.base.geographic_code,
        municipality: record.base.municipality.clone(),
        designation: record.base.designation.clone(),
        geographic_code_before_merger: record.base.geographic_code_before_merger,
        municipality_before_merger: record.base.municipality_before_merger.clone(),
        designation_before_merger: record.base.designation_before_merger.clone(),
        decision_date: record.base.decision_date.clone(),
        publication_date: record.publication_date.clone(),
        linguistic_origin: record.base.linguistic_origin.clone(),
        specific_part: record.base.specific_part.clone(),
        generic_part: record.base.generic_part.clone(),
        gender: record.base.gender.clone(),
        created_at: None,
        updated_at: None,
    }
}

/// Maps an application record to a database record for desofficialized odonyms
///
/// # Arguments
///
/// * `record` - The application record with structured fields
///
/// # Returns
///
/// A database record ready for storage
pub fn desofficialized_to_db(
    record: &DesofficializedOdonymRecord,
) -> DbDesofficializedOdonymRecord {
    DbDesofficializedOdonymRecord {
        id: record.id,
        original_id: record.original_id,
        former_official_name: record.former_official_name.clone(),
        official_name_id: record.official_name_id,
        official_name: record.official_name.clone(),
        entity_type: record.base.entity_type.clone(),
        geographic_code: record.base.geographic_code,
        municipality: record.base.municipality.clone(),
        designation: record.base.designation.clone(),
        geographic_code_before_merger: record.base.geographic_code_before_merger,
        municipality_before_merger: record.base.municipality_before_merger.clone(),
        designation_before_merger: record.base.designation_before_merger.clone(),
        decision_date: record.base.decision_date.clone(),
        linguistic_origin: record.base.linguistic_origin.clone(),
        specific_part: record.base.specific_part.clone(),
        generic_part: record.base.generic_part.clone(),
        gender: record.base.gender.clone(),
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
            geographic_code: 66023,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: Some(65535),
            municipality_before_merger: Some("Ville-Marie".to_string()),
            designation_before_merger: Some("Arrondissement".to_string()),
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
        assert_eq!(db_record.geographic_code, 66023);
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
            geographic_code: 66023,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: Some(65535),
            municipality_before_merger: Some("Ville-Marie".to_string()),
            designation_before_merger: Some("Arrondissement".to_string()),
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
        assert_eq!(db_record.geographic_code, 66023);
        assert_eq!(db_record.municipality, "Montréal");
        assert_eq!(db_record.decision_date, "2022-12-01");
    }

    #[test]
    fn test_from_db_official() {
        let db_record = DbOfficialOdonymRecord {
            id: 12345,
            name: "Rue Sherbrooke".to_string(),
            mtq_number: Some("MTQ-123".to_string()),
            entity_type: "Voie de communication".to_string(),
            geographic_code: 66023,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: Some(65535),
            municipality_before_merger: Some("Ville-Marie".to_string()),
            designation_before_merger: Some("Arrondissement".to_string()),
            decision_date: "2022-12-01".to_string(),
            publication_date: "2023-01-15".to_string(),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Sherbrooke".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: Some("F".to_string()),
            created_at: Some("2023-02-01T00:00:00Z".to_string()),
            updated_at: Some("2023-02-15T00:00:00Z".to_string()),
        };

        let record = from_db_official(&db_record);

        assert_eq!(record.id, 12345);
        assert_eq!(record.name, "Rue Sherbrooke");
        assert_eq!(record.mtq_number, Some("MTQ-123".to_string()));
        assert_eq!(record.publication_date, "2023-01-15");
        assert_eq!(record.base.entity_type, "Voie de communication");
        assert_eq!(record.base.geographic_code, 66023);
        assert_eq!(record.base.municipality, "Montréal");
        assert_eq!(record.base.decision_date, "2022-12-01");
    }

    #[test]
    fn test_from_db_desofficialized() {
        let db_record = DbDesofficializedOdonymRecord {
            id: Some(789),
            original_id: 456,
            former_official_name: "Rue Dorchester".to_string(),
            official_name_id: Some(12345),
            official_name: Some("Rue Sherbrooke".to_string()),
            entity_type: "Voie de communication".to_string(),
            geographic_code: 66023,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: Some(65535),
            municipality_before_merger: Some("Ville-Marie".to_string()),
            designation_before_merger: Some("Arrondissement".to_string()),
            decision_date: "2022-12-01".to_string(),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Dorchester".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: Some("F".to_string()),
            created_at: Some("2023-02-01T00:00:00Z".to_string()),
            updated_at: Some("2023-02-15T00:00:00Z".to_string()),
        };

        let record = from_db_desofficialized(&db_record);

        assert_eq!(record.id, Some(789));
        assert_eq!(record.original_id, 456);
        assert_eq!(record.former_official_name, "Rue Dorchester");
        assert_eq!(record.official_name_id, Some(12345));
        assert_eq!(record.official_name, Some("Rue Sherbrooke".to_string()));
        assert_eq!(record.base.entity_type, "Voie de communication");
        assert_eq!(record.base.geographic_code, 66023);
        assert_eq!(record.base.municipality, "Montréal");
        assert_eq!(record.base.decision_date, "2022-12-01");
    }

    #[test]
    fn test_official_to_db() {
        let record = OfficialOdonymRecord {
            id: 12345,
            name: "Rue Sherbrooke".to_string(),
            mtq_number: Some("MTQ-123".to_string()),
            publication_date: "2023-01-15".to_string(),
            base: BaseOdonymFields {
                entity_type: "Voie de communication".to_string(),
                geographic_code: 66023,
                municipality: "Montréal".to_string(),
                designation: Some("Ville".to_string()),
                geographic_code_before_merger: Some(65535),
                municipality_before_merger: Some("Ville-Marie".to_string()),
                designation_before_merger: Some("Arrondissement".to_string()),
                decision_date: "2022-12-01".to_string(),
                linguistic_origin: Some("Français".to_string()),
                specific_part: Some("Sherbrooke".to_string()),
                generic_part: Some("Rue".to_string()),
                gender: Some("F".to_string()),
            },
        };

        let db_record = official_to_db(&record);

        assert_eq!(db_record.id, 12345);
        assert_eq!(db_record.name, "Rue Sherbrooke");
        assert_eq!(db_record.mtq_number, Some("MTQ-123".to_string()));
        assert_eq!(db_record.entity_type, "Voie de communication");
        assert_eq!(db_record.geographic_code, 66023);
        assert_eq!(db_record.municipality, "Montréal");
        assert_eq!(db_record.decision_date, "2022-12-01");
        assert_eq!(db_record.publication_date, "2023-01-15");
    }

    #[test]
    fn test_desofficialized_to_db() {
        let record = DesofficializedOdonymRecord {
            id: Some(789),
            original_id: 456,
            former_official_name: "Rue Dorchester".to_string(),
            official_name_id: Some(12345),
            official_name: Some("Rue Sherbrooke".to_string()),
            base: BaseOdonymFields {
                entity_type: "Voie de communication".to_string(),
                geographic_code: 66023,
                municipality: "Montréal".to_string(),
                designation: Some("Ville".to_string()),
                geographic_code_before_merger: Some(65535),
                municipality_before_merger: Some("Ville-Marie".to_string()),
                designation_before_merger: Some("Arrondissement".to_string()),
                decision_date: "2022-12-01".to_string(),
                linguistic_origin: Some("Français".to_string()),
                specific_part: Some("Dorchester".to_string()),
                generic_part: Some("Rue".to_string()),
                gender: Some("F".to_string()),
            },
        };

        let db_record = desofficialized_to_db(&record);

        assert_eq!(db_record.id, Some(789));
        assert_eq!(db_record.original_id, 456);
        assert_eq!(db_record.former_official_name, "Rue Dorchester");
        assert_eq!(db_record.official_name_id, Some(12345));
        assert_eq!(db_record.official_name, Some("Rue Sherbrooke".to_string()));
        assert_eq!(db_record.entity_type, "Voie de communication");
        assert_eq!(db_record.geographic_code, 66023);
        assert_eq!(db_record.municipality, "Montréal");
        assert_eq!(db_record.decision_date, "2022-12-01");
    }
}
