//! Rust type definitions for DGEQ (Directeur général des élections du Québec) data

use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};

/// Element Code CSV/DB Record (PI2E03_ELEMN_CODE)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementCodeDbRecord {
    #[serde(rename = "NM_ORGAN_ELEMN_CODE")]
    pub shortname: String,
    #[serde(rename = "DE_ELEMN_CODE")]
    pub description: String,
    #[serde(rename = "LG_MAXMM_ELEMN_CODE")]
    pub max_length: i32,
    #[serde(rename = "LG_MAXMM_DESCR")]
    pub max_length_description: i32,
}

/// Element Code Value CSV/DB Record (PI2E06_VALR_ELEMN_CODE)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementCodeValueDbRecord {
    #[serde(rename = "NM_ORGAN_ELEMN_CODE")]
    pub shortname: String,
    #[serde(rename = "VA_ELEMN_CODE")]
    pub value: String,
    #[serde(rename = "CO_INDIC_ACTIF")]
    pub active: String,
    #[serde(rename = "DA_DEBUT_ELEMN")]
    pub start_date: String,
    #[serde(rename = "DE_VALR_CODE")]
    pub description: String,
}

/// Administrative Region CSV/DB Record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdministrativeRegionDbRecord {
    #[serde(rename = "ID_RA")]
    pub id: i32,
    #[serde(rename = "CODE")]
    pub code: String,
    #[serde(rename = "NOM")]
    pub name: String,
    #[serde(rename = "NOM_TRI")]
    pub sortable_name: String,
}

/// MRC CSV/DB Record
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MrcDbRecord {
    #[serde(rename = "ID_MRC")]
    pub id: i32,
    #[serde(rename = "NOM")]
    pub name: String,
    #[serde(rename = "NOM_TRI")]
    pub sortable_name: String,
    #[serde(rename = "CODE")]
    pub code: i32,
    #[serde(rename = "CODE_CATEGORIE")]
    pub category: String,
}

/// Municipality CSV/DB Record (LP1E01_MUNCP)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MunicipalityDbRecord {
    #[serde(rename = "NO_SEQNC_MUNCP")]
    pub no_sequence: i32,
    #[serde(rename = "NM_MUNCP")]
    pub name: String,
    #[serde(rename = "NM_TRI_MUNCP")]
    pub sortable_name: String,
    #[serde(rename = "DH_MAJ")]
    pub last_update: Option<String>,
    #[serde(rename = "CO_MUNCP")]
    pub code: Option<String>,
    #[serde(rename = "CO_DESGN_MUNCP")]
    pub code_designation: Option<String>,
    #[serde(rename = "CO_STAT_MUNCP")]
    pub code_status: Option<String>,
    #[serde(rename = "CO_REGN_ADMNS")]
    pub code_region_administrative: Option<String>, // number, but with padding left zeros: example: 08, 11, 01, etc.
    #[serde(rename = "NO_REFRN_MUNCP")]
    pub parent_no_sequence: Option<i32>,
    #[serde(rename = "LEPMUNRC_ID")]
    pub mrc_id: Option<i32>,
}

/// Odonym Component CSV/DB Record (PI2E05_COMPS_ODONM)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdonymComponentDbRecord {
    #[serde(rename = "CO_GENRQ_ODONM")]
    pub code: String,
    #[serde(rename = "CO_FORMT_GENRQ")]
    pub format: String,
    #[serde(rename = "NM_GENRQ")]
    pub name: Option<String>,
    #[serde(rename = "CO_INDIC_IMPRS_ODONM")]
    pub position: Option<String>,
    #[serde(rename = "DE_COMPS_DESGN")]
    pub prefix_alone: Option<String>,
    #[serde(rename = "DE_COMPS_DE")]
    pub prefix_first: Option<String>,
    #[serde(rename = "DE_COMPS_A")]
    pub prefix_second: Option<String>,
    #[serde(rename = "CO_INDIC_VOIE")]
    pub is_street: Option<String>,
    #[serde(rename = "NM_ABRVT_POSTL")]
    pub postal_name: Option<String>,
    #[serde(rename = "CO_LANG")]
    pub language: String,
}

/// Odonym CSV/DB Record (LP1E02_ODONM)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdonymDbRecord {
    #[serde(rename = "NO_SEQNC_ODONM")]
    pub no_sequence: i32,
    #[serde(rename = "NO_SEQNC_MUNCP")]
    pub no_sequence_municipality: i32,
    #[serde(rename = "NM_SPECF_ODONM")]
    pub name: String,
    #[serde(rename = "NM_TRI_ODONM")]
    pub sortable_name: String,
    #[serde(rename = "CO_GENRQ_ODONM")]
    pub component_code: Option<String>,
    #[serde(rename = "DH_MAJ")]
    pub last_update: Option<String>,
    #[serde(rename = "CO_FORMT_GENRQ")]
    pub component_format: Option<String>,
    #[serde(rename = "CO_INDIC_OFFCL")]
    pub is_officialized: Option<String>,
    #[serde(rename = "CO_TYPE_ODONM")]
    pub type_odonym: Option<String>,
    #[serde(rename = "CO_PARTC_LIASN")]
    pub code_liaison: Option<String>,
    #[serde(rename = "CO_DIRCT")]
    pub orientation: Option<String>,
    #[serde(rename = "NO_REFRN_ODONM")]
    pub official_no_sequence: Option<i32>,
    #[serde(rename = "RECOMP_INDEX_ODO")]
    pub full_name_indexing: String,
    #[serde(rename = "RECOMP_NORML_ODO")]
    pub full_name_normal: Option<String>,
    #[serde(rename = "RECOMP_POSTL_ODO")]
    pub full_name_postal_abbreviated: Option<String>,
}

/// Address CSV/DB Record (LP1E03_NO_CIVQ)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "database", derive(sqlx::FromRow))]
pub struct AddressDbRecord {
    #[serde(rename = "NO_SEQNC_NO_CIVQ")]
    pub no_sequence: i32,
    #[serde(rename = "NO_SEQNC_ODONM")]
    pub no_sequence_odonym: i32,
    #[serde(rename = "DH_MAJ", deserialize_with = "deserialize_dgeq_date")]
    pub last_update: String,
    #[serde(rename = "CO_POSTL", deserialize_with = "deserialize_optional_string")]
    pub postal_code: Option<String>,
    #[serde(rename = "NO_CIVQ")]
    pub civic_number: String,
    #[serde(
        rename = "NO_CIVQ_SUFFX",
        deserialize_with = "deserialize_optional_string"
    )]
    pub civic_number_suffix: Option<String>,
    #[serde(rename = "NO_APPRT", deserialize_with = "deserialize_optional_string")]
    pub unit_number: Option<String>,
    #[serde(
        rename = "NO_APPRT_SUFFX",
        deserialize_with = "deserialize_optional_string"
    )]
    pub unit_number_suffix: Option<String>,
    #[serde(
        rename = "CO_CATGR_ADRS",
        deserialize_with = "deserialize_optional_string"
    )]
    pub address_category: Option<String>,
    #[serde(
        rename = "CO_INDIC_ADRS_VALD",
        deserialize_with = "deserialize_optional_string"
    )]
    pub address_validity: Option<String>,
}

/// Postal Code CSV/DB Record (PI2E08_CODE_POSTL)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostalCodeDbRecord {
    #[serde(rename = "NO_SEQNC_CODE_POSTL")]
    pub no_sequence: i32,
    #[serde(rename = "CO_POSTL")]
    pub postal_code: String,
    #[serde(rename = "NO_SEQNC_MUNCP")]
    pub no_sequence_municipality: i32,
    #[serde(rename = "NO_SEQNC_POSTL")]
    pub no_sequence_postal: i32,
    #[serde(rename = "NO_SEQNC_ODONM")]
    pub no_sequence_odonym: i32,
    #[serde(rename = "NM_MUNCP")]
    pub municipality_name: String,
    #[serde(rename = "NM_TRI_MUNCP")]
    pub municipality_sortable_name: String,
    #[serde(rename = "CO_DESGN_MUNCP")]
    pub municipality_code_designation: String,
    #[serde(rename = "NM_SPECF_ODONM")]
    pub odonym_name: String,
    #[serde(rename = "NM_TRI_ODONM")]
    pub odonym_sortable_name: String,
    #[serde(rename = "CO_GENRQ_ODONM")]
    pub odonym_component_code: Option<String>,
    #[serde(rename = "CO_PARTC_LIASN")]
    pub odonym_code_liaison: Option<String>,
    #[serde(rename = "CO_DIRCT")]
    pub odonym_orientation: Option<String>,
    #[serde(rename = "NM_MUNCP_POSTE_CAND")]
    pub municipality_name_postal: Option<String>,
}

/// Custom deserializer that converts empty strings to None
fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Ok(if s.is_empty() { None } else { Some(s) })
}

/// Custom deserializer for DGEQ date formatting
fn deserialize_dgeq_date<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Ok(format_dgeq_date(&s).unwrap_or(s))
}

/// Convert DGEQ date format (YY-M-D or YY-M-D HH:MM:SS) to PostgreSQL ISO format (YYYY-MM-DD or YYYY-MM-DD HH:MM:SS)
pub fn format_dgeq_date(date_str: &str) -> Option<String> {
    if date_str.is_empty() {
        return None;
    }

    // Parse the DGEQ date format
    let parts: Vec<&str> = date_str.trim().split(' ').collect();
    if parts.is_empty() {
        return Some(date_str.to_string()); // Return as-is if empty
    }

    let date_parts: Vec<&str> = parts[0].split('-').collect();
    if date_parts.len() != 3 {
        return Some(date_str.to_string()); // Return as-is if not in expected format
    }

    // Parse year, month, and day
    let year = match date_parts[0].parse::<u32>() {
        Ok(y) if y < 100 => {
            // Assume 2-digit year: if less than 50, it's 2000+, otherwise 1900+
            if y < 50 {
                2000 + y
            } else {
                1900 + y
            }
        }
        Ok(y) => y,                                  // Already 4-digit
        Err(_) => return Some(date_str.to_string()), // Return as-is on parse error
    };

    let month = match date_parts[1].parse::<u32>() {
        Ok(m) => m,
        Err(_) => return Some(date_str.to_string()), // Return as-is on parse error
    };

    let day = match date_parts[2].parse::<u32>() {
        Ok(d) => d,
        Err(_) => return Some(date_str.to_string()), // Return as-is on parse error
    };

    // Format to ISO 8601
    if parts.len() == 1 {
        // Date only format
        Some(format!("{:04}-{:02}-{:02}", year, month, day))
    } else {
        // Date and time format
        Some(format!("{:04}-{:02}-{:02} {}", year, month, day, parts[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_dgeq_date() {
        // (case, DGEQ date, expected)
        let cases = [
            ("year under 50, in the 2000s", "23-1-15", Some("2023-01-15")),
            ("year 00", "00-1-15", Some("2000-01-15")),
            ("month and day padded", "00-3-16", Some("2000-03-16")),
            ("year from 50, in the 1900s", "97-8-16", Some("1997-08-16")),
            ("year 50", "50-1-1", Some("1950-01-01")),
            ("year 49", "49-12-31", Some("2049-12-31")),
            (
                "with a time",
                "23-1-15 10:30:00",
                Some("2023-01-15 10:30:00"),
            ),
            (
                "year 00, with a time",
                "00-1-15 10:30:00",
                Some("2000-01-15 10:30:00"),
            ),
            (
                "year from 50, with a time",
                "96-1-1 00:00:00",
                Some("1996-01-01 00:00:00"),
            ),
            ("year of four digits", "2023-12-31", Some("2023-12-31")),
            (
                "year of four digits, with a time",
                "2023-12-31 23:59:59",
                Some("2023-12-31 23:59:59"),
            ),
            ("empty", "", None),
            ("not a date, as it is", "invalid-date", Some("invalid-date")),
        ];
        for (label, date, expected) in cases {
            assert_eq!(
                format_dgeq_date(date),
                expected.map(str::to_string),
                "{label}"
            );
        }
    }
}
