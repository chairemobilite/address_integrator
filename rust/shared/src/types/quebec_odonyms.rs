//! Rust type definitions for Quebec Odonyms data

use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};
#[cfg(feature = "database")]
use sqlx::FromRow;

/// Base type for common fields in both official and desofficialized odonyms
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseOdonymFields {
    pub entity_type: String,
    pub geographic_code: i32,
    pub municipality: String,
    pub designation: Option<String>,
    pub geographic_code_before_merger: Option<i32>,
    pub municipality_before_merger: Option<String>,
    pub designation_before_merger: Option<String>,
    pub decision_date: String, // Date as ISO string
    pub linguistic_origin: Option<String>,
    pub specific_part: Option<String>,
    pub generic_part: Option<String>,
    pub gender: Option<String>,
}

/// Represents an official odonym record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfficialOdonymRecord {
    pub id: i32,
    pub name: String,
    pub mtq_number: Option<String>,
    pub publication_date: String, // Date as ISO string
    #[serde(flatten)]
    pub base: BaseOdonymFields,
}

/// Represents a desofficialized odonym record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesofficializedOdonymRecord {
    pub id: Option<i32>, // Optional because it may be auto-generated
    pub original_id: i32,
    pub former_official_name: String,
    pub official_name_id: Option<i32>,
    pub official_name: Option<String>,
    #[serde(flatten)]
    pub base: BaseOdonymFields,
}

/// Database representation of an official odonym record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbOfficialOdonymRecord {
    pub id: i32,
    pub name: String,
    pub mtq_number: Option<String>,
    pub entity_type: String,
    pub geographic_code: i32,
    pub municipality: String,
    pub designation: Option<String>,
    pub geographic_code_before_merger: Option<i32>,
    pub municipality_before_merger: Option<String>,
    pub designation_before_merger: Option<String>,
    pub decision_date: String,    // Date as ISO string
    pub publication_date: String, // Date as ISO string
    pub linguistic_origin: Option<String>,
    pub specific_part: Option<String>,
    pub generic_part: Option<String>,
    pub gender: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Database representation of a desofficialized odonym record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbDesofficializedOdonymRecord {
    pub id: Option<i32>, // Can be null when inserting (auto-increment)
    pub original_id: i32,
    pub former_official_name: String,
    pub official_name_id: Option<i32>,
    pub official_name: Option<String>,
    pub entity_type: String,
    pub geographic_code: i32,
    pub municipality: String,
    pub designation: Option<String>,
    pub geographic_code_before_merger: Option<i32>,
    pub municipality_before_merger: Option<String>,
    pub designation_before_merger: Option<String>,
    pub decision_date: String, // Date as ISO string
    pub linguistic_origin: Option<String>,
    pub specific_part: Option<String>,
    pub generic_part: Option<String>,
    pub gender: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// CSV record format for official odonyms
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfficialOdonymCsvRecord {
    #[serde(rename = "Identifiant")]
    pub id: i32,
    #[serde(rename = "Toponyme")]
    pub name: String,
    #[serde(rename = "Numero_MTQ")]
    pub mtq_number: Option<String>,
    #[serde(rename = "Type_entite")]
    pub entity_type: String,
    #[serde(rename = "Code_geographique")]
    pub geographic_code: i32,
    #[serde(rename = "Municipalite")]
    pub municipality: String,
    #[serde(rename = "Designation")]
    pub designation: Option<String>,
    #[serde(rename = "Code_geographique_avant_fusion")]
    pub geographic_code_before_merger: Option<i32>,
    #[serde(rename = "Municipalite_avant_fusion")]
    pub municipality_before_merger: Option<String>,
    #[serde(rename = "Designation_avant_fusion")]
    pub designation_before_merger: Option<String>,
    #[serde(rename = "Date_decision")]
    pub decision_date: String,
    #[serde(rename = "Date_parution")]
    pub publication_date: String,
    #[serde(rename = "Origine_linguistique")]
    pub linguistic_origin: Option<String>,
    #[serde(rename = "Partie_specifique")]
    pub specific_part: Option<String>,
    #[serde(rename = "Partie_generique")]
    pub generic_part: Option<String>,
    #[serde(rename = "Sexe")]
    pub gender: Option<String>,
}

/// CSV record format for desofficialized odonyms
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesofficializedOdonymCsvRecord {
    #[serde(rename = "Identifiant")]
    pub original_id: i32,
    #[serde(rename = "Ancien_nom_officiel")]
    pub former_official_name: String,
    #[serde(rename = "Identifiant_du_nom_officiel")]
    pub official_name_id: Option<i32>,
    #[serde(rename = "Nom_officiel")]
    pub official_name: Option<String>,
    #[serde(rename = "Type_entite")]
    pub entity_type: String,
    #[serde(rename = "Code_geographique")]
    pub geographic_code: i32,
    #[serde(rename = "Municipalite")]
    pub municipality: String,
    #[serde(rename = "Designation")]
    pub designation: Option<String>,
    #[serde(rename = "Code_geographique_avant_fusion")]
    pub geographic_code_before_merger: Option<i32>,
    #[serde(rename = "Municipalite_avant_fusion")]
    pub municipality_before_merger: Option<String>,
    #[serde(rename = "Designation_avant_fusion")]
    pub designation_before_merger: Option<String>,
    #[serde(rename = "Date_decision")]
    pub decision_date: String,
    #[serde(rename = "Origine_linguistique")]
    pub linguistic_origin: Option<String>,
    #[serde(rename = "Partie_specifique")]
    pub specific_part: Option<String>,
    #[serde(rename = "Partie_generique")]
    pub generic_part: Option<String>,
    #[serde(rename = "Sexe")]
    pub gender: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_official_odonym_record() {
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

        assert_eq!(record.id, 12345);
        assert_eq!(record.name, "Rue Sherbrooke");
        assert_eq!(record.mtq_number, Some("MTQ-123".to_string()));
        assert_eq!(record.base.geographic_code, 66023);
        assert_eq!(record.base.municipality, "Montréal");
    }

    #[test]
    fn test_desofficialized_odonym_record() {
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

        assert_eq!(record.id, Some(789));
        assert_eq!(record.original_id, 456);
        assert_eq!(record.former_official_name, "Rue Dorchester");
        assert_eq!(record.official_name_id, Some(12345));
        assert_eq!(record.official_name, Some("Rue Sherbrooke".to_string()));
        assert_eq!(record.base.geographic_code, 66023);
        assert_eq!(record.base.municipality, "Montréal");
    }

    #[test]
    fn test_db_official_odonym_record() {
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

        assert_eq!(db_record.id, 12345);
        assert_eq!(db_record.name, "Rue Sherbrooke");
        assert_eq!(db_record.mtq_number, Some("MTQ-123".to_string()));
        assert_eq!(db_record.geographic_code, 66023);
        assert_eq!(db_record.municipality, "Montréal");
    }

    #[test]
    fn test_db_desofficialized_odonym_record() {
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

        assert_eq!(db_record.id, Some(789));
        assert_eq!(db_record.original_id, 456);
        assert_eq!(db_record.former_official_name, "Rue Dorchester");
        assert_eq!(db_record.official_name_id, Some(12345));
        assert_eq!(db_record.official_name, Some("Rue Sherbrooke".to_string()));
        assert_eq!(db_record.geographic_code, 66023);
        assert_eq!(db_record.municipality, "Montréal");
    }
}

/// Database wrapper for DbOfficialOdonymRecord with FromRow derive
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbOfficialOdonymRecordDb {
    pub id: i32,
    pub name: Option<String>,
    pub mtq_number: Option<String>,
    pub entity_type: Option<String>,
    pub geographic_code: Option<i32>,
    pub municipality: Option<String>,
    pub designation: Option<String>,
    pub geographic_code_before_merger: Option<i32>,
    pub municipality_before_merger: Option<String>,
    pub designation_before_merger: Option<String>,
    pub decision_date: Option<String>,
    pub publication_date: Option<String>,
    pub linguistic_origin: Option<String>,
    pub specific_part: Option<String>,
    pub generic_part: Option<String>,
    pub gender: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Database wrapper for DbDesofficializedOdonymRecord with FromRow derive
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbDesofficializedOdonymRecordDb {
    pub id: i32,
    pub original_id: Option<i32>,
    pub former_official_name: Option<String>,
    pub official_name_id: Option<i32>,
    pub official_name: Option<String>,
    pub entity_type: Option<String>,
    pub geographic_code: Option<i32>,
    pub municipality: Option<String>,
    pub designation: Option<String>,
    pub geographic_code_before_merger: Option<i32>,
    pub municipality_before_merger: Option<String>,
    pub designation_before_merger: Option<String>,
    pub decision_date: Option<String>,
    pub linguistic_origin: Option<String>,
    pub specific_part: Option<String>,
    pub generic_part: Option<String>,
    pub gender: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

// Conversion functions from database types to shared types

impl From<DbOfficialOdonymRecordDb> for DbOfficialOdonymRecord {
    fn from(db: DbOfficialOdonymRecordDb) -> Self {
        DbOfficialOdonymRecord {
            id: db.id,
            name: db.name.unwrap_or_default(),
            mtq_number: db.mtq_number,
            entity_type: db.entity_type.unwrap_or_default(),
            geographic_code: db.geographic_code.unwrap_or_default(),
            municipality: db.municipality.unwrap_or_default(),
            designation: db.designation,
            geographic_code_before_merger: db.geographic_code_before_merger,
            municipality_before_merger: db.municipality_before_merger,
            designation_before_merger: db.designation_before_merger,
            decision_date: db.decision_date.unwrap_or_default(),
            publication_date: db.publication_date.unwrap_or_default(),
            linguistic_origin: db.linguistic_origin,
            specific_part: db.specific_part,
            generic_part: db.generic_part,
            gender: db.gender,
            created_at: db.created_at,
            updated_at: db.updated_at,
        }
    }
}

impl From<DbDesofficializedOdonymRecordDb> for DbDesofficializedOdonymRecord {
    fn from(db: DbDesofficializedOdonymRecordDb) -> Self {
        DbDesofficializedOdonymRecord {
            id: Some(db.id),
            original_id: db.original_id.unwrap_or_default(),
            former_official_name: db.former_official_name.unwrap_or_default(),
            official_name_id: db.official_name_id,
            official_name: db.official_name,
            entity_type: db.entity_type.unwrap_or_default(),
            geographic_code: db.geographic_code.unwrap_or_default(),
            municipality: db.municipality.unwrap_or_default(),
            designation: db.designation,
            geographic_code_before_merger: db.geographic_code_before_merger,
            municipality_before_merger: db.municipality_before_merger,
            designation_before_merger: db.designation_before_merger,
            decision_date: db.decision_date.unwrap_or_default(),
            linguistic_origin: db.linguistic_origin,
            specific_part: db.specific_part,
            generic_part: db.generic_part,
            gender: db.gender,
            created_at: db.created_at,
            updated_at: db.updated_at,
        }
    }
}
